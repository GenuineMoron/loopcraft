//! FLAC encoding, written from the format specification (RFC 9639): a STREAMINFO block with the
//! MD5 of the unencoded samples, then fixed-size blocks whose channels are coded independently as
//! CONSTANT, FIXED (orders 0–4, the one with the smallest residual, Rice-coded in one partition
//! with the cheapest parameter) or VERBATIM subframes, whichever is smallest. MD5 follows RFC 1321.

use loopcraft_dsp::AudioBuffer;

/// Samples per block; the last block of a stream may be shorter.
const BLOCK: usize = 4096;

/// MSB-first bit writer.
#[derive(Default)]
pub(crate) struct Bits {
    pub(crate) out: Vec<u8>,
    acc: u64,
    pending: u32,
}

impl Bits {
    /// Appends the low `bits` (at most 56) of `value`.
    pub(crate) fn put(&mut self, value: u64, bits: u32) {
        self.acc = (self.acc << bits) | (value & ((1 << bits) - 1));
        self.pending += bits;
        while self.pending >= 8 {
            self.pending -= 8;
            self.out.push((self.acc >> self.pending) as u8);
        }
    }

    /// Zero-pads to the next byte boundary.
    pub(crate) fn align(&mut self) {
        self.put(0, (8 - self.pending) % 8);
    }

    /// How many bits were written.
    pub(crate) fn len(&self) -> usize {
        self.out.len() * 8 + self.pending as usize
    }
}

/// An MSB-first CRC with a zero initial value: CRC-8 (polynomial 0x07) guards the frame header,
/// CRC-16 (0x8005) the whole frame.
fn crc(data: &[u8], width: u32, poly: u32) -> u64 {
    let top = 1u32 << (width - 1);
    let sum =
        data.iter().fold(0u32, |sum, &byte| (0..8).fold(sum ^ (u32::from(byte) << (width - 8)), |c, _| if c & top != 0 { (c << 1) ^ poly } else { c << 1 }));
    u64::from(sum) & ((1 << width) - 1)
}

/// The frame number in the UTF-8-like variable-length coding of the frame header.
fn coded_number(w: &mut Bits, v: u32) {
    if v < 0x80 {
        return w.put(u64::from(v), 8);
    }
    let extra = match v {
        ..=0x7FF => 1,
        0x800..=0xFFFF => 2,
        0x1_0000..=0x1F_FFFF => 3,
        0x20_0000..=0x3FF_FFFF => 4,
        _ => 5,
    };
    // The lead byte: one set bit per byte of the sequence, a zero, then the top bits.
    w.put(((0xFF << (7 - extra)) & 0xFF) | u64::from(v >> (6 * extra)), 8);
    for i in (0..extra).rev() {
        w.put(0x80 | u64::from((v >> (6 * i)) & 0x3F), 8);
    }
}

/// One channel of one block, in the smallest of the subframe types.
fn subframe(w: &mut Bits, samples: &[i64], bps: u32) {
    let Some(&first) = samples.first() else { return };
    if samples.iter().all(|&s| s == first) {
        w.put(0, 8); // CONSTANT
        return w.put(first as u64, bps);
    }
    // The FIXED predictor of order n leaves the n-th difference of the signal as its residual.
    let mut diff = samples.to_vec();
    let (mut best, mut order, mut residual) = (u64::MAX, 0, Vec::new());
    for o in 0..=4.min(samples.len() - 1) {
        if o > 0 {
            let mut prev = diff.get(o - 1).copied().unwrap_or(0);
            for d in diff.iter_mut().skip(o) {
                (*d, prev) = (*d - prev, *d);
            }
        }
        let rest = diff.get(o..).unwrap_or_default();
        let sum = rest.iter().map(|r| r.unsigned_abs()).sum();
        if sum < best {
            (best, order, residual) = (sum, o, rest.to_vec());
        }
    }
    // Rice coding: fold the sign into the low bit, then the high bits in unary and `k` low bits.
    let folded: Vec<u64> = residual.iter().map(|&r| ((r << 1) ^ (r >> 63)) as u64).collect();
    let count = folded.len() as u64;
    let (cost, k) = (0..=30u32).map(|k| (count * u64::from(k + 1) + folded.iter().map(|f| f >> k).sum::<u64>(), k)).min().unwrap_or((u64::MAX, 0));
    // A 4-bit parameter reaches 14; larger ones need the 5-bit coding method.
    let param_bits = if k <= 14 { 4 } else { 5 };
    let warmup = samples.get(..order).unwrap_or_default();
    if cost.saturating_add(6 + u64::from(param_bits) + warmup.len() as u64 * u64::from(bps)) >= samples.len() as u64 * u64::from(bps) {
        w.put(0b10, 8); // VERBATIM
        return samples.iter().for_each(|&s| w.put(s as u64, bps));
    }
    w.put(0b1_0000 | (order as u64) << 1, 8); // FIXED
    warmup.iter().for_each(|&s| w.put(s as u64, bps));
    w.put(u64::from(param_bits - 4), 2); // residual coding method
    w.put(0, 4); // partition order 0: one partition
    w.put(u64::from(k), param_bits);
    for f in folded {
        let mut quotient = f >> k;
        while quotient >= 32 {
            w.put(0, 32);
            quotient -= 32;
        }
        w.put(1, quotient as u32 + 1);
        w.put(f, k);
    }
}

/// Encodes a FLAC stream at 16 or 24 bits per sample (anything but 16 means 24). Samples are
/// clipped to full scale and quantised exactly as [`crate::encode_wav`] does; up to 8 channels.
pub fn encode_flac(buf: &AudioBuffer, bits: u8) -> Vec<u8> {
    let bps: u32 = if bits == 16 { 16 } else { 24 };
    let scale = ((1u32 << (bps - 1)) - 1) as f32;
    let channels = buf.channels.len().clamp(1, 8);
    // The frame header can state at most 655350 Hz, and decoders refuse more.
    let rate = buf.sample_rate.clamp(1, 655_350);
    // STREAMINFO counts samples in 36 bits.
    let frames = (buf.frames() as u64).min((1 << 36) - 1) as usize;
    // (sample-rate code, value stored after the frame number, its width)
    let (rate_code, rate_value, rate_bits) = match rate {
        88_200 => (1, 0, 0),
        176_400 => (2, 0, 0),
        192_000 => (3, 0, 0),
        8_000 => (4, 0, 0),
        16_000 => (5, 0, 0),
        22_050 => (6, 0, 0),
        24_000 => (7, 0, 0),
        32_000 => (8, 0, 0),
        44_100 => (9, 0, 0),
        48_000 => (10, 0, 0),
        96_000 => (11, 0, 0),
        r if r <= 0xFFFF => (13, r, 16),
        r if r % 10 == 0 && r / 10 <= 0xFFFF => (14, r / 10, 16),
        _ => (0, 0, 0), // "as in STREAMINFO"
    };

    let mut w = Bits::default();
    w.out.extend_from_slice(b"fLaC");
    w.put(0x80, 8); // the last metadata block, of type STREAMINFO
    w.put(34, 24);
    w.put(BLOCK as u64, 16);
    w.put(BLOCK as u64, 16);
    w.put(0, 48); // smallest and largest frame size, patched below
    w.put(u64::from(rate), 20);
    w.put(channels as u64 - 1, 3);
    w.put(u64::from(bps) - 1, 5);
    w.put(frames as u64, 36);
    w.out.extend_from_slice(&[0; 16]); // MD5, patched below

    let mut md5 = md5::Md5::default();
    let mut pcm = Vec::new();
    let mut block = vec![Vec::with_capacity(BLOCK); channels];
    let (mut smallest, mut largest) = (u32::MAX, 0u32);
    for (number, start) in (0..frames).step_by(BLOCK).enumerate() {
        let len = BLOCK.min(frames - start);
        for (source, samples) in block.iter_mut().enumerate() {
            samples.clear();
            samples.extend((start..start + len).map(|i| match buf.channels.get(source).and_then(|c| c.get(i)) {
                Some(s) if s.is_finite() => (s.clamp(-1.0, 1.0) * scale).round() as i64,
                _ => 0,
            }));
        }
        // The MD5 covers the interleaved samples as little-endian integers.
        pcm.clear();
        for i in 0..len {
            for sample in block.iter().filter_map(|samples| samples.get(i)) {
                pcm.extend_from_slice(sample.to_le_bytes().get(..bps as usize / 8).unwrap_or_default());
            }
        }
        md5.update(&pcm);

        let frame = w.out.len();
        w.put(0xFFF8, 16); // sync code, fixed block size
        w.put(if len == BLOCK { 0b1100 } else { 0b0111 }, 4);
        w.put(rate_code, 4);
        w.put(channels as u64 - 1, 4); // independent channels
        w.put(if bps == 16 { 0b1000 } else { 0b1100 }, 4); // sample size, and a reserved zero bit
        coded_number(&mut w, number as u32);
        if len != BLOCK {
            w.put(len as u64 - 1, 16);
        }
        w.put(u64::from(rate_value), rate_bits);
        w.put(crc(w.out.get(frame..).unwrap_or_default(), 8, 0x07), 8);
        for samples in &block {
            subframe(&mut w, samples, bps);
        }
        w.align();
        w.put(crc(w.out.get(frame..).unwrap_or_default(), 16, 0x8005), 16);
        let size = (w.out.len() - frame) as u32;
        (smallest, largest) = (smallest.min(size), largest.max(size));
    }
    if largest > 0
        && let Some(sizes) = w.out.get_mut(12..18)
    {
        sizes.iter_mut().zip(smallest.to_be_bytes().into_iter().skip(1).chain(largest.to_be_bytes().into_iter().skip(1))).for_each(|(d, s)| *d = s);
    }
    if let Some(digest) = w.out.get_mut(26..42) {
        digest.copy_from_slice(&md5.finish());
    }
    w.out
}

/// The MD5 message digest (RFC 1321), which FLAC stores so decoders can verify their output.
mod md5 {
    const SHIFTS: [u32; 16] = [7, 12, 17, 22, 5, 9, 14, 20, 4, 11, 16, 23, 6, 10, 15, 21];
    /// `floor(2^32 · |sin(i + 1)|)`
    const SINES: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613, 0xfd469501, 0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be,
        0x6b901122, 0xfd987193, 0xa679438e, 0x49b40821, 0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d, 0x02441453, 0xd8a1e681, 0xe7d3fbc8,
        0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed, 0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a, 0xfffa3942, 0x8771f681, 0x6d9d6122, 0xfde5380c,
        0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70, 0x289b7ec6, 0xeaa127fa, 0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665,
        0xf4292244, 0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1, 0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1,
        0xf7537e82, 0xbd3af235, 0x2ad7d2bb, 0xeb86d391,
    ];

    pub struct Md5 {
        state: [u32; 4],
        /// Input that hasn't filled a 64-byte block yet.
        pending: Vec<u8>,
        len: u64,
    }

    impl Default for Md5 {
        fn default() -> Self {
            Md5 { state: [0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476], pending: Vec::new(), len: 0 }
        }
    }

    impl Md5 {
        pub fn update(&mut self, data: &[u8]) {
            self.len = self.len.wrapping_add(data.len() as u64);
            self.pending.extend_from_slice(data);
            let mut blocks = self.pending.chunks_exact(64);
            for block in &mut blocks {
                let mut words = [0u32; 16];
                for (word, bytes) in words.iter_mut().zip(block.chunks_exact(4)) {
                    *word = bytes.iter().rev().fold(0, |w, &b| (w << 8) | u32::from(b));
                }
                let [mut a, mut b, mut c, mut d] = self.state;
                for (i, sine) in SINES.iter().enumerate() {
                    let (mix, word) = match i / 16 {
                        0 => ((b & c) | (!b & d), i),
                        1 => ((d & b) | (!d & c), 5 * i + 1),
                        2 => (b ^ c ^ d, 3 * i + 5),
                        _ => (c ^ (b | !d), 7 * i),
                    };
                    let sum = mix.wrapping_add(a).wrapping_add(*sine).wrapping_add(words[word % 16]);
                    (a, d, c, b) = (d, c, b, b.wrapping_add(sum.rotate_left(SHIFTS[i / 16 * 4 + i % 4])));
                }
                for (state, v) in self.state.iter_mut().zip([a, b, c, d]) {
                    *state = state.wrapping_add(v);
                }
            }
            self.pending = blocks.remainder().to_vec();
        }

        pub fn finish(mut self) -> [u8; 16] {
            let bits = self.len.wrapping_mul(8);
            // A set bit, zeros up to 8 bytes short of a block, then the message length in bits.
            let mut padding = vec![0u8; 1 + (119 - (self.len % 64) as usize) % 64];
            padding[0] = 0x80;
            padding.extend_from_slice(&bits.to_le_bytes());
            self.update(&padding);
            let mut digest = [0; 16];
            for (out, byte) in digest.iter_mut().zip(self.state.iter().flat_map(|word| word.to_le_bytes())) {
                *out = byte;
            }
            digest
        }
    }

    #[cfg(test)]
    pub fn hex(data: &[u8]) -> String {
        let mut md5 = Md5::default();
        // Fed in uneven pieces, so buffering across block boundaries is exercised.
        data.chunks(7).for_each(|piece| md5.update(piece));
        md5.finish().iter().map(|b| format!("{b:02x}")).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{WavFormat, decode, encode_wav};
    use symphonia::core::codecs::DecoderOptions;
    use symphonia::core::formats::FormatOptions;
    use symphonia::core::io::MediaSourceStream;
    use symphonia::core::meta::MetadataOptions;
    use symphonia::core::probe::Hint;

    fn sine(frames: usize, channels: usize, rate: u32) -> AudioBuffer {
        let ch = |c: usize| (0..frames).map(|i| (i as f32 * 440.0 * std::f32::consts::TAU / rate as f32 + c as f32).sin() * 0.8).collect();
        AudioBuffer { sample_rate: rate, channels: (0..channels).map(ch).collect() }
    }

    fn noise(frames: usize) -> AudioBuffer {
        let mut seed = 0x2545_F491u32;
        let mut next = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as f32 / (1 << 23) as f32 - 1.0
        };
        AudioBuffer { sample_rate: 48000, channels: vec![(0..frames).map(|_| next()).collect(), (0..frames).map(|_| next()).collect()] }
    }

    /// Whether the decoder's own MD5 of what it decoded matches the one in STREAMINFO.
    fn md5_verifies(flac: Vec<u8>) -> bool {
        let stream = MediaSourceStream::new(Box::new(std::io::Cursor::new(flac)), Default::default());
        let mut format = symphonia::default::get_probe().format(&Hint::new(), stream, &FormatOptions::default(), &MetadataOptions::default()).unwrap().format;
        let mut decoder = symphonia::default::get_codecs().make(&format.tracks()[0].codec_params, &DecoderOptions { verify: true }).unwrap();
        while let Ok(packet) = format.next_packet() {
            decoder.decode(&packet).unwrap();
        }
        decoder.finalize().verify_ok == Some(true)
    }

    /// Encodes, decodes and compares every sample with the integer the encoder was given.
    fn round_trip(src: &AudioBuffer, bits: u8) -> Vec<u8> {
        let flac = encode_flac(src, bits);
        let back = decode(flac.clone(), Some("flac")).unwrap();
        assert_eq!((back.sample_rate, back.channels.len(), back.frames()), (src.sample_rate, src.channels.len(), src.frames()));
        let (scale, unit) = (((1u32 << (bits - 1)) - 1) as f32, (1u32 << (bits - 1)) as f32);
        for (c, (a, b)) in src.channels.iter().zip(&back.channels).enumerate() {
            for (i, (a, b)) in a.iter().zip(b).enumerate() {
                assert_eq!((a.clamp(-1.0, 1.0) * scale).round(), b * unit, "{bits} bits, channel {c}, frame {i} of {}", src.frames());
            }
        }
        assert!(md5_verifies(flac.clone()), "MD5 at {bits} bits, {} frames", src.frames());
        flac
    }

    #[test]
    fn md5_matches_the_rfc_1321_test_suite() {
        for (text, digest) in [
            ("", "d41d8cd98f00b204e9800998ecf8427e"),
            ("a", "0cc175b9c0f1b6a831c399e269772661"),
            ("abc", "900150983cd24fb0d6963f7d28e17f72"),
            ("message digest", "f96b697d7cb7938d525a2f31aaf161d0"),
            ("abcdefghijklmnopqrstuvwxyz", "c3fcd3d76192e4007dfb496cca67e13b"),
            ("ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789", "d174ab98d277d9f5a5611c2c9f419d9f"),
            ("12345678901234567890123456789012345678901234567890123456789012345678901234567890", "57edf4a22be3c955ac49da2e2107b67a"),
        ] {
            assert_eq!(md5::hex(text.as_bytes()), digest, "{text:?}");
        }
    }

    #[test]
    fn round_trips_bit_exactly_at_both_depths_mono_and_stereo() {
        for bits in [16, 24] {
            for channels in [1, 2] {
                // One sample, a short last block, exactly one block, one sample over, several blocks and an odd length.
                for frames in [1, 2, 5, 15, 4095, 4096, 4097, 10_001] {
                    round_trip(&sine(frames, channels, 44100), bits);
                }
            }
        }
    }

    #[test]
    fn round_trips_silence_full_scale_noise_and_ragged_channels() {
        for bits in [16, 24] {
            let silence = round_trip(&AudioBuffer { sample_rate: 48000, channels: vec![vec![0.0; 9000]; 2] }, bits);
            assert!(silence.len() < 120, "silence is three constant frames: {}", silence.len());
            // Alternating full scale, beyond it and non-finite samples: clipped like the WAV encoder does.
            let square = (0..5000).map(|i| if i % 2 == 0 { 1.0 } else { -1.0 }).collect();
            let loud = (0..5000).map(|i| if i % 3 == 0 { 7.0 } else { -7.0 }).collect();
            round_trip(&AudioBuffer { sample_rate: 96000, channels: vec![square, loud] }, bits);
            let dc = AudioBuffer { sample_rate: 8000, channels: vec![vec![1.0; 4100], vec![-1.0; 4100]] };
            round_trip(&dc, bits);
            // Noise doesn't compress: the verbatim fallback keeps it from growing.
            let noise = noise(6000);
            assert!(round_trip(&noise, bits).len() < encode_wav(&noise, WavFormat::from_bits(u64::from(bits)).unwrap()).len() + 100);
        }
        let ragged = AudioBuffer { sample_rate: 8000, channels: vec![vec![0.5, f32::NAN, -0.25], vec![0.5]] };
        let back = decode(encode_flac(&ragged, 16), None).unwrap();
        assert_eq!((back.channels[0][1], back.channels[1][1], back.channels[1][2]), (0.0, 0.0, 0.0));
        assert!(md5_verifies(encode_flac(&ragged, 24)));
    }

    #[test]
    fn unusual_rates_many_frames_and_empty_input() {
        // Rates outside the frame header's table are stored in Hz, in tens of Hz, or left to STREAMINFO.
        for rate in [11025, 37800, 352_800, 123_457, 0, u32::MAX] {
            let src = sine(300, 1, rate);
            let back = decode(encode_flac(&src, 16), Some("flac")).unwrap();
            assert_eq!((back.sample_rate, back.frames()), (rate.clamp(1, 655_350), 300));
        }
        // More than 127 frames: the frame number takes two bytes.
        round_trip(&sine(130 * BLOCK + 17, 1, 22050), 16);
        let mut w = Bits::default();
        for v in [0x7F, 0x80, 0x7FF, 0x800, 0xFFFF, 0x1_0000, 0x1F_FFFF, 0x20_0000, 0x3FF_FFFF, 0x400_0000, 0x7FFF_FFFF] {
            coded_number(&mut w, v);
        }
        #[rustfmt::skip]
        assert_eq!(w.out, [
            0x7F, 0xC2, 0x80, 0xDF, 0xBF, 0xE0, 0xA0, 0x80, 0xEF, 0xBF, 0xBF, 0xF0, 0x90, 0x80, 0x80, 0xF7, 0xBF, 0xBF, 0xBF,
            0xF8, 0x88, 0x80, 0x80, 0x80, 0xFB, 0xBF, 0xBF, 0xBF, 0xBF, 0xFC, 0x84, 0x80, 0x80, 0x80, 0x80, 0xFD, 0xBF, 0xBF, 0xBF, 0xBF, 0xBF,
        ]);
        // No audio: a valid header and no frames.
        assert_eq!(encode_flac(&AudioBuffer::default(), 16).len(), 42);
        // More channels than FLAC has: the first eight are kept.
        let wide = AudioBuffer { sample_rate: 44100, channels: vec![vec![0.25; 64]; 11] };
        assert_eq!(decode(encode_flac(&wide, 24), None).unwrap().channels.len(), 8);
    }

    #[test]
    fn checksums_match_their_reference_values() {
        // The standard check values of CRC-8 and CRC-16/UMTS over "123456789".
        assert_eq!((crc(b"123456789", 8, 0x07), crc(b"123456789", 16, 0x8005)), (0xF4, 0xFEE8));
        // The MD5 check in these tests is a real one: a wrong digest in STREAMINFO is noticed.
        let mut flac = encode_flac(&sine(5000, 2, 44100), 16);
        flac[30] ^= 1;
        assert!(!md5_verifies(flac));
    }

    #[test]
    fn a_sine_wave_is_much_smaller_than_wav() {
        let src = sine(44100, 2, 44100);
        for (bits, format) in [(16, WavFormat::Pcm16), (24, WavFormat::Pcm24)] {
            let (flac, wav) = (round_trip(&src, bits).len(), encode_wav(&src, format).len());
            assert!(flac * 10 < wav * 6, "{bits} bits: {flac} bytes of FLAC against {wav} of WAV");
        }
    }
}
