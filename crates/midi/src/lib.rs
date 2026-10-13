//! Standard MIDI Files (SMF formats 0 and 1), read and written from the MIDI 1.0 file
//! specification. Only what a sequencer exchanges is modelled: notes, tempo and track names;
//! other events are skipped on read. No dependencies.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub start: u32,
    pub len: u32,
    pub key: u8,
    /// 1..=127
    pub vel: u8,
    pub channel: u8,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Track {
    pub name: String,
    pub notes: Vec<Note>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Smf {
    /// Ticks per quarter note.
    pub ppq: u16,
    /// The first tempo in the file, in beats per minute.
    pub tempo: f32,
    pub tracks: Vec<Track>,
}

#[derive(Debug, PartialEq)]
pub enum Error {
    NotMidi,
    /// The file ends mid-event or a length points past its end.
    Truncated,
    /// SMPTE time division: frames, not beats.
    Unsupported(&'static str),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::NotMidi => write!(f, "not a Standard MIDI File"),
            Error::Truncated => write!(f, "the MIDI file is truncated or damaged"),
            Error::Unsupported(what) => write!(f, "unsupported MIDI file: {what}"),
        }
    }
}

impl std::error::Error for Error {}

fn varlen(out: &mut Vec<u8>, value: u32) {
    let value = value.min(0x0FFF_FFFF);
    for shift in [21, 14, 7] {
        if value >> shift != 0 {
            out.push(((value >> shift) & 0x7F) as u8 | 0x80);
        }
    }
    out.push((value & 0x7F) as u8);
}

fn chunk(out: &mut Vec<u8>, id: &[u8; 4], body: &[u8]) {
    out.extend_from_slice(id);
    out.extend_from_slice(&(body.len() as u32).to_be_bytes());
    out.extend_from_slice(body);
}

fn meta(out: &mut Vec<u8>, delta: u32, kind: u8, data: &[u8]) {
    varlen(out, delta);
    out.extend_from_slice(&[0xFF, kind]);
    varlen(out, data.len() as u32);
    out.extend_from_slice(data);
}

/// Writes a format 1 file: a tempo track, then one track per [`Track`].
pub fn write(smf: &Smf) -> Vec<u8> {
    let mut out = Vec::new();
    let mut header = Vec::new();
    header.extend_from_slice(&1u16.to_be_bytes());
    header.extend_from_slice(&(smf.tracks.len().min(u16::MAX as usize - 1) as u16 + 1).to_be_bytes());
    header.extend_from_slice(&smf.ppq.clamp(1, 0x7FFF).to_be_bytes());
    chunk(&mut out, b"MThd", &header);

    let mut conductor = Vec::new();
    let micros = (60_000_000.0 / f64::from(smf.tempo.clamp(1.0, 2000.0))) as u32;
    meta(&mut conductor, 0, 0x51, &micros.to_be_bytes()[1..]);
    meta(&mut conductor, 0, 0x2F, &[]);
    chunk(&mut out, b"MTrk", &conductor);

    for track in smf.tracks.iter().take(u16::MAX as usize - 1) {
        let mut body = Vec::new();
        meta(&mut body, 0, 0x03, track.name.as_bytes());
        // (tick, is note-on, note): note-offs sort before note-ons at the same tick.
        let mut events: Vec<(u32, bool, &Note)> =
            track.notes.iter().flat_map(|n| [(n.start, true, n), (n.start.saturating_add(n.len.max(1)), false, n)]).collect();
        events.sort_by_key(|(tick, on, _)| (*tick, *on));
        let mut last = 0;
        for (tick, on, n) in events {
            varlen(&mut body, tick - last);
            last = tick;
            body.extend_from_slice(&[if on { 0x90 } else { 0x80 } | (n.channel & 0x0F), n.key & 0x7F, if on { n.vel.clamp(1, 127) } else { 0 }]);
        }
        meta(&mut body, 0, 0x2F, &[]);
        chunk(&mut out, b"MTrk", &body);
    }
    out
}

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], Error> {
        let end = self.pos.checked_add(n).ok_or(Error::Truncated)?;
        let slice = self.data.get(self.pos..end).ok_or(Error::Truncated)?;
        self.pos = end;
        Ok(slice)
    }

    fn byte(&mut self) -> Result<u8, Error> {
        self.take(1)?.first().copied().ok_or(Error::Truncated)
    }

    fn u16(&mut self) -> Result<u16, Error> {
        let b = self.take(2)?;
        Ok(u16::from_be_bytes([b[0], b[1]]))
    }

    fn u32(&mut self) -> Result<u32, Error> {
        let b = self.take(4)?;
        Ok(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn varlen(&mut self) -> Result<u32, Error> {
        let mut value = 0u32;
        for _ in 0..4 {
            let b = self.byte()?;
            value = (value << 7) | u32::from(b & 0x7F);
            if b & 0x80 == 0 {
                return Ok(value);
            }
        }
        Err(Error::Truncated)
    }

    fn done(&self) -> bool {
        self.pos >= self.data.len()
    }
}

fn read_track(data: &[u8], tempo: &mut Option<f32>) -> Result<Track, Error> {
    let mut r = Reader { data, pos: 0 };
    let mut track = Track::default();
    // Sounding notes by (channel, key): start tick and velocity.
    let mut open: Vec<(u8, u8, u32, u8)> = Vec::new();
    let (mut tick, mut status) = (0u32, 0u8);
    let end_note = |track: &mut Track, open: &mut Vec<(u8, u8, u32, u8)>, channel: u8, key: u8, tick: u32| {
        if let Some(i) = open.iter().position(|o| o.0 == channel && o.1 == key) {
            let (_, _, start, vel) = open.remove(i);
            track.notes.push(Note { start, len: tick.saturating_sub(start).max(1), key, vel, channel });
        }
    };
    while !r.done() {
        tick = tick.saturating_add(r.varlen()?);
        let first = r.byte()?;
        match first {
            0xFF => {
                let kind = r.byte()?;
                let len = r.varlen()? as usize;
                let body = r.take(len)?;
                match (kind, body) {
                    (0x2F, _) => break,
                    (0x03, name) => track.name = String::from_utf8_lossy(name).into_owned(),
                    (0x51, [a, b, c]) if tempo.is_none() => {
                        let micros = u32::from_be_bytes([0, *a, *b, *c]).max(1);
                        *tempo = Some(60_000_000.0 / micros as f32);
                    }
                    _ => {}
                }
            }
            0xF0 | 0xF7 => {
                let len = r.varlen()? as usize;
                r.take(len)?;
            }
            _ => {
                // Running status: a data byte here reuses the previous status.
                let data1 = if first & 0x80 != 0 {
                    status = first;
                    r.byte()?
                } else {
                    first
                };
                let (kind, channel) = (status & 0xF0, status & 0x0F);
                match kind {
                    0x80 | 0x90 => {
                        let vel = r.byte()?;
                        let key = data1 & 0x7F;
                        // A new note-on ends a note still sounding on the same key.
                        end_note(&mut track, &mut open, channel, key, tick);
                        if kind == 0x90 && vel > 0 {
                            open.push((channel, key, tick, vel & 0x7F));
                        }
                    }
                    0xA0 | 0xB0 | 0xE0 => {
                        r.byte()?;
                    }
                    0xC0 | 0xD0 => {}
                    _ => return Err(Error::Truncated),
                }
            }
        }
    }
    // Notes never released end where the track does.
    for (channel, key, _, _) in open.clone() {
        end_note(&mut track, &mut open, channel, key, tick);
    }
    track.notes.sort_by_key(|n| (n.start, n.key));
    Ok(track)
}

/// Reads a format 0 or 1 file. Tracks without notes (the tempo track) are dropped.
pub fn read(data: &[u8]) -> Result<Smf, Error> {
    let mut r = Reader { data, pos: 0 };
    if r.take(4).map_err(|_| Error::NotMidi)? != b"MThd" {
        return Err(Error::NotMidi);
    }
    let header_len = r.u32()? as usize;
    let mut header = Reader { data: r.take(header_len)?, pos: 0 };
    let (_format, _count, division) = (header.u16()?, header.u16()?, header.u16()?);
    if division & 0x8000 != 0 || division == 0 {
        return Err(Error::Unsupported("SMPTE time division"));
    }
    let mut smf = Smf { ppq: division, tempo: 120.0, tracks: Vec::new() };
    let mut tempo = None;
    while !r.done() {
        let Ok(id) = r.take(4) else { break };
        let len = r.u32()? as usize;
        // A final chunk cut short still yields the events that are there.
        let body = match r.take(len) {
            Ok(body) => body,
            Err(_) => r.take(data.len() - r.pos)?,
        };
        if id == b"MTrk" {
            let track = read_track(body, &mut tempo)?;
            if !track.notes.is_empty() {
                smf.tracks.push(track);
            }
        }
    }
    smf.tempo = tempo.filter(|t| t.is_finite()).unwrap_or(120.0);
    Ok(smf)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song() -> Smf {
        Smf {
            ppq: 96,
            tempo: 126.0,
            tracks: vec![
                Track {
                    name: "Bass".into(),
                    notes: vec![Note { start: 0, len: 48, key: 33, vel: 100, channel: 0 }, Note { start: 96, len: 20000, key: 36, vel: 1, channel: 0 }],
                },
                Track { name: "Chords".into(), notes: (0..3).map(|i| Note { start: 384, len: 360, key: 57 + i * 4, vel: 90, channel: 1 }).collect() },
            ],
        }
    }

    #[test]
    fn round_trip() {
        let back = read(&write(&song())).unwrap();
        assert_eq!(back.tracks, song().tracks);
        assert_eq!(back.ppq, 96);
        assert!((back.tempo - 126.0).abs() < 0.01);
    }

    #[test]
    fn reads_running_status_format_0_and_note_on_velocity_zero() {
        let mut body = vec![0x00, 0x90, 60, 100, 0x30, 64, 90, 0x30, 60, 0, 0x00, 64, 0];
        body.extend_from_slice(&[0x00, 0xFF, 0x2F, 0x00]);
        let mut file = Vec::new();
        chunk(&mut file, b"MThd", &[0, 0, 0, 1, 0, 96]);
        chunk(&mut file, b"MTrk", &body);
        let smf = read(&file).unwrap();
        assert_eq!(smf.tracks[0].notes, [Note { start: 0, len: 96, key: 60, vel: 100, channel: 0 }, Note { start: 48, len: 48, key: 64, vel: 90, channel: 0 }]);
        assert_eq!(smf.tempo, 120.0);
    }

    #[test]
    fn damaged_files_are_errors_not_panics() {
        assert_eq!(read(b""), Err(Error::NotMidi));
        assert_eq!(read(b"RIFFxxxxWAVE"), Err(Error::NotMidi));
        let good = write(&song());
        for cut in 0..good.len() {
            let _ = read(&good[..cut]);
        }
        let mut smpte = good.clone();
        smpte[12] = 0xE7;
        assert!(matches!(read(&smpte), Err(Error::Unsupported(_))));
        // Every byte flipped, one at a time: must return, never panic or hang.
        for i in 0..good.len() {
            let mut bad = good.clone();
            bad[i] ^= 0xFF;
            let _ = read(&bad);
        }
    }

    #[test]
    fn varlen_encoding_matches_the_specification_examples() {
        for (value, bytes) in [
            (0u32, vec![0x00]),
            (0x7F, vec![0x7F]),
            (0x80, vec![0x81, 0x00]),
            (0x3FFF, vec![0xFF, 0x7F]),
            (0x200000, vec![0x81, 0x80, 0x80, 0x00]),
            (0x0FFFFFFF, vec![0xFF, 0xFF, 0xFF, 0x7F]),
        ] {
            let mut out = Vec::new();
            varlen(&mut out, value);
            assert_eq!(out, bytes, "{value:#x}");
            assert_eq!(Reader { data: &bytes, pos: 0 }.varlen().unwrap(), value);
        }
    }
}
