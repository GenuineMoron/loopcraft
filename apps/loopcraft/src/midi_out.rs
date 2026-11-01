//! MIDI output through midir: the port chosen in the settings window.
//!
//! The app sends from its own thread, a frame's worth at a time (see `LoopcraftApp::midi_output`
//! in the UI crate for what that means for timing); nothing here is called from the audio callback.

use loopcraft_ui_egui::midi::MidiOutputHost;
use midir::{MidiOutput, MidiOutputConnection};

#[derive(Default)]
pub struct MidirOut {
    /// The open port; dropping the connection closes it.
    open: Option<MidiOutputConnection>,
}

/// A fresh client: midir gives one away with every connection it makes.
fn client() -> Result<MidiOutput, String> {
    MidiOutput::new("LoopCraft").map_err(|e| e.to_string())
}

impl MidiOutputHost for MidirOut {
    fn ports(&self) -> Vec<String> {
        client().map(|c| c.ports().iter().filter_map(|port| c.port_name(port).ok()).collect()).unwrap_or_default()
    }

    fn open(&mut self, name: &str) -> Result<(), String> {
        self.open = None;
        if name.is_empty() {
            return Ok(());
        }
        let client = client()?;
        let Some(port) = client.ports().into_iter().find(|port| client.port_name(port).is_ok_and(|n| n == name)) else { return Ok(()) };
        self.open = Some(client.connect(&port, "loopcraft-out").map_err(|e| format!("{name}: {e}"))?);
        Ok(())
    }

    fn send(&mut self, message: &[u8]) {
        // A port that was unplugged mid-song drops what is sent to it: the song plays on.
        if let Some(port) = self.open.as_mut() {
            let _ = port.send(message);
        }
    }
}
