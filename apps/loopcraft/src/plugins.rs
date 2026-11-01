//! Installed plugins in the desktop app: the host crate loads them for the render, the interface's
//! thread makes and shows them, and the computer is looked through for them as the app starts.

use loopcraft_ui_egui::PluginHost;

/// Makes the host what loads installed plugins, and the calling thread (the one eframe runs the
/// interface on) the one they are made on. Before the session is made: a project opened at the
/// start loads its plugins with it.
pub fn install() {
    loopcraft_plugins::claim_main_thread();
    loopcraft_plugins::install();
}

/// Wakes the interface when a plugin leaves it work, and looks for the installed plugins on a
/// thread of its own: the picker lists them once they are found.
pub fn start(ctx: &egui::Context) {
    let waker = ctx.clone();
    loopcraft_plugins::set_waker(move || waker.request_repaint());
    let ctx = ctx.clone();
    let looked = std::thread::Builder::new().name("plugin scan".into()).spawn(move || {
        let (found, skipped) = loopcraft_plugins::scan(&[]);
        for why in skipped {
            log::warn!("plugin left out: {why}");
        }
        loopcraft_engine::hosting::set_installed(found);
        ctx.request_repaint();
    });
    if let Err(e) = looked {
        log::warn!("installed plugins were not looked for: {e}");
    }
}

pub struct Plugins;

impl PluginHost for Plugins {
    fn idle(&mut self) {
        loopcraft_plugins::idle();
    }

    fn open_editor(&mut self, handle: u64, title: &str) -> Result<(), String> {
        loopcraft_plugins::open_editor(handle, title)
    }

    fn editor_open(&self, handle: u64) -> bool {
        loopcraft_plugins::editor_open(handle)
    }

    fn stopped(&self, handle: u64) -> Option<String> {
        loopcraft_plugins::stopped(handle)
    }
}
