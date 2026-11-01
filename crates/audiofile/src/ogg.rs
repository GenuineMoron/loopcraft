//! Ogg Vorbis encoding ([`encode_ogg`]): the reference libvorbis encoder, built from its C sources
//! by `vorbis_rs`. Not on the web, which has no C compiler for that build.

use loopcraft_dsp::AudioBuffer;

/// The bitrates an Ogg Vorbis export is asked for, in kbit/s.
pub const OGG_BITRATES: (u32, u32) = (64, 500);

/// `audio` as an Ogg Vorbis stream at about `kbps` (variable, as Vorbis is): stereo, or mono for
/// a mono buffer. A bitrate the encoder has no setup for at that rate and channel count falls back
/// to a quality that suits it. `Err` says why there is nothing.
#[cfg(not(target_arch = "wasm32"))]
pub fn encode_ogg(audio: &AudioBuffer, kbps: u32) -> Result<Vec<u8>, String> {
    use std::num::{NonZeroU8, NonZeroU32};

    use vorbis_rs::{VorbisBitrateManagementStrategy as Strategy, VorbisEncoderBuilder};

    let channels = audio.channels.len().clamp(1, 2);
    let (Some(rate), Some(count)) = (NonZeroU32::new(audio.sample_rate), NonZeroU8::new(channels as u8)) else {
        return Err("there is no audio to encode".into());
    };
    let target = NonZeroU32::new(kbps.clamp(OGG_BITRATES.0, OGG_BITRATES.1) * 1000).unwrap_or(NonZeroU32::MIN);
    // Given in blocks, so that the encoder's memory stays small whatever the length.
    const BLOCK: usize = 4096;
    let encode = |strategy: Strategy| -> Result<Vec<u8>, vorbis_rs::VorbisError> {
        // A fixed stream serial: the same song makes the same file.
        let mut encoder = VorbisEncoderBuilder::new_with_serial(rate, count, Vec::new(), 0x4C43_5246).bitrate_management_strategy(strategy).build()?;
        let frames = audio.frames();
        let mut at = 0;
        while at < frames {
            let end = (at + BLOCK).min(frames);
            let block: Vec<&[f32]> = audio.channels.iter().take(channels).map(|side| side.get(at..end).unwrap_or_default()).collect();
            encoder.encode_audio_block(&block)?;
            at = end;
        }
        encoder.finish()
    };
    // The library is C: whatever it does wrong ends here as an error, never as a crash of the app.
    let attempt = |strategy| std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| encode(strategy))).map_err(|_| "the Vorbis encoder failed".to_string());
    match attempt(Strategy::Vbr { target_bitrate: target })? {
        Ok(bytes) => Ok(bytes),
        Err(_) => attempt(Strategy::QualityVbr { target_quality: 0.6 })?.map_err(|e| format!("the Vorbis encoder refused the audio: {e}")),
    }
}

#[cfg(target_arch = "wasm32")]
pub fn encode_ogg(_audio: &AudioBuffer, _kbps: u32) -> Result<Vec<u8>, String> {
    Err("Ogg Vorbis files are exported by the desktop app".into())
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    fn tone(rate: u32, secs: f32, channels: usize) -> AudioBuffer {
        let side: Vec<f32> = (0..(rate as f32 * secs) as usize).map(|i| (i as f32 * 440.0 * std::f32::consts::TAU / rate as f32).sin() * 0.5).collect();
        AudioBuffer { sample_rate: rate, channels: vec![side; channels] }
    }

    #[test]
    fn an_ogg_export_decodes_to_the_song_at_its_length() {
        for (rate, channels) in [(44100, 2), (48000, 1), (22050, 2)] {
            let source = tone(rate, 1.0, channels);
            let bytes = encode_ogg(&source, 192).unwrap();
            assert!(bytes.starts_with(b"OggS"), "an Ogg stream");
            let back = crate::decode(bytes, Some("ogg")).unwrap();
            assert_eq!((back.sample_rate, back.channels.len()), (rate, channels));
            // The stream says where the song ends; a decoder that does not trim to it gives back up
            // to a block of silence past it (symphonia's does), never less than the song.
            assert!((source.frames()..=source.frames() + 2048).contains(&back.frames()), "{} frames for {}", back.frames(), source.frames());
            // The middle of the tone comes back nearly as it went in.
            let mid = source.frames() / 2;
            let error: f32 = (mid..mid + 1000).map(|i| (back.channels[0][i] - source.channels[0][i]).abs()).sum::<f32>() / 1000.0;
            assert!(error < 0.02, "{rate} Hz × {channels}: mean error {error}");
        }
    }

    #[test]
    fn a_higher_bitrate_makes_a_bigger_file_and_the_same_song_the_same_file() {
        let source = tone(44100, 2.0, 2);
        let (low, high) = (encode_ogg(&source, 96).unwrap(), encode_ogg(&source, 320).unwrap());
        assert!(low.len() < high.len(), "{} < {}", low.len(), high.len());
        assert_eq!(encode_ogg(&source, 96).unwrap(), low);
        assert!(encode_ogg(&AudioBuffer { sample_rate: 0, channels: vec![vec![0.0; 10]] }, 192).is_err());
    }
}
