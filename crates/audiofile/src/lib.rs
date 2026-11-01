//! Audio file I/O. Decoding (WAV, AIFF, FLAC, MP3, Ogg Vorbis, AAC/M4A, ALAC, CAF, MKV/WebM audio)
//! goes through the pure-Rust `symphonia` decoders; WAV encoding is written here from the RIFF/WAVE
//! specification, FLAC encoding ([`encode_flac`]) from RFC 9639, MP3 encoding ([`encode_mp3`]) from
//! the description of MPEG-1 Layer III in ISO/IEC 11172-3 and the stored-only ZIP container
//! ([`zip`]) from the PKWARE application note. Ogg Vorbis encoding ([`encode_ogg`]) is the
//! reference libvorbis's, on the desktop only. SoundFont 2 files are read by [`parse_sf2`], from
//! their specification. Works on bytes, so it builds for the web too.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

use loopcraft_dsp::AudioBuffer;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{CODEC_TYPE_NULL, DecoderOptions};
use symphonia::core::errors::Error as SymError;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

mod flac;
mod mp3;
mod ogg;
mod sf2;
#[cfg(test)]
mod sf2_fixture;
pub mod zip;

pub use flac::encode_flac;
pub use mp3::{MP3_BITRATES, MP3_DELAY, MP3_RATES, encode_mp3};
pub use ogg::{OGG_BITRATES, encode_ogg};
pub use sf2::parse_sf2;

#[derive(Debug)]
pub enum Error {
    /// Not an audio file we can read, or a damaged one.
    Decode(String),
    /// The file decoded to nothing.
    Empty,
    /// A ZIP container that is damaged, unsafe to unpack or beyond what [`zip`] handles.
    Zip(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Decode(e) => write!(f, "cannot decode audio: {e}"),
            Error::Empty => write!(f, "the file contains no audio"),
            Error::Zip(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for Error {}

/// Decoded audio is capped at this many frames (about 1.5 hours at 48 kHz) so a hostile header
/// cannot exhaust memory. A recorded take is kept no longer than this, so that it reads back whole.
pub const MAX_FRAMES: usize = 1 << 28;

/// File extensions [`decode`] understands, for open dialogs and the browser.
pub const EXTENSIONS: &[&str] = &["wav", "aif", "aiff", "flac", "mp3", "ogg", "oga", "m4a", "aac", "caf", "mka", "webm"];

/// Decodes a whole audio file. `extension` (without the dot) helps format detection.
pub fn decode(bytes: Vec<u8>, extension: Option<&str>) -> Result<AudioBuffer, Error> {
    // The decoders assert on some malformed headers (a zero sample rate, for one); a bad file must
    // be an error, never a crash.
    std::panic::catch_unwind(|| decode_inner(bytes, extension)).unwrap_or_else(|_| Err(Error::Decode("the file is malformed".into())))
}

fn decode_inner(bytes: Vec<u8>, extension: Option<&str>) -> Result<AudioBuffer, Error> {
    let err = |e: SymError| Error::Decode(e.to_string());
    let stream = MediaSourceStream::new(Box::new(std::io::Cursor::new(bytes)), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = extension {
        hint.with_extension(ext);
    }
    let mut format = symphonia::default::get_probe().format(&hint, stream, &FormatOptions::default(), &MetadataOptions::default()).map_err(err)?.format;
    let track = format.tracks().iter().find(|t| t.codec_params.codec != CODEC_TYPE_NULL).ok_or(Error::Empty)?;
    let track_id = track.id;
    let mut decoder = symphonia::default::get_codecs().make(&track.codec_params, &DecoderOptions::default()).map_err(err)?;
    let mut out = AudioBuffer { sample_rate: track.codec_params.sample_rate.unwrap_or(44100), channels: Vec::new() };
    // A read error after some audio means a truncated file: keep what decoded.
    while let Ok(packet) = format.next_packet() {
        if packet.track_id() != track_id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(d) => d,
            Err(SymError::DecodeError(_)) => continue,
            Err(_) => break,
        };
        let spec = *decoded.spec();
        let channels = spec.channels.count().max(1);
        let mut samples = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
        samples.copy_interleaved_ref(decoded);
        out.sample_rate = spec.rate;
        out.channels.resize_with(channels, Vec::new);
        for frame in samples.samples().chunks_exact(channels) {
            for (c, s) in out.channels.iter_mut().zip(frame) {
                c.push(if s.is_finite() { *s } else { 0.0 });
            }
        }
        if out.frames() >= MAX_FRAMES {
            break;
        }
    }
    if out.frames() == 0 || out.sample_rate == 0 { Err(Error::Empty) } else { Ok(out) }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum WavFormat {
    Pcm16,
    #[default]
    Pcm24,
    Float32,
}

impl WavFormat {
    pub fn from_bits(bits: u64) -> Option<Self> {
        match bits {
            16 => Some(WavFormat::Pcm16),
            24 => Some(WavFormat::Pcm24),
            32 => Some(WavFormat::Float32),
            _ => None,
        }
    }
}

/// Encodes a RIFF/WAVE file. PCM samples are clipped to full scale.
pub fn encode_wav(buf: &AudioBuffer, format: WavFormat) -> Vec<u8> {
    let channels = buf.channels.len().clamp(1, 64);
    let (bytes, tag) = match format {
        WavFormat::Pcm16 => (2usize, 1u16),
        WavFormat::Pcm24 => (3, 1),
        WavFormat::Float32 => (4, 3),
    };
    // RIFF sizes are 32-bit: drop what doesn't fit rather than write a corrupt header.
    let frames = buf.frames().min((u32::MAX as usize - 64) / (channels * bytes));
    let data_len = (frames * channels * bytes) as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&tag.to_le_bytes());
    out.extend_from_slice(&(channels as u16).to_le_bytes());
    out.extend_from_slice(&buf.sample_rate.to_le_bytes());
    out.extend_from_slice(&(buf.sample_rate.saturating_mul((channels * bytes) as u32)).to_le_bytes());
    out.extend_from_slice(&((channels * bytes) as u16).to_le_bytes());
    out.extend_from_slice(&((bytes * 8) as u16).to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for i in 0..frames {
        for c in 0..channels {
            let s = buf.channels.get(c).and_then(|ch| ch.get(i)).copied().unwrap_or(0.0);
            let s = if s.is_finite() { s.clamp(-1.0, 1.0) } else { 0.0 };
            match format {
                WavFormat::Pcm16 => out.extend_from_slice(&((s * 32767.0).round() as i16).to_le_bytes()),
                WavFormat::Pcm24 => out.extend_from_slice(&((s * 8_388_607.0).round() as i32).to_le_bytes()[..3]),
                WavFormat::Float32 => out.extend_from_slice(&s.to_le_bytes()),
            }
        }
    }
    out
}

/// Adds triangular (TPDF) dither of up to one least significant bit at `bits` per sample; apply it
/// before encoding at that depth. The rounding error then is steady noise rather than distortion
/// that follows the signal. The noise is the same on every run, so exports are reproducible.
pub fn dither(buf: &mut AudioBuffer, bits: u8) {
    let lsb = 1.0 / ((1u32 << (u32::from(bits).clamp(2, 24) - 1)) - 1) as f32;
    let mut noise = loopcraft_dsp::Noise::default();
    for s in buf.channels.iter_mut().flatten() {
        *s += (noise.next() + noise.next()) * 0.5 * lsb;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone() -> AudioBuffer {
        let ch = |phase: f32| (0..2000).map(|i| ((i as f32 * 0.05) + phase).sin() * 0.8).collect::<Vec<f32>>();
        AudioBuffer { sample_rate: 22050, channels: vec![ch(0.0), ch(1.0)] }
    }

    #[test]
    fn wav_round_trips_in_every_format() {
        let src = tone();
        for (format, tolerance) in [(WavFormat::Pcm16, 1e-4), (WavFormat::Pcm24, 1e-6), (WavFormat::Float32, 0.0)] {
            let back = decode(encode_wav(&src, format), Some("wav")).unwrap();
            assert_eq!((back.sample_rate, back.channels.len(), back.frames()), (22050, 2, 2000));
            let worst = src.channels.iter().flatten().zip(back.channels.iter().flatten()).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
            assert!(worst <= tolerance, "{format:?}: {worst}");
        }
    }

    #[test]
    fn dithered_silence_flickers_within_one_bit() {
        let mut silence = AudioBuffer { sample_rate: 8000, channels: vec![vec![0.0; 4000]; 2] };
        dither(&mut silence, 16);
        let back = decode(encode_wav(&silence, WavFormat::Pcm16), Some("wav")).unwrap();
        let steps: Vec<i32> = back.channels.iter().flatten().map(|s| (s * 32768.0).round() as i32).collect();
        assert!(steps.iter().all(|s| s.abs() <= 1), "never more than one step");
        let moved = steps.iter().filter(|s| **s != 0).count();
        assert!(moved > steps.len() / 10 && moved < steps.len() / 2, "{moved} of {} samples moved", steps.len());
        assert!(steps.iter().sum::<i32>().abs() < 200, "and it averages out");
    }

    #[test]
    fn garbage_truncated_and_empty_input_are_errors_not_panics() {
        assert!(decode(Vec::new(), None).is_err());
        assert!(decode(vec![0xFF; 4096], Some("mp3")).is_err());
        assert!(decode(b"RIFF\xff\xff\xff\xffWAVEfmt ".to_vec(), Some("wav")).is_err());
        let wav = encode_wav(&tone(), WavFormat::Pcm16);
        for cut in [12, 44, 45, 1000] {
            let _ = decode(wav[..cut].to_vec(), Some("wav"));
        }
        assert!(decode(encode_wav(&AudioBuffer::default(), WavFormat::Pcm16), Some("wav")).is_err());
    }

    #[test]
    fn encoder_clips_and_survives_ragged_channels() {
        let buf = AudioBuffer { sample_rate: 8000, channels: vec![vec![2.0, -2.0, f32::NAN], vec![0.5]] };
        let back = decode(encode_wav(&buf, WavFormat::Pcm16), None).unwrap();
        assert!((back.channels[0][0] - 1.0).abs() < 1e-3 && (back.channels[0][1] + 1.0).abs() < 1e-3);
        assert_eq!(back.channels[0][2], 0.0);
        assert_eq!(back.channels[1][1], 0.0);
    }
}
