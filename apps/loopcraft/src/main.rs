//! The LoopCraft desktop app: the egui frontend in a native window, audio out through the system
//! device, native file dialogs, and (with `--control <port>`) the JSON control channel that the
//! CLI bridge and MCP server drive.
//!
//! ```text
//! loopcraft [project.loopproj] [--demo] [--control <port>]
//! ```
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, PoisonError};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SizedSample};
use loopcraft_audio::Renderer;
use loopcraft_engine::{PROJECT_EXTENSION, Session};
use loopcraft_ui_egui::{ControlRequest, FileDialog, LoopcraftApp};
use serde_json::{Value, json};

mod audio_in;

fn stream<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    renderer: Arc<Mutex<Renderer>>,
) -> Result<cpal::Stream, String> {
    let channels = usize::from(config.channels).max(1);
    let mut stereo: Vec<f32> = Vec::new();
    device
        .build_output_stream(
            config,
            move |out: &mut [T], _: &cpal::OutputCallbackInfo| {
                stereo.resize(out.len() / channels * 2, 0.0);
                renderer.lock().unwrap_or_else(PoisonError::into_inner).render(&mut stereo);
                for (frame, s) in out.chunks_mut(channels).zip(stereo.chunks_exact(2)) {
                    for (c, o) in frame.iter_mut().enumerate() {
                        let v = match (channels, c) {
                            (1, _) => (s[0] + s[1]) * 0.5,
                            (_, 0) => s[0],
                            (_, 1) => s[1],
                            _ => 0.0,
                        };
                        *o = T::from_sample(v);
                    }
                }
            },
            |e| log::error!("audio output: {e}"),
            None,
        )
        .map_err(|e| e.to_string())
}

/// Opens the default output device and starts pulling from the renderer. The app runs silent
/// (and says why) when there is no usable device.
fn start_audio(renderer: &Arc<Mutex<Renderer>>) -> Result<cpal::Stream, String> {
    let device = cpal::default_host().default_output_device().ok_or("no audio output device")?;
    let supported = device.default_output_config().map_err(|e| e.to_string())?;
    let config: cpal::StreamConfig = supported.config();
    renderer.lock().unwrap_or_else(PoisonError::into_inner).set_sample_rate(config.sample_rate.0 as f32);
    let stream = match supported.sample_format() {
        cpal::SampleFormat::F32 => stream::<f32>(&device, &config, renderer.clone()),
        cpal::SampleFormat::I16 => stream::<i16>(&device, &config, renderer.clone()),
        cpal::SampleFormat::U16 => stream::<u16>(&device, &config, renderer.clone()),
        cpal::SampleFormat::I32 => stream::<i32>(&device, &config, renderer.clone()),
        other => Err(format!("unsupported sample format {other:?}")),
    }?;
    stream.play().map_err(|e| e.to_string())?;
    Ok(stream)
}

/// LoopCraft draws its own title bar and window buttons, except on macOS, where the system's
/// traffic lights and title bar stay.
const CUSTOM_CHROME: bool = !cfg!(target_os = "macos");

fn pick_file(dialog: FileDialog) -> Option<String> {
    let audio = loopcraft_audiofile::EXTENSIONS;
    let picked = match dialog {
        FileDialog::Open => rfd::FileDialog::new().add_filter("LoopCraft project", &[PROJECT_EXTENSION]).pick_file(),
        FileDialog::Save => {
            rfd::FileDialog::new().add_filter("LoopCraft project", &[PROJECT_EXTENSION]).set_file_name(format!("untitled.{PROJECT_EXTENSION}")).save_file()
        }
        FileDialog::ExportWav => rfd::FileDialog::new().add_filter("WAV audio", &["wav"]).set_file_name("song.wav").save_file(),
        FileDialog::ImportAudio => rfd::FileDialog::new().add_filter("Audio", audio).pick_file(),
        FileDialog::ImportMidi => rfd::FileDialog::new().add_filter("MIDI file", &["mid", "midi"]).pick_file(),
        FileDialog::ExportFolder => rfd::FileDialog::new().pick_folder(),
        FileDialog::ExportMidi => rfd::FileDialog::new().add_filter("MIDI file", &["mid"]).set_file_name("song.mid").save_file(),
        FileDialog::ExportFlac => rfd::FileDialog::new().add_filter("FLAC audio", &["flac"]).set_file_name("song.flac").save_file(),
        FileDialog::ExportZip => rfd::FileDialog::new().add_filter("Zipped loop package", &["zip"]).set_file_name("song.zip").save_file(),
        FileDialog::OpenZip => rfd::FileDialog::new().add_filter("Zipped loop package", &["zip"]).pick_file(),
    };
    picked.map(|p| p.to_string_lossy().into_owned())
}

/// One control connection: JSON lines in, JSON lines out, each request answered by the UI thread.
fn serve_connection(stream: TcpStream, requests: Sender<ControlRequest>, ctx: egui::Context) -> std::io::Result<()> {
    let mut writer = stream.try_clone()?;
    for line in BufReader::new(stream).lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let reply = match serde_json::from_str::<Value>(&line) {
            Ok(message) => {
                let (tx, rx) = mpsc::channel();
                let request = ControlRequest {
                    method: message["method"].as_str().unwrap_or_default().to_string(),
                    params: message.get("params").cloned().unwrap_or(json!({})),
                    reply: tx,
                };
                let answered = requests.send(request).is_ok();
                ctx.request_repaint();
                let mut reply = if answered {
                    rx.recv_timeout(std::time::Duration::from_secs(30)).unwrap_or_else(|_| json!({"ok": false, "error": "the app did not answer within 30 s"}))
                } else {
                    json!({"ok": false, "error": "the app is shutting down"})
                };
                reply["id"] = message.get("id").cloned().unwrap_or(Value::Null);
                reply
            }
            Err(e) => json!({"ok": false, "error": format!("not JSON: {e}")}),
        };
        writeln!(writer, "{reply}")?;
    }
    Ok(())
}

/// Listens on localhost only: the control channel can do anything the user can.
fn start_control(port: u16, requests: Sender<ControlRequest>, ctx: egui::Context) {
    let listener = match TcpListener::bind(("127.0.0.1", port)) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("loopcraft: control channel: cannot listen on port {port}: {e}");
            return;
        }
    };
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let (requests, ctx) = (requests.clone(), ctx.clone());
            std::thread::spawn(move || {
                if let Err(e) = serve_connection(stream, requests, ctx) {
                    log::debug!("control connection ended: {e}");
                }
            });
        }
    });
}

/// The app icon for the window, taskbar and Dock (assets/app-icon, regenerated by
/// `packaging/icons.sh`). macOS gets the padded variant so it sits on Apple's icon grid in the Dock.
fn app_icon() -> egui::IconData {
    #[cfg(target_os = "macos")]
    let png: &[u8] = include_bytes!("../../../assets/app-icon/loopcraft-macos-512.png");
    #[cfg(not(target_os = "macos"))]
    let png: &[u8] = include_bytes!("../../../assets/app-icon/hicolor/256x256/apps/ai.storyteller.loopcraft.png");
    eframe::icon_data::from_png_bytes(png).unwrap_or_default()
}

fn main() -> eframe::Result {
    let (mut project, mut demo, mut control) = (None, false, None);
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--demo" => demo = true,
            "--control" => control = args.next().and_then(|p| p.parse::<u16>().ok()),
            "-h" | "--help" => {
                println!("usage: loopcraft [project.{PROJECT_EXTENSION}] [--demo] [--control <port>] [--version]");
                return Ok(());
            }
            "-V" | "--version" => {
                println!("loopcraft {}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            path => project = Some(path.to_string()),
        }
    }
    let mut session = Session::default();
    let opened = match project {
        Some(path) => session.execute("file.open", &json!({"path": path})),
        None if demo => session.execute("file.openDemo", &json!({})),
        None => Ok(Value::Null),
    };
    if let Err(e) = opened {
        eprintln!("loopcraft: {e}");
    }
    // Kept alive for the life of the window.
    let _audio = start_audio(&session.renderer).map_err(|e| eprintln!("loopcraft: no audio: {e}")).ok();

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("LoopCraft")
            // Wayland and X11 match the window to packaging/linux/ai.storyteller.loopcraft.desktop by this id.
            .with_app_id("ai.storyteller.loopcraft")
            .with_icon(app_icon())
            .with_inner_size([1600.0, 900.0])
            .with_min_inner_size([900.0, 560.0])
            .with_decorations(!CUSTOM_CHROME),
        ..Default::default()
    };
    eframe::run_native(
        "LoopCraft",
        options,
        Box::new(move |cc| {
            let mut app =
                LoopcraftApp::new(session).with_file_picker(Box::new(pick_file)).with_audio_recorder(Box::new(audio_in::CpalIn::default())).with_recovery();
            if CUSTOM_CHROME {
                app = app.with_custom_chrome();
            }
            if let Some(port) = control {
                let (tx, rx) = mpsc::channel();
                start_control(port, tx, cc.egui_ctx.clone());
                app = app.with_control(rx);
            }
            Ok(Box::new(app))
        }),
    )
}
