//! MIDI input through midir: the ports switched on in the settings window.
//!
//! midir calls back on a thread of its own for every message a port delivers. The callback keeps
//! only what LoopCraft takes (notes and controllers), hands it over a channel and wakes the window; the app takes them from there on
//! its next frame, so nothing here touches the project or the renderer.

use std::collections::BTreeSet;
use std::sync::mpsc::{self, Receiver, Sender};

use loopcraft_ui_egui::midi::{MidiEvent, MidiInputHost};
use midir::{Ignore, MidiInput, MidiInputConnection};

pub struct MidirIn {
    /// Woken when something arrives: the window may be idle.
    ctx: egui::Context,
    tx: Sender<MidiEvent>,
    rx: Receiver<MidiEvent>,
    /// The open ports; dropping a connection closes it.
    open: Vec<MidiInputConnection<()>>,
}

/// A fresh client: midir gives one away with every connection it makes.
fn client() -> Result<MidiInput, String> {
    let mut client = MidiInput::new("LoopCraft").map_err(|e| e.to_string())?;
    // System exclusive, clock and active sensing would only be thrown away again.
    client.ignore(Ignore::All);
    Ok(client)
}

impl MidirIn {
    pub fn new(ctx: egui::Context) -> Self {
        let (tx, rx) = mpsc::channel();
        MidirIn { ctx, tx, rx, open: Vec::new() }
    }
}

impl MidiInputHost for MidirIn {
    fn ports(&self) -> Vec<String> {
        client().map(|c| c.ports().iter().filter_map(|port| c.port_name(port).ok()).collect()).unwrap_or_default()
    }

    fn open(&mut self, ports: &BTreeSet<String>) -> Result<(), String> {
        self.open.clear();
        let mut failed = Vec::new();
        for name in ports {
            let client = client()?;
            let Some(port) = client.ports().into_iter().find(|port| client.port_name(port).is_ok_and(|n| n == *name)) else { continue };
            let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
            let heard = move |_micros: u64, message: &[u8], (): &mut ()| {
                // The receiver is gone once the app is closing: nothing left to do with it.
                if let Some(event) = MidiEvent::parse(message)
                    && tx.send(event).is_ok()
                {
                    ctx.request_repaint();
                }
            };
            match client.connect(&port, "loopcraft-in", heard, ()) {
                Ok(connection) => self.open.push(connection),
                Err(e) => failed.push(format!("{name}: {e}")),
            }
        }
        if failed.is_empty() { Ok(()) } else { Err(failed.join("; ")) }
    }

    fn poll(&mut self) -> Vec<MidiEvent> {
        self.rx.try_iter().collect()
    }
}
