//! MIDI input and output: the seams a host with MIDI ports fills in, and the messages LoopCraft
//! takes from a port. Notes, control changes and the pitch wheel are parsed from the MIDI 1.0
//! channel-voice messages, and the clock, start, continue, stop and song position of a device
//! that leads the time with when they arrived; everything else a keyboard sends (aftertouch,
//! program changes) is ignored.

use std::collections::BTreeSet;

use loopcraft_midi::sync::{Cue, SyncMessage};
use loopcraft_project::PITCH_BEND;

/// A key going down or up on a MIDI keyboard, and the MIDI channel it came on (which only the
/// performance pads go by: a keyboard plays on any channel).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MidiNote {
    /// 0..=15.
    pub channel: u8,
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
            0x90 => Some(MidiNote { channel: status & 0x0F, key, vel }),
            0x80 => Some(MidiNote { channel: status & 0x0F, key, vel: 0 }),
            _ => None,
        }
    }
}

/// A controller that moved: a knob, a slider, a pedal or the pitch wheel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MidiControl {
    /// The MIDI channel, 0..=15.
    pub channel: u8,
    /// The controller number, 0..=119; [`PITCH_BEND`] for the pitch wheel.
    pub cc: u8,
    /// Where it stands, 0..1.
    pub value: f32,
}

impl MidiControl {
    /// As [`MidiNote::parse`], for a control change or a pitch bend. Controllers 120..=127 are
    /// channel mode messages (all notes off and the like), not controls.
    pub fn parse(message: &[u8]) -> Option<MidiControl> {
        let (&status, &a, &b) = (message.first()?, message.get(1)?, message.get(2)?);
        if a > 127 || b > 127 {
            return None;
        }
        let (cc, value) = match status & 0xF0 {
            0xB0 if a < 120 => (a, f32::from(b) / 127.0),
            // Fourteen bits, the low seven first.
            0xE0 => (PITCH_BEND, f32::from(u16::from(b) << 7 | u16::from(a)) / 16383.0),
            _ => return None,
        };
        Some(MidiControl { channel: status & 0x0F, cc, value })
    }
}

/// What LoopCraft takes from a MIDI input port.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MidiEvent {
    Note(MidiNote),
    Control(MidiControl),
    /// What a device that leads the time sent, and when it arrived (microseconds, on the port's
    /// own clock): the tempo is worked out from when its clocks came.
    Sync {
        message: SyncMessage,
        micros: u64,
    },
}

impl MidiEvent {
    /// One complete message as a port delivers it; `None` for everything that is not taken.
    pub fn parse(message: &[u8]) -> Option<MidiEvent> {
        MidiNote::parse(message).map(MidiEvent::Note).or_else(|| MidiControl::parse(message).map(MidiEvent::Control))
    }

    /// As [`MidiEvent::parse`], with sync messages taken too: they arrived at `micros`.
    pub fn parse_at(message: &[u8], micros: u64) -> Option<MidiEvent> {
        MidiEvent::parse(message).or_else(|| SyncMessage::parse(message).map(|message| MidiEvent::Sync { message, micros }))
    }
}

/// The system's MIDI input ports, supplied by hosts that have them.
pub trait MidiInputHost {
    /// The names of the ports that are connected.
    fn ports(&self) -> Vec<String>;
    /// Closes what is open, then opens the named ports. A name that is not connected is skipped;
    /// a port that is there but will not open is the error.
    fn open(&mut self, ports: &BTreeSet<String>) -> Result<(), String>;
    /// What arrived on the open ports since the last call, in order.
    fn poll(&mut self) -> Vec<MidiEvent>;
}

/// The system's MIDI output ports, supplied by hosts that have them.
pub trait MidiOutputHost {
    /// The names of the ports that are connected.
    fn ports(&self) -> Vec<String>;
    /// Closes what is open, then opens the named port; an empty name leaves the output closed. A
    /// name that is not connected is skipped; a port that is there but will not open is the error.
    fn open(&mut self, port: &str) -> Result<(), String>;
    /// Sends one complete message (status byte first) to the open port; nothing when none is open.
    fn send(&mut self, message: &[u8]);
    /// The transport as it is now and what the sync sends, once a frame: the host times the
    /// clock and time code from it on a clock of its own (`loopcraft_midi::sync::Master`), so
    /// they go out evenly whatever the frame rate.
    fn cue(&mut self, cue: Cue);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_notes_are_taken_from_a_port() {
        let note = |channel, key, vel| Some(MidiNote { channel, key, vel });
        assert_eq!(MidiNote::parse(&[0x90, 60, 100]), note(0, 60, 100));
        assert_eq!(MidiNote::parse(&[0x9F, 127, 1]), note(15, 127, 1), "any MIDI channel");
        assert_eq!(MidiNote::parse(&[0x90, 60, 0]), note(0, 60, 0), "velocity 0 is a note off");
        assert_eq!(MidiNote::parse(&[0x83, 60, 64]), note(3, 60, 0), "release velocity is not kept");
        for ignored in
            [&[][..], &[0x90], &[0x90, 60], &[0xB0, 7, 100], &[0xE0, 0, 64], &[0xF8], &[0xF0, 1, 2, 0xF7], &[60, 100, 0], &[0x90, 200, 100], &[0x90, 60, 128]]
        {
            assert_eq!(MidiNote::parse(ignored), None, "{ignored:?}");
        }
    }

    #[test]
    fn controllers_and_the_pitch_wheel_are_taken_with_their_channel() {
        let control = |channel, cc, value| Some(MidiEvent::Control(MidiControl { channel, cc, value }));
        assert_eq!(MidiEvent::parse(&[0xB0, 7, 127]), control(0, 7, 1.0));
        assert_eq!(MidiEvent::parse(&[0xB3, 74, 0]), control(3, 74, 0.0));
        assert_eq!(MidiEvent::parse(&[0xE1, 0x7F, 0x7F]), control(1, PITCH_BEND, 1.0));
        assert_eq!(MidiEvent::parse(&[0xE0, 0, 0]), control(0, PITCH_BEND, 0.0));
        assert_eq!(MidiEvent::parse(&[0x90, 60, 100]), Some(MidiEvent::Note(MidiNote { channel: 0, key: 60, vel: 100 })));
        for ignored in [&[0xB0, 123, 0][..], &[0xB0, 7], &[0xB0, 7, 200], &[0xE0, 200, 0], &[0xC0, 5, 0], &[0xD0, 64, 0], &[0xF8]] {
            assert_eq!(MidiEvent::parse(ignored), None, "{ignored:?}");
        }
    }

    #[test]
    fn sync_messages_are_taken_with_when_they_arrived() {
        assert_eq!(MidiEvent::parse_at(&[0xF8], 7), Some(MidiEvent::Sync { message: SyncMessage::Clock, micros: 7 }));
        assert_eq!(MidiEvent::parse_at(&[0xF2, 4, 0], 9), Some(MidiEvent::Sync { message: SyncMessage::Position(4), micros: 9 }));
        assert_eq!(MidiEvent::parse_at(&[0xB0, 7, 127], 1), MidiEvent::parse(&[0xB0, 7, 127]));
        assert_eq!(MidiEvent::parse_at(&[0xFE], 1), None, "active sensing is not taken");
    }
}
