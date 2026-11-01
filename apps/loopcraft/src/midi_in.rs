//! MIDI input through midir: the ports switched on in the settings window.
//!
//! midir calls back on a thread of its own for every message a port delivers. The callback keeps
//! only what LoopCraft takes (notes, controllers, pressure and sync, with when it arrived), hands
//! it over a channel with the port's name and wakes the window; the app takes them from there on its next frame, so nothing here
//! touches the project or the renderer.

use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};

use loopcraft_midi::sync::{CLOCKS_PER_QUARTER, SyncMessage};
use loopcraft_ui_egui::midi::{MidiEvent, MidiInputHost};
use midir::{Ignore, MidiInput, MidiInputConnection};

pub struct MidirIn {
    /// Woken when something arrives: the window may be idle.
    ctx: egui::Context,
    tx: Sender<(Arc<str>, MidiEvent)>,
    rx: Receiver<(Arc<str>, MidiEvent)>,
    /// The open ports; dropping a connection closes it.
    open: Vec<MidiInputConnection<()>>,
}

/// A fresh client: midir gives one away with every connection it makes.
fn client() -> Result<MidiInput, String> {
    let mut client = MidiInput::new("LoopCraft").map_err(|e| e.to_string())?;
    // System exclusive and active sensing would only be thrown away again; the clock is followed.
    client.ignore(Ignore::SysexAndActiveSense);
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
            let (tx, ctx, port_name) = (self.tx.clone(), self.ctx.clone(), Arc::<str>::from(name.as_str()));
            let mut clocks = 0;
            let heard = move |micros: u64, message: &[u8], (): &mut ()| {
                let Some(event) = MidiEvent::parse_at(message, micros) else { return };
                // The clock comes 24 times a beat, and from some devices all the time: it wakes
                // the window once a beat, everything else at once.
                let wake = match event {
                    MidiEvent::Sync { message: SyncMessage::Clock, .. } => {
                        clocks = (clocks + 1) % CLOCKS_PER_QUARTER;
                        clocks == 0
                    }
                    _ => true,
                };
                // The receiver is gone once the app is closing: nothing left to do with it.
                if tx.send((port_name.clone(), event)).is_ok() && wake {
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

    fn poll(&mut self) -> Vec<(Arc<str>, MidiEvent)> {
        self.rx.try_iter().collect()
    }
}
