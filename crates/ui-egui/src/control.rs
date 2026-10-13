//! The control channel: how agents (the MCP server, the CLI bridge, the snapshot harness) drive
//! the running UI. Methods:
//!
//! | Method | Params | Result |
//! |---|---|---|
//! | `engine.execute` | `command`, `params?` | the command's result |
//! | `engine.commands` | | every command: id, label, menu, shortcut, params |
//! | `engine.inspect` | | project, selection, transport, view, file state, meters |
//! | `ui.widgets` | `prefix?` | automation id and rect of every control on screen |
//! | `ui.click` | `id` or `x`,`y`; `button?` (primary, secondary, middle), `double?`, modifiers | |
//! | `ui.drag` | `from`, `to` (each an id or `[x, y]`), `steps?`, `button?`, modifiers | |
//! | `ui.scroll` | `id` or `x`,`y`; `dx?`, `dy?`, modifiers | |
//! | `ui.key` | `key` (egui key name), modifiers | |
//! | `ui.text` | `text` | |
//!
//! Modifiers are the booleans `ctrl`, `shift`, `alt`. Input is queued and plays back over the
//! following frames, one pointer event per frame, exactly as a person's input would arrive.

use egui::{Event, Modifiers, PointerButton, Pos2, pos2};
use loopcraft_engine::COMMANDS;
use serde_json::{Value, json};

use crate::LoopcraftApp;

pub(crate) fn is_pointer(e: &Event) -> bool {
    matches!(e, Event::PointerMoved(_) | Event::PointerButton { .. } | Event::MouseWheel { .. })
}

/// `Ctrl+Shift+S` → an egui shortcut (Ctrl is Cmd on macOS).
pub(crate) fn parse_shortcut(text: &str) -> Option<egui::KeyboardShortcut> {
    let mut modifiers = Modifiers::NONE;
    let mut key = None;
    for part in text.split('+') {
        match part {
            "Ctrl" => modifiers = modifiers | Modifiers::COMMAND,
            "Shift" => modifiers = modifiers | Modifiers::SHIFT,
            "Alt" => modifiers = modifiers | Modifiers::ALT,
            name => key = egui::Key::from_name(name),
        }
    }
    Some(egui::KeyboardShortcut::new(modifiers, key?))
}

fn modifiers(p: &Value) -> Modifiers {
    let on = |k: &str| p.get(k).and_then(Value::as_bool).unwrap_or(false);
    Modifiers { alt: on("alt"), ctrl: on("ctrl"), shift: on("shift"), mac_cmd: false, command: on("ctrl") }
}

fn button(p: &Value) -> Result<PointerButton, String> {
    match p.get("button").and_then(Value::as_str).unwrap_or("primary") {
        "primary" | "left" => Ok(PointerButton::Primary),
        "secondary" | "right" => Ok(PointerButton::Secondary),
        "middle" => Ok(PointerButton::Middle),
        other => Err(format!("button '{other}' is not primary, secondary or middle")),
    }
}

impl LoopcraftApp {
    /// A point given as a widget id or `[x, y]`.
    fn point(&self, v: &Value) -> Result<Pos2, String> {
        match v {
            Value::String(id) => self.last_widgets.iter().rev().find(|(w, _)| w == id).map(|(_, r)| r.center()).ok_or_else(|| format!("no control '{id}' on screen (see ui.widgets)")),
            Value::Array(a) => match (a.first().and_then(Value::as_f64), a.get(1).and_then(Value::as_f64)) {
                (Some(x), Some(y)) => Ok(pos2(x as f32, y as f32)),
                _ => Err("a point is [x, y]".into()),
            },
            _ => Err("a point is a control id or [x, y]".into()),
        }
    }

    /// The target of click and scroll: `id`, or `x` and `y`.
    fn target(&self, p: &Value) -> Result<Pos2, String> {
        match p.get("id") {
            Some(id) => self.point(id),
            None => self.point(&json!([p.get("x"), p.get("y")])).map_err(|_| "give 'id' or 'x' and 'y'".to_string()),
        }
    }

    fn handle(&mut self, method: &str, p: &Value) -> Result<Value, String> {
        match method {
            "engine.execute" => {
                let command = p.get("command").and_then(Value::as_str).ok_or("'command' is required")?;
                self.session.execute(command, p.get("params").unwrap_or(&json!({}))).map_err(|e| e.to_string())
            }
            "engine.commands" => Ok(COMMANDS.iter().map(|c| json!({"id": c.id, "label": c.label, "menu": c.menu, "shortcut": c.shortcut, "params": c.params})).collect()),
            "engine.inspect" => Ok(self.session.inspect()),
            "ui.widgets" => {
                let prefix = p.get("prefix").and_then(Value::as_str).unwrap_or("");
                Ok(self.last_widgets.iter().filter(|(id, _)| id.starts_with(prefix)).map(|(id, r)| json!({"id": id, "x": r.left(), "y": r.top(), "w": r.width(), "h": r.height()})).collect())
            }
            "ui.click" => {
                let (pos, button, modifiers) = (self.target(p)?, button(p)?, modifiers(p));
                self.synthetic.push(Event::PointerMoved(pos));
                for _ in 0..if p.get("double").and_then(Value::as_bool) == Some(true) { 2 } else { 1 } {
                    for pressed in [true, false] {
                        self.synthetic.push(Event::PointerButton { pos, button, pressed, modifiers });
                    }
                }
                Ok(json!({"x": pos.x, "y": pos.y}))
            }
            "ui.drag" => {
                let from = self.point(p.get("from").ok_or("'from' is required")?)?;
                let to = self.point(p.get("to").ok_or("'to' is required")?)?;
                let (button, modifiers) = (button(p)?, modifiers(p));
                let steps = p.get("steps").and_then(Value::as_u64).unwrap_or(8).clamp(1, 200);
                self.synthetic.push(Event::PointerMoved(from));
                self.synthetic.push(Event::PointerButton { pos: from, button, pressed: true, modifiers });
                self.synthetic.extend((1..=steps).map(|i| Event::PointerMoved(from + (to - from) * (i as f32 / steps as f32))));
                self.synthetic.push(Event::PointerButton { pos: to, button, pressed: false, modifiers });
                Ok(Value::Null)
            }
            "ui.scroll" => {
                let pos = self.target(p)?;
                let d = |k: &str| p.get(k).and_then(Value::as_f64).unwrap_or(0.0) as f32;
                self.synthetic.push(Event::PointerMoved(pos));
                self.synthetic.push(Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: egui::vec2(d("dx"), d("dy")), phase: egui::TouchPhase::Move, modifiers: modifiers(p) });
                Ok(Value::Null)
            }
            "ui.key" => {
                let name = p.get("key").and_then(Value::as_str).ok_or("'key' is required")?;
                let key = egui::Key::from_name(name).ok_or_else(|| format!("unknown key '{name}'"))?;
                let modifiers = modifiers(p);
                self.synthetic.extend([true, false].map(|pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers }));
                Ok(Value::Null)
            }
            "ui.text" => {
                self.synthetic.push(Event::Text(p.get("text").and_then(Value::as_str).ok_or("'text' is required")?.to_string()));
                Ok(Value::Null)
            }
            other => Err(format!("unknown method '{other}'")),
        }
    }

    pub(crate) fn drain_control(&mut self, ctx: &egui::Context) {
        let requests: Vec<_> = self.control.as_ref().map(|rx| rx.try_iter().collect()).unwrap_or_default();
        for req in requests {
            let reply = match self.handle(&req.method, &req.params) {
                Ok(result) => json!({"ok": true, "result": result}),
                Err(error) => json!({"ok": false, "error": error}),
            };
            // The requester may have gone away; nothing to do about it.
            let _ = req.reply.send(reply);
            ctx.request_repaint();
        }
    }
}
