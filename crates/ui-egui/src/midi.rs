//! MIDI input: the seam a host with MIDI ports fills in, and the one message LoopCraft takes from
//! a port. Notes are parsed from the MIDI 1.0 channel-voice messages; everything else a keyboard
//! sends (controllers, pitch bend, clock) is ignored for now.

use std::collections::BTreeSet;

/// A key going down or up on a MIDI keyboard, whatever its MIDI channel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MidiNote {
    /// 0..=127; C5 is 60.
    pub key: u8,
    /// 1..=127 for a key going down; 0 for one coming up.
    pub vel: u8,
}

impl MidiNote {
    /// One complete message as a port delivers it (status byte first). Anything but a note on or
    /// off, and anything cut short or out of range, is `None`.
    pub fn parse(message: &[u8]) -> Option<MidiNote> {
        let (&status, &key, &vel) = (message.first()?, message.get(1)?, message.get(2)?);
        if key > 127 || vel > 127 {
            return None;
        }
        match status & 0xF0 {
            // A note on at velocity 0 is how many keyboards say note off.
            0x90 => Some(MidiNote { key, vel }),
            0x80 => Some(MidiNote { key, vel: 0 }),
            _ => None,
        }
    }
}

/// The system's MIDI input ports, supplied by hosts that have them.
pub trait MidiInputHost {
    /// The names of the ports that are connected.
    fn ports(&self) -> Vec<String>;
    /// Closes what is open, then opens the named ports. A name that is not connected is skipped;
    /// a port that is there but will not open is the error.
    fn open(&mut self, ports: &BTreeSet<String>) -> Result<(), String>;
    /// The notes that arrived on the open ports since the last call, in order.
    fn poll(&mut self) -> Vec<MidiNote>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_notes_are_taken_from_a_port() {
        let note = |key, vel| Some(MidiNote { key, vel });
        assert_eq!(MidiNote::parse(&[0x90, 60, 100]), note(60, 100));
        assert_eq!(MidiNote::parse(&[0x9F, 127, 1]), note(127, 1), "any MIDI channel");
        assert_eq!(MidiNote::parse(&[0x90, 60, 0]), note(60, 0), "velocity 0 is a note off");
        assert_eq!(MidiNote::parse(&[0x83, 60, 64]), note(60, 0), "release velocity is not kept");
        for ignored in
            [&[][..], &[0x90], &[0x90, 60], &[0xB0, 7, 100], &[0xE0, 0, 64], &[0xF8], &[0xF0, 1, 2, 0xF7], &[60, 100, 0], &[0x90, 200, 100], &[0x90, 60, 128]]
        {
            assert_eq!(MidiNote::parse(ignored), None, "{ignored:?}");
        }
    }
}
