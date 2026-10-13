//! Audio capture through cpal, for recording takes: from the input device chosen in the settings
//! window, or the system's default one.
//!
//! The device is opened only when a take starts: asking for the microphone is the user's act, not
//! something the app does at start-up. cpal streams are not `Send` on every platform, so each take
//! runs its stream on a small thread that owns it until stopped. The callback only converts and
//! hands blocks over a channel; that thread collects them, so the audio callback never waits on a
//! lock or on a growing buffer.
//!
//! Latency: nothing is compensated here. The take is what the device delivered from the moment the
//! stream ran; see `loopcraft_engine`'s `recording` module for how it is placed.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SizedSample};
use loopcraft_dsp::AudioBuffer;
use loopcraft_ui_egui::AudioRecorder;

/// A take stops growing here, so memory stays bounded however long Record is left on.
const MAX_SECONDS: usize = 30 * 60;

enum Msg {
    /// Interleaved frames from the device.
    Data(Vec<f32>),
    Stop,
}

pub struct CpalIn {
    /// The chosen device's name, kept current by the audio settings; empty is the system default.
    device: Arc<Mutex<String>>,
    /// The take in progress: how to stop it, and the thread that hands back what it captured.
    running: Option<(Sender<Msg>, JoinHandle<AudioBuffer>)>,
    /// The loudest sample since it was last asked for, as the bits of an `f32` (which, for levels,
    /// order as the levels do).
    peak: Arc<AtomicU32>,
}

fn stream<T: SizedSample>(device: &cpal::Device, config: &cpal::StreamConfig, tx: Sender<Msg>, peak: Arc<AtomicU32>) -> Result<cpal::Stream, String>
where
    f32: FromSample<T>,
{
    device
        .build_input_stream(
            config,
            move |data: &[T], _: &cpal::InputCallbackInfo| {
                let block: Vec<f32> = data.iter().map(|s| f32::from_sample(*s)).collect();
                peak.fetch_max(block.iter().fold(0.0f32, |peak, s| peak.max(s.abs())).to_bits(), Ordering::Relaxed);
                // The receiver is gone once the take has ended: nothing left to do with the block.
                let _ = tx.send(Msg::Data(block));
            },
            |e| log::error!("audio input: {e}"),
            None,
        )
        .map_err(|e| e.to_string())
}

/// Opens the input device called `name` (the default one when it is empty or not connected) at
/// its own rate and channel count and starts it.
fn open(tx: Sender<Msg>, name: &str, peak: &Arc<AtomicU32>) -> Result<(cpal::Stream, cpal::StreamConfig), String> {
    use cpal::SampleFormat as F;
    let host = cpal::default_host();
    let device = crate::audio_out::named(host.input_devices().ok().into_iter().flatten(), name)
        .or_else(|| host.default_input_device())
        .ok_or("no audio input device")?;
    let supported = device.default_input_config().map_err(|e| e.to_string())?;
    let config: cpal::StreamConfig = supported.config();
    let stream = match supported.sample_format() {
        F::F32 => stream::<f32>(&device, &config, tx, peak.clone()),
        F::F64 => stream::<f64>(&device, &config, tx, peak.clone()),
        F::I8 => stream::<i8>(&device, &config, tx, peak.clone()),
        F::I16 => stream::<i16>(&device, &config, tx, peak.clone()),
        F::I24 => stream::<cpal::I24>(&device, &config, tx, peak.clone()),
        F::I32 => stream::<i32>(&device, &config, tx, peak.clone()),
        F::I64 => stream::<i64>(&device, &config, tx, peak.clone()),
        F::U8 => stream::<u8>(&device, &config, tx, peak.clone()),
        F::U16 => stream::<u16>(&device, &config, tx, peak.clone()),
        F::U32 => stream::<u32>(&device, &config, tx, peak.clone()),
        F::U64 => stream::<u64>(&device, &config, tx, peak.clone()),
        other => Err(format!("unsupported sample format {other:?}")),
    }?;
    stream.play().map_err(|e| e.to_string())?;
    Ok((stream, config))
}

/// The capture thread: owns the stream, collects what it delivers until told to stop.
fn capture(tx: Sender<Msg>, rx: &Receiver<Msg>, ready: &Sender<Result<(), String>>, device: &str, peak: &Arc<AtomicU32>) -> AudioBuffer {
    let (stream, config) = match open(tx, device, peak) {
        Ok(opened) => opened,
        Err(e) => {
            let _ = ready.send(Err(e));
            return AudioBuffer::default();
        }
    };
    let _ = ready.send(Ok(()));
    let channels = usize::from(config.channels).max(1);
    let limit = (config.sample_rate.0 as usize).saturating_mul(channels).saturating_mul(MAX_SECONDS);
    let mut samples: Vec<f32> = Vec::new();
    let mut keep = |block: Vec<f32>| {
        let room = limit.saturating_sub(samples.len());
        samples.extend(block.into_iter().take(room));
    };
    // Ends at `Stop`, or when the recorder itself is gone.
    while let Ok(Msg::Data(block)) = rx.recv() {
        keep(block);
    }
    drop(stream);
    // What the device delivered while the stream was closing.
    rx.try_iter().for_each(|msg| {
        if let Msg::Data(block) = msg {
            keep(block);
        }
    });
    let frames = samples.len() / channels;
    AudioBuffer {
        sample_rate: config.sample_rate.0,
        channels: (0..channels).map(|c| samples.iter().skip(c).step_by(channels).take(frames).copied().collect()).collect(),
    }
}

impl CpalIn {
    pub fn new(device: Arc<Mutex<String>>) -> Self {
        CpalIn { device, running: None, peak: Arc::default() }
    }
}

impl AudioRecorder for CpalIn {
    fn start(&mut self) -> Result<(), String> {
        if self.running.is_some() {
            return Err("a take is already being recorded".into());
        }
        let (tx, rx) = mpsc::channel();
        let (ready_tx, ready_rx) = mpsc::channel();
        let data_tx = tx.clone();
        let device = self.device.lock().unwrap_or_else(PoisonError::into_inner).clone();
        // Each take is heard afresh.
        self.peak = Arc::default();
        let peak = self.peak.clone();
        let thread = std::thread::Builder::new()
            .name("lc-audio-in".into())
            .spawn(move || capture(data_tx, &rx, &ready_tx, &device, &peak))
            .map_err(|e| e.to_string())?;
        // A thread that ended without answering failed to open the device.
        ready_rx.recv().map_err(|_| "the audio input could not be opened".to_string())??;
        self.running = Some((tx, thread));
        Ok(())
    }

    fn stop(&mut self) -> Result<AudioBuffer, String> {
        let (tx, thread) = self.running.take().ok_or("no take is being recorded")?;
        let _ = tx.send(Msg::Stop);
        thread.join().map_err(|_| "the audio input stopped unexpectedly".to_string())
    }

    fn level(&mut self) -> f32 {
        f32::from_bits(self.peak.swap(0, Ordering::Relaxed))
    }
}

impl Drop for CpalIn {
    /// Never leaves the microphone open behind a closed app.
    fn drop(&mut self) {
        let _ = self.stop();
    }
}
