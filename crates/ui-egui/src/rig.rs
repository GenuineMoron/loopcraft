//! The app in the headless harness, driven as an agent drives it: every step is a request on the
//! control channel, and the frames its input takes to play back.

use std::sync::mpsc::{Sender, channel};
use std::sync::{Mutex, MutexGuard, PoisonError};

use egui::{Pos2, Rect, vec2};
use egui_kittest::Harness;
use loopcraft_engine::Session;
use serde_json::{Value, json};

use crate::{ControlRequest, LoopcraftApp};

/// Whose turn it is with the user data folder.
static TURN: Mutex<()> = Mutex::new(());

/// The preferences and the user's presets are one per process: the tests that change them take
/// turns, each in a folder of its own (never the real user folder), starting from the defaults.
pub(crate) fn sandbox(name: &str) -> (MutexGuard<'static, ()>, std::path::PathBuf) {
    let turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let dir = std::env::temp_dir().join(format!("loopcraft-ui-{name}-{}", std::process::id()));
    loopcraft_engine::autosave::set_data_dir(dir.clone());
    for (command, params) in [("options.reset", json!({})), ("file.recent", json!({"clear": true}))] {
        Session::default().execute(command, &params).unwrap();
    }
    (turn, dir)
}

/// For a test that only must not touch the real user folder: a folder for the process is set
/// once, between the turns of the tests that have their own, and never under one of them.
pub(crate) fn scratch_data() {
    static SET: std::sync::Once = std::sync::Once::new();
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    SET.call_once(|| loopcraft_engine::autosave::set_data_dir(std::env::temp_dir().join(format!("loopcraft-ui-{}", std::process::id()))));
}

pub(crate) struct Rig {
    pub h: Harness<'static, LoopcraftApp>,
    tx: Sender<ControlRequest>,
}

impl Rig {
    /// The app on `session`, `step` seconds from one frame to the next.
    pub fn with(session: Session, step: f32) -> Rig {
        Rig::hosted(session, step, |app| app)
    }

    /// As [`Rig::with`], the app set up as its host would (`with_custom_chrome` and the like).
    pub fn hosted(session: Session, step: f32, host: impl FnOnce(LoopcraftApp) -> LoopcraftApp + 'static) -> Rig {
        let (tx, rx) = channel();
        let harness = Harness::builder().with_size(vec2(1400.0, 900.0)).with_step_dt(step);
        let mut rig = Rig { h: harness.build_eframe(|_| host(LoopcraftApp::new(session).with_control(rx))), tx };
        rig.frames(3);
        rig
    }

    /// Runs `n` frames, feeding each the synthetic input that is due, as the app's
    /// `raw_input_hook` does in a window (the harness does not call it). The events of a frame go
    /// in together: handed to the harness one by one, each would get a frame of its own.
    pub fn frames(&mut self, n: usize) {
        for _ in 0..n {
            let events = self.h.state_mut().take_synthetic_input();
            self.h.input_mut().events.extend(events);
            self.h.step();
        }
    }

    /// Sends a control request; its reply comes once frames have run.
    pub fn post(&self, method: &str, params: Value) -> std::sync::mpsc::Receiver<Value> {
        let (reply, replies) = channel();
        self.tx.send(ControlRequest { method: method.into(), params, reply }).unwrap();
        replies
    }

    /// A control request, then the frames its pointer events take to play back. The reply, whole.
    pub fn request(&mut self, method: &str, params: Value) -> Value {
        let replies = self.post(method, params);
        self.frames(24);
        replies.try_recv().unwrap()
    }

    /// A control request that must succeed: its result.
    pub fn send(&mut self, method: &str, params: Value) -> Value {
        let reply = self.request(method, params);
        assert_eq!(reply["ok"], true, "{method}: {reply}");
        reply["result"].clone()
    }

    pub fn run(&mut self, command: &str, params: Value) -> Value {
        self.send("engine.execute", json!({"command": command, "params": params}))
    }

    pub fn app(&self) -> &LoopcraftApp {
        self.h.state()
    }

    pub fn has(&self, id: &str) -> bool {
        self.app().last_widgets.iter().any(|(widget, _)| widget == id)
    }

    pub fn rect(&self, id: &str) -> Rect {
        let found = self.app().last_widgets.iter().rev().find(|(widget, _)| widget == id);
        found.unwrap_or_else(|| panic!("no control '{id}' on screen ({})", self.app().status)).1
    }

    pub fn click(&mut self, id: &str) {
        self.send("ui.click", json!({"id": id}));
    }

    pub fn double_click(&mut self, id: &str) {
        self.send("ui.click", json!({"id": id, "double": true}));
    }

    pub fn click_at(&mut self, at: Pos2, extra: Value) {
        let mut params = json!({"x": at.x, "y": at.y});
        for (key, value) in extra.as_object().into_iter().flatten() {
            params[key] = value.clone();
        }
        self.send("ui.click", params);
    }

    pub fn drag(&mut self, from: Pos2, to: Pos2) {
        self.send("ui.drag", json!({"from": [from.x, from.y], "to": [to.x, to.y]}));
    }

    pub fn key(&mut self, key: &str) {
        self.send("ui.key", json!({"key": key}));
    }

    pub fn text(&mut self, text: &str) {
        self.send("ui.text", json!({"text": text}));
    }

    /// Right-clicks `at` and picks `item` of the menu `menu` that opens.
    pub fn pick(&mut self, at: Pos2, menu: &str, item: &str) {
        self.click_at(at, json!({"button": "secondary"}));
        // An entry of a submenu: its parent opens first.
        if let Some((parent, _)) = item.split_once('.') {
            self.click(&format!("{menu}.{parent}"));
        }
        self.click(&format!("{menu}.{item}"));
    }
}
