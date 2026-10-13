//! Headless UI snapshot: runs the real [`LoopcraftApp`] without a window (egui_kittest + wgpu) and
//! writes PNGs, so agents can look at the UI at any time without stealing focus.
//!
//! ```text
//! cargo run -p loopcraft-ui-egui --example snapshot -- [--out ui.png] [--size 1600x900] [--scale 1]
//!     [--empty] [--script steps.jsonl | --step '<json>']...
//! ```
//!
//! Each step is a control-channel request (`{"method":"ui.click","params":{"id":"rack.0.step4"}}`,
//! see `crates/ui-egui/src/control.rs`), run in order. The extra method
//! `{"method":"snap","params":{"path":"x.png"}}` writes an intermediate snapshot. Replies are
//! printed to stdout as JSON lines.
//!
//! Nothing plays the song here: `{"method":"harness.advance","params":{"seconds":0.5}}` is the
//! clock, and moves the playhead of a song that plays by that much. It is the clock of exports and
//! bounces started from the UI too: they render a slice a frame, and that much more per advance.

use std::sync::mpsc;

use egui_kittest::Harness;
use loopcraft_engine::Session;
use loopcraft_ui_egui::{ControlRequest, LoopcraftApp};
use serde_json::{Value, json};

/// Frames run after each step: enough for queued pointer events (one per frame) to play back.
const SETTLE_FRAMES: usize = 24;

fn settle(h: &mut Harness<'_, LoopcraftApp>) {
    for _ in 0..SETTLE_FRAMES {
        // kittest doesn't call `raw_input_hook`; feed the app's synthetic input ourselves. A frame's
        // events go in together: queued one by one, the harness gives each a frame of its own,
        // which pulls the two clicks of a double-click too far apart.
        let events = h.state_mut().take_synthetic_input();
        h.input_mut().events.extend(events);
        h.step();
    }
}

fn snap(h: &mut Harness<'_, LoopcraftApp>, path: &str) -> Result<(), String> {
    let img = h.render()?;
    img.save(path).map_err(|e| format!("{path}: {e}"))?;
    println!("{}", json!({"snapshot": path, "width": img.width(), "height": img.height()}));
    Ok(())
}

fn run() -> Result<(), String> {
    let (mut out, mut size, mut scale, mut demo, mut steps) = ("ui.png".to_string(), (1600.0, 900.0), 1.0, true, Vec::<Value>::new());
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or_else(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--out" => out = value()?,
            "--size" => {
                let v = value()?;
                let (w, h) = v.split_once('x').ok_or("--size WxH")?;
                size = (w.parse().map_err(|_| "bad width")?, h.parse().map_err(|_| "bad height")?);
            }
            "--scale" => scale = value()?.parse().map_err(|_| "bad --scale")?,
            "--empty" => demo = false,
            "--step" => steps.push(serde_json::from_str(&value()?).map_err(|e| format!("--step: {e}"))?),
            "--script" => {
                let path = value()?;
                let text = std::fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))?;
                for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with("//")) {
                    steps.push(serde_json::from_str(line).map_err(|e| format!("{path}: {e}: {line}"))?);
                }
            }
            _ => return Err("usage: snapshot [--out ui.png] [--size WxH] [--scale 1] [--empty] [--script f.jsonl | --step json]...".into()),
        }
    }
    let mut session = Session::default();
    // An export or a bounce moves with the frames and `harness.advance`, so a script sees the same every run.
    session.jobs.sliced = true;
    if demo {
        session.execute("file.openDemo", &json!({})).map_err(|e| e.to_string())?;
    }
    let (tx, rx) = mpsc::channel::<ControlRequest>();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(size.0, size.1))
        .with_pixels_per_point(scale)
        .wgpu()
        .build_eframe(move |_cc| LoopcraftApp::new(session).with_control(rx).with_custom_chrome());
    settle(&mut harness);
    for step in steps {
        let method = step["method"].as_str().unwrap_or_default().to_string();
        let params = step.get("params").cloned().unwrap_or(json!({}));
        if method == "snap" {
            snap(&mut harness, params["path"].as_str().unwrap_or("snap.png"))?;
            continue;
        }
        let (reply, replies) = mpsc::channel();
        tx.send(ControlRequest { method: method.clone(), params, reply }).map_err(|e| e.to_string())?;
        settle(&mut harness);
        println!("{}", json!({"method": method, "reply": replies.try_recv().unwrap_or(json!({"ok": false, "error": "no reply"}))}));
    }
    snap(&mut harness, &out)
}

fn main() {
    // Scripted runs never touch the user's preferences or recovery copy, nor each other's.
    let data = std::env::temp_dir().join(format!("loopcraft-snapshot-{}", std::process::id()));
    loopcraft_engine::autosave::set_data_dir(data.clone());
    let result = run();
    let _ = std::fs::remove_dir_all(data);
    if let Err(e) = result {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
