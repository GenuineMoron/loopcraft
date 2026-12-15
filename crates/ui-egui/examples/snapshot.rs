//! Headless UI snapshot: runs the real [`LoopcraftApp`] without a window (egui_kittest + wgpu) and
//! writes PNGs, so agents can look at the UI at any time without stealing focus.
//!
//! ```text
//! cargo run -p loopcraft-ui-egui --example snapshot -- [--out ui.png] [--size 1600x900] [--scale 1]
//!     [--empty] [--script steps.jsonl | --step '<json>']... [--stdin]
//!     [--recover-fixture] [--plugin-fixture '<json>'] [--audio-fixture '<json>'] [--midi-fixture '<json>']
//! ```
//!
//! With `--stdin` it then keeps reading steps from stdin, one JSON line at a time, answering each on
//! stdout before reading the next, so a driver script can react to replies (rects from `ui.widgets`).
//!
//! Each step is a control-channel request (`{"method":"ui.click","params":{"id":"rack.0.step4"}}`,
//! see `crates/ui-egui/src/control.rs`), run in order. The extra method
//! `{"method":"snap","params":{"path":"x.png"}}` writes an intermediate snapshot, and beside it
//! `x.png.access.json`, the access tree as `ui.inspect` reports it. Replies are printed to stdout
//! as JSON lines. File dialogs are answered by a scripted file service: `ui.pick` queues the
//! answer of the next one and `ui.drop` drops files on the window; a pick nothing answered is
//! cancelled.
//!
//! The fixtures stand in for what a desktop has:
//! - `--recover-fixture` leaves a recovery copy of unsaved work behind before the app starts, so it
//!   opens with the offer to recover it;
//! - `--plugin-fixture <json>` gives the app a plugin host of the scanner state, entries and
//!   editor answers the spec describes;
//! - the audio and MIDI fixtures keep capture devices the steps attach (`harness.attachAudioOutput`
//!   and the like), as production attaches them once the Settings window is open; a step such a
//!   fixture answers is not sent to the control channel. `--audio-fixture <json>` and
//!   `--midi-fixture <json>` give their specs (`{"input": {"missing": true}}`), `null` none.
//!
//! The look driver's other harness steps are answered here too: `harness.installInstrument`,
//! `harness.attachScanner` and `harness.finishScan` set up the plugin catalogue,
//! `harness.updateOutcome` leaves what the last update came to; `harness.dropFile`,
//! `harness.focus` and the file chooser answers (`harness.sampleReply`, `harness.exportWavReply`
//! and the like, `path` or `null`) are the control channel's `ui.drop`, `ui.focus` and `ui.pick`.
//!
//! Nothing plays the song here: `{"method":"harness.advance","params":{"seconds":0.5}}` is the
//! clock, and moves the playhead of a song that plays by that much. It is the clock of exports and
//! bounces started from the UI too: they render a slice a frame, and that much more per advance.

#[path = "fixtures/audio.rs"]
mod audio_fixture;
#[path = "fixtures/midi.rs"]
mod midi_fixture;
#[path = "fixtures/plugins.rs"]
mod plugin_fixture;

use std::io::Write;
use std::sync::{Arc, mpsc};

use craft::automation::access;
use craft::automation::control::{ControlChannel, ControlRequest, result_reply};
use craft::host::ScriptedFiles;
use craft::ui::runtime::windows::WindowHost;
use egui_kittest::Harness;
use loopcraft_engine::Session;
use loopcraft_ui_egui::LoopcraftApp;
use serde_json::{Value, json};

/// Frames run after each step: enough for queued pointer events (one per frame) to play back.
const SETTLE_FRAMES: usize = 24;

/// Where a run keeps its preferences and recovery copy: its own, never the user's or another run's.
fn data_root() -> std::path::PathBuf {
    std::env::temp_dir().join(format!("loopcraft-snapshot-{}", std::process::id()))
}

/// Ends a run that cannot go on, leaving no data behind.
fn fail(message: &str) -> ! {
    let _ = std::fs::remove_dir_all(data_root());
    eprintln!("{message}");
    std::process::exit(1);
}

fn settle(h: &mut Harness<'_, LoopcraftApp>) {
    for _ in 0..SETTLE_FRAMES {
        // kittest doesn't call `raw_input_hook`; the app's pre-input step runs here, once a frame
        // before its passes. A frame's events go in together: queued one by one, the harness gives
        // each a frame of its own, which pulls the two clicks of a double-click too far apart.
        let ctx = h.ctx.clone();
        let mut raw = std::mem::take(h.input_mut());
        h.state_mut().before_input(&ctx, &mut raw);
        *h.input_mut() = raw;
        h.step();
    }
}

fn snap(h: &mut Harness<'_, LoopcraftApp>, path: &str) -> Result<(), String> {
    let img = h.render()?;
    img.save(path).map_err(|e| format!("{path}: {e}"))?;
    // Every node, not the first page `ui.inspect` gives by default.
    let tree = access::inspect(&WindowHost::of(&h.ctx), egui::ViewportId::ROOT, &json!({"limit": u64::MAX}))?;
    let beside = format!("{path}.access.json");
    let text = serde_json::to_string_pretty(&tree).map_err(|e| e.to_string())?;
    std::fs::write(&beside, text).map_err(|e| format!("{beside}: {e}"))?;
    println!("{}", json!({"snapshot": path, "width": img.width(), "height": img.height()}));
    Ok(())
}

/// The harness of a run: a window of `size` points at `scale` pixels a point. A character no face
/// has draws as a box, as in the app's window, so a capture shows what a person sees instead of
/// ending the run (egui_kittest panics on one by default).
fn harness_builder<State>(size: (f32, f32), scale: f32) -> egui_kittest::HarnessBuilder<State> {
    Harness::builder().with_size(egui::vec2(size.0, size.1)).with_pixels_per_point(scale).allow_missing_glyphs()
}

/// A fixture's JSON spec from the command line.
fn spec(arg: &str, text: &str) -> Result<Value, String> {
    serde_json::from_str(text).map_err(|e| format!("{arg}: {e}"))
}

/// The control request a step of the look driver's harness vocabulary is, where the control
/// channel already does what it asks: a file dropped on the window, a control given the keyboard,
/// the answer of the next file chooser (`null` cancels it). `None` for any other method.
fn as_control_request(method: &str, params: &Value) -> Option<Result<(&'static str, Value), String>> {
    let path = || params.get("path").and_then(Value::as_str).map(str::to_owned);
    let answer = |field: &str| match params.get("path") {
        Some(Value::Null) => Ok(json!({"cancel": true})),
        Some(Value::String(path)) if field == "files" => Ok(json!({"files": [path]})),
        Some(Value::String(path)) => Ok(Value::Object(std::iter::once((field.to_owned(), json!(path))).collect())),
        _ => Err(format!("{method} needs a path or null")),
    };
    Some(match method {
        "harness.dropFile" => match path().and_then(|path| std::fs::canonicalize(path).ok()).filter(|path| path.is_file()) {
            Some(path) => Ok(("ui.drop", json!({"paths": [path]}))),
            None => Err("drop requires an existing file".into()),
        },
        "harness.focus" => Ok(("ui.focus", json!({"id": params.get("id").cloned().unwrap_or(Value::Null)}))),
        "harness.sampleReply" | "harness.openProjectReply" => answer("files").map(|p| ("ui.pick", p)),
        "harness.pluginFolderReply" | "harness.exportFolderReply" => answer("folder").map(|p| ("ui.pick", p)),
        "harness.exportWavReply" => answer("save").map(|p| ("ui.pick", p)),
        _ => return None,
    })
}

/// Answers the look driver's harness steps that set up the engine's plugin catalogue: an installed
/// instrument, a scanner that waits, the scan's answer. `None` for any other method.
fn catalogue_fixture(method: &str, params: &Value) -> Option<Result<Value, String>> {
    use loopcraft_engine::hosting;
    Some(match method {
        "harness.installInstrument" => {
            hosting::set_installed(vec![hosting::Found {
                format: loopcraft_project::Format::Clap,
                path: "fixture.clap".into(),
                id: "fixture.keys".into(),
                name: "Fixture Keys".into(),
                vendor: "Fixture Vendor".into(),
                instrument: true,
            }]);
            Ok(json!(true))
        }
        // The real scan stays pending until `harness.finishScan` gives the host's answer.
        "harness.attachScanner" => {
            hosting::set_scanner(Box::new(|_| {}));
            Ok(json!(true))
        }
        "harness.finishScan" => {
            let found = serde_json::from_value(params["found"].clone());
            let skipped = serde_json::from_value(params["skipped"].clone());
            match (found, skipped) {
                (Ok(found), Ok(skipped)) if hosting::scan_status().busy => {
                    hosting::finish_scan(found, skipped);
                    Ok(json!(true))
                }
                (Ok(_), Ok(_)) => Err("no pending scan".into()),
                _ => Err("expected found plugin records and skipped reasons".into()),
            }
        }
        _ => return None,
    })
}

/// Leaves the record the update helper writes (`installed` or `failed`) in this run's own data
/// folder, then lets the app read it as it does on a start.
fn update_outcome(app: &mut LoopcraftApp, params: &Value) -> Result<Value, String> {
    let paths = craft::update::Paths::for_app(&loopcraft_ui_egui::updates::APP)?;
    // Never a user's records: the driver gives the run a data folder of its own.
    let own = std::env::current_dir().map_err(|e| e.to_string())?.join("update-fixture/loopcraft");
    if paths.data != own {
        return Err("update outcome requires isolated snapshot data".into());
    }
    let (record, content) = match params["outcome"].as_str() {
        Some("installed") => (paths.data.join("self-update-done.txt"), env!("CARGO_PKG_VERSION")),
        Some("failed") => (paths.logs().join("self-update-error.txt"), "fixture installer failure"),
        _ => return Err("expected installed or failed update outcome".into()),
    };
    if let Some(folder) = record.parent() {
        std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    }
    std::fs::write(&record, content).map_err(|e| e.to_string())?;
    app.show_update_outcome_on_start();
    if record.exists() {
        return Err("update result was not consumed".into());
    }
    Ok(json!(true))
}

fn run() -> Result<(), String> {
    let (mut out, mut size, mut scale, mut demo, mut steps) = ("ui.png".to_string(), (1600.0, 900.0), 1.0, true, Vec::<Value>::new());
    let mut interactive = false;
    let mut recover = false;
    let (mut plugins, mut audio, mut midi) = (None, None, None);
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
            "--stdin" => interactive = true,
            "--step" => steps.push(serde_json::from_str(&value()?).map_err(|e| format!("--step: {e}"))?),
            "--script" => {
                let path = value()?;
                let text = std::fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))?;
                for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with("//")) {
                    steps.push(serde_json::from_str(line).map_err(|e| format!("{path}: {e}: {line}"))?);
                }
            }
            "--recover-fixture" => recover = true,
            "--plugin-fixture" => plugins = plugin_fixture::install(&spec(&arg, &value()?)?),
            "--audio-fixture" => audio = Some(audio_fixture::AudioFixture::install(&spec(&arg, &value()?)?)),
            "--midi-fixture" => midi = Some(midi_fixture::MidiFixture::install(&spec(&arg, &value()?)?)),
            _ => {
                return Err("usage: snapshot [--out ui.png] [--size WxH] [--scale 1] [--empty] [--script f.jsonl | --step json]... [--stdin] \
                            [--recover-fixture] [--plugin-fixture json] [--audio-fixture json] [--midi-fixture json]"
                    .into());
            }
        }
    }
    // The capture devices are there unless a spec says `null`: a step attaches them, as production attaches
    // its hosts on the step, and a state that attaches none never sees them.
    let mut audio = audio.unwrap_or_else(|| audio_fixture::AudioFixture::install(&json!({})));
    let mut midi = midi.unwrap_or_else(|| midi_fixture::MidiFixture::install(&json!({})));
    if recover {
        // Unsaved work of a session that did not end cleanly: its recovery copy is in this run's data root.
        let mut left = Session::default();
        left.execute("transport.tempo", &json!({"bpm": 140})).map_err(|e| e.to_string())?;
        left.autosave().map_err(|e| e.to_string())?;
    }
    let mut session = Session::default();
    // An export or a bounce moves with the frames and `harness.advance`, so a script sees the same every run.
    session.jobs.sliced = true;
    if demo {
        session.execute("file.openDemo", &json!({})).map_err(|e| e.to_string())?;
    }
    let (tx, rx) = mpsc::channel::<ControlRequest>();
    let files: Arc<dyn craft::host::Files> = Arc::new(ScriptedFiles::new());
    let mut harness = harness_builder(size, scale).wgpu().build_eframe(move |cc| {
        WindowHost::of(&cc.egui_ctx).keep_access_tree();
        // No system to follow: a snapshot looks the same on every machine.
        let app = match LoopcraftApp::new(session).install(cc, loopcraft_ui_egui::SystemReader::unwatched()) {
            Ok(app) => app.with_custom_chrome(),
            Err(e) => fail(&format!("the framework does not install: {e}")),
        };
        let mut app = if recover { app.with_recovery() } else { app };
        app.attach_control(ControlChannel::new(rx), None);
        app.attach_files(files);
        if let Some(host) = plugins {
            app.attach_plugin_host(host);
        }
        app
    });
    settle(&mut harness);
    let mut run_step = |step: Value| -> Result<(), String> {
        let method = step["method"].as_str().unwrap_or_default().to_string();
        let params = step.get("params").cloned().unwrap_or(json!({}));
        if method == "snap" {
            return snap(&mut harness, params["path"].as_str().unwrap_or("snap.png"));
        }
        // A step a fixture answers is the fixture's; the rest go to the app's control channel.
        let mut handled = audio.as_mut().and_then(|fixture| fixture.handle(harness.state_mut(), &method, &params));
        if handled.is_none() {
            handled = midi.as_mut().and_then(|fixture| fixture.handle(harness.state_mut(), &method, &params));
        }
        if handled.is_none() {
            handled = catalogue_fixture(&method, &params);
        }
        if handled.is_none() && method == "harness.updateOutcome" {
            handled = Some(update_outcome(harness.state_mut(), &params));
        }
        if let Some(result) = handled {
            settle(&mut harness);
            println!("{}", json!({"method": method, "reply": result_reply(result)}));
            return Ok(());
        }
        let (control, params) = match as_control_request(&method, &params) {
            Some(Ok((control, params))) => (control.to_string(), params),
            Some(Err(error)) => {
                println!("{}", json!({"method": method, "reply": result_reply(Err(error))}));
                return Ok(());
            }
            None => (method.clone(), params),
        };
        let (request, replies) = ControlRequest::new(control, params);
        tx.send(request).map_err(|e| e.to_string())?;
        settle(&mut harness);
        println!("{}", json!({"method": method, "reply": replies.try_recv().unwrap_or(json!({"ok": false, "error": "no reply"}))}));
        Ok(())
    };
    for step in steps {
        run_step(step)?;
    }
    if interactive {
        // A driver on the other end of a pipe: one step a line, each answered on stdout before the next is read.
        for line in std::io::stdin().lines() {
            let line = line.map_err(|e| e.to_string())?;
            if line.trim().is_empty() {
                continue;
            }
            match serde_json::from_str(&line) {
                Ok(step) => run_step(step)?,
                Err(e) => println!("{}", json!({"reply": {"ok": false, "error": format!("not JSON: {e}")}})),
            }
            std::io::stdout().flush().map_err(|e| e.to_string())?;
        }
        return Ok(());
    }
    snap(&mut harness, &out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A capture of a character no face has goes on with a box in its place: the look captures
    /// ended at a channel named in a script the build had no face for.
    #[test]
    fn a_glyph_no_face_has_draws_as_a_box_and_the_run_goes_on() {
        let mut harness = harness_builder::<()>((200.0, 80.0), 1.0).build_ui(|ui| {
            ui.label("\u{10fffd} Kick");
        });
        harness.run();
    }

    /// The driver's file steps reach the control channel's own methods: a drop needs a file that is
    /// there, and a chooser's answer is a path or a cancel.
    #[test]
    fn the_drivers_file_steps_are_the_control_channels_drop_and_pick() {
        let missing = as_control_request("harness.dropFile", &json!({"path": "no such file.wav"}));
        assert!(matches!(missing, Some(Err(_))), "a drop of nothing is refused: {missing:?}");
        let here = std::env::current_exe().map_err(|e| e.to_string());
        let here = here.as_ref().map(|path| path.to_string_lossy().into_owned()).unwrap_or_default();
        let dropped = as_control_request("harness.dropFile", &json!({"path": here}));
        assert!(matches!(&dropped, Some(Ok(("ui.drop", p))) if p["paths"].as_array().is_some_and(|paths| paths.len() == 1)), "{dropped:?}");
        let save = as_control_request("harness.exportWavReply", &json!({"path": "out/render.wav"}));
        assert!(matches!(&save, Some(Ok(("ui.pick", p))) if p["save"] == "out/render.wav"), "{save:?}");
        let folder = as_control_request("harness.exportFolderReply", &json!({"path": "out"}));
        assert!(matches!(&folder, Some(Ok(("ui.pick", p))) if p["folder"] == "out"), "{folder:?}");
        let cancel = as_control_request("harness.sampleReply", &json!({"path": null}));
        assert!(matches!(&cancel, Some(Ok(("ui.pick", p))) if p["cancel"] == true), "{cancel:?}");
        let focus = as_control_request("harness.focus", &json!({"id": "rack.0.name"}));
        assert!(matches!(&focus, Some(Ok(("ui.focus", p))) if p["id"] == "rack.0.name"), "{focus:?}");
        assert!(as_control_request("ui.click", &json!({"id": "rack.0.step4"})).is_none(), "the control channel's own methods pass through");
    }

    /// The scanner the driver attaches keeps a scan open until the driver gives its answer, which
    /// the plugin catalogue then lists.
    #[test]
    fn an_attached_scanner_waits_for_the_drivers_answer() {
        assert!(matches!(catalogue_fixture("harness.attachScanner", &json!({})), Some(Ok(_))));
        let early = catalogue_fixture("harness.finishScan", &json!({"found": [], "skipped": []}));
        assert!(matches!(early, Some(Err(_))), "no scan has started: {early:?}");
        assert!(loopcraft_engine::hosting::start_scan(Vec::new()), "the scan starts");
        let found = json!([{"format": "clap", "path": "a.clap", "id": "a", "name": "Fixture Pad", "instrument": true}]);
        let done = catalogue_fixture("harness.finishScan", &json!({"found": found, "skipped": []}));
        assert!(matches!(done, Some(Ok(_))), "{done:?}");
        assert!(loopcraft_engine::hosting::installed_plugins().iter().any(|f| f.name == "Fixture Pad"), "the catalogue lists what the scan found");
        assert!(catalogue_fixture("harness.advance", &json!({})).is_none(), "other methods are not the fixture's");
    }
}

fn main() {
    // Scripted runs never touch the user's preferences or recovery copy, nor each other's.
    let data = data_root();
    loopcraft_engine::autosave::set_data_dir(data.clone());
    let result = run();
    let _ = std::fs::remove_dir_all(data);
    if let Err(e) = result {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
