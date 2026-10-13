//! The piano roll's tool dialog: one small window for whichever note tool takes numbers
//! (quantize, strum, randomize, the LFO, a note's properties…). [`TOOLS`] says what each tool's
//! command takes; the dialog edits those parameters in `Session::view.piano.dialog` (so `inspect`
//! shows them) and Apply runs the command on what the piano roll's tools act on: the selected
//! notes, else the time selection, else every note.

use egui::{Key, Rect, Ui, pos2, vec2};
use loopcraft_engine::pianoroll::{Dialog, SHAPES};
use serde_json::{Map, Value, json};

use crate::theme as t;
use crate::{LoopcraftApp, piano, pickers, widgets};

/// The control a parameter gets.
#[derive(Clone, Copy)]
pub(crate) enum Input {
    /// A number: the least, the most, where it starts and what a press of its keys changes it by.
    Number(f64, f64, f64, f64),
    /// One of these names; it starts on the first.
    Choice(&'static [&'static str]),
    /// On or off.
    Switch,
    /// On, off, or left as each note has it.
    Maybe,
    /// Always on, and not shown: what makes this tool differ from another on the same command.
    Fixed,
}

pub(crate) struct Tool {
    /// The interface's name for the tool: its menu entry is `piano.menu.dialog.<id>`.
    pub id: &'static str,
    pub label: &'static str,
    pub command: &'static str,
    /// Each parameter: its key, its caption and its control.
    pub fields: &'static [(&'static str, &'static str, Input)],
}

/// The properties of one note, and of several at once (as changes to each note's own).
pub(crate) const PROPS: &str = "props";
pub(crate) const PROPS_MANY: &str = "propsMany";

/// More ticks than a pattern is ever long.
const TICKS: f64 = 1e6;
const GRID: (&str, &str, Input) = ("grid", "Grid (ticks)", Input::Number(1.0, 384.0, 24.0, 6.0));
const SEED: (&str, &str, Input) = ("seed", "Seed", Input::Number(0.0, 9999.0, 1.0, 1.0));
const LEVEL: (&str, &str, Input) = ("field", "Level", Input::Choice(&["velocity", "pan", "fine"]));
const TIMING: f64 = 96.0;

pub(crate) const TOOLS: &[Tool] = &[
    Tool {
        id: "quantize",
        label: "Quantize",
        command: "note.quantize",
        fields: &[GRID, ("strength", "Strength", Input::Number(0.0, 1.0, 1.0, 0.05)), ("ends", "Ends too", Input::Switch)],
    },
    Tool { id: "staccato", label: "Staccato", command: "note.staccato", fields: &[("factor", "Length", Input::Number(0.0, 1.0, 0.5, 0.05))] },
    Tool {
        id: "arpeggiate",
        label: "Arpeggiate",
        command: "note.arpeggiate",
        fields: &[GRID, ("direction", "Pattern", Input::Choice(&["up", "down", "updown"])), ("range", "Octaves", Input::Number(1.0, 4.0, 1.0, 1.0))],
    },
    Tool { id: "strum", label: "Strum", command: "note.strum", fields: &[("amount", "Ticks apart", Input::Number(-TIMING, TIMING, 6.0, 1.0))] },
    Tool { id: "chop", label: "Chop", command: "note.chop", fields: &[GRID, ("gate", "Gate", Input::Number(0.0, 1.0, 1.0, 0.05))] },
    Tool {
        id: "thin",
        label: "Thin out",
        command: "note.thin",
        fields: &[("every", "Drop one in", Input::Number(2.0, 64.0, 2.0, 1.0)), ("offset", "Starting at", Input::Number(0.0, 63.0, 0.0, 1.0))],
    },
    Tool {
        id: "randomize",
        label: "Randomize",
        command: "note.randomize",
        fields: &[("velocity", "Velocity", Input::Number(0.0, 1.0, 0.2, 0.05)), ("timing", "Timing (ticks)", Input::Number(0.0, TIMING, 0.0, 1.0)), SEED],
    },
    Tool {
        id: "humanize",
        label: "Humanize",
        command: "note.humanize",
        fields: &[("velocity", "Velocity", Input::Number(0.0, 1.0, 0.08, 0.01)), ("timing", "Timing (ticks)", Input::Number(0.0, TIMING, 4.0, 1.0)), SEED],
    },
    Tool {
        id: "scaleLevels",
        label: "Scale levels",
        command: "note.scaleLevels",
        fields: &[
            LEVEL,
            ("multiply", "Multiply", Input::Number(0.0, 4.0, 1.0, 0.05)),
            ("offset", "Offset", Input::Number(-1.0, 1.0, 0.0, 0.05)),
            ("tension", "Tension", Input::Number(-1.0, 1.0, 0.0, 0.05)),
        ],
    },
    Tool {
        id: "lfo",
        label: "LFO",
        command: "note.lfo",
        fields: &[
            LEVEL,
            ("shape", "Shape", Input::Choice(SHAPES)),
            ("rate", "Beats a cycle", Input::Number(0.0625, 64.0, 1.0, 0.25)),
            ("depth", "Depth", Input::Number(0.0, 1.0, 0.3, 0.05)),
            ("phase", "Phase", Input::Number(0.0, 1.0, 0.0, 0.05)),
            SEED,
        ],
    },
    Tool { id: "transpose", label: "Transpose", command: "note.transpose", fields: &[("semitones", "Semitones", Input::Number(-48.0, 48.0, 0.0, 1.0))] },
    Tool { id: "length", label: "Length", command: "note.setLength", fields: &[("len", "Ticks", Input::Number(1.0, TICKS, 24.0, 6.0))] },
    Tool { id: "fine", label: "Fine pitch", command: "note.fine", fields: &[("cents", "Cents", Input::Number(-100.0, 100.0, 0.0, 5.0))] },
    Tool {
        id: PROPS,
        label: "Note properties",
        command: "note.props",
        fields: &[
            ("velocity", "Velocity", Input::Number(0.0, 1.0, 0.8, 0.05)),
            ("pan", "Pan", Input::Number(-1.0, 1.0, 0.0, 0.05)),
            ("fine", "Fine pitch (cents)", Input::Number(-100.0, 100.0, 0.0, 5.0)),
            ("start", "Start (ticks)", Input::Number(0.0, TICKS, 0.0, 6.0)),
            ("len", "Length (ticks)", Input::Number(1.0, TICKS, 24.0, 6.0)),
            ("muted", "Muted", Input::Maybe),
            ("slide", "Slide", Input::Maybe),
        ],
    },
    Tool {
        id: PROPS_MANY,
        label: "Note properties: change by",
        command: "note.props",
        fields: &[
            ("relative", "", Input::Fixed),
            ("velocity", "Velocity", Input::Number(-1.0, 1.0, 0.0, 0.05)),
            ("pan", "Pan", Input::Number(-2.0, 2.0, 0.0, 0.05)),
            ("fine", "Fine pitch (cents)", Input::Number(-200.0, 200.0, 0.0, 5.0)),
            ("start", "Start (ticks)", Input::Number(-TICKS, TICKS, 0.0, 6.0)),
            ("len", "Length (ticks)", Input::Number(-TICKS, TICKS, 0.0, 6.0)),
            ("muted", "Muted", Input::Maybe),
            ("slide", "Slide", Input::Maybe),
        ],
    },
];

const WIDTH: f32 = 372.0;
const ROW: f32 = 30.0;
const CAPTION: f32 = 124.0;
const FOOT: f32 = 34.0;
const KEY: f32 = 24.0;

pub(crate) fn tool(id: &str) -> Option<&'static Tool> {
    TOOLS.iter().find(|tool| tool.id == id)
}

/// A number as the commands take it: whole where its tool steps by whole numbers (ticks, counts
/// and seeds are integers).
fn stored(value: f64, step: f64) -> Value {
    if step >= 1.0 { json!(value.round() as i64) } else { json!(value) }
}

/// Opens the dialog of the tool `id` on its defaults, with what `given` says of its parameters
/// over them.
pub(crate) fn open(app: &mut LoopcraftApp, id: &str, given: &Value) {
    let Some(tool) = tool(id) else { return };
    let start = |input: &Input| match *input {
        Input::Number(_, _, start, step) => stored(start, step),
        Input::Choice(names) => json!(names.first()),
        Input::Switch => json!(false),
        Input::Maybe => Value::Null,
        Input::Fixed => json!(true),
    };
    let params = tool.fields.iter().map(|(key, _, input)| (key.to_string(), given.get(*key).cloned().unwrap_or_else(|| start(input)))).collect();
    app.session.view.piano.dialog = Some(Dialog { tool: id.to_string(), params });
}

pub fn show(app: &mut LoopcraftApp, ctx: &egui::Context, workspace: Rect, frame: egui::Frame) {
    let Some(shown) = app.session.view.piano.dialog.clone() else { return };
    let Some(tool) = tool(&shown.tool) else {
        app.session.view.piano.dialog = None;
        return;
    };
    let mut params = shown.params.clone();
    let rows = tool.fields.iter().filter(|field| !matches!(field.2, Input::Fixed)).count();
    let size = vec2(WIDTH, rows as f32 * ROW + FOOT + 34.0);
    let (mut open, mut done) = (true, None);
    egui::Window::new(tool.label)
        // Each tool's window has its own size, which egui remembers by the id.
        .id(egui::Id::new(("piano.dialog", tool.id)))
        .open(&mut open)
        .default_pos(workspace.center() - size / 2.0)
        .constrain_to(workspace)
        .collapsible(false)
        .resizable(false)
        .frame(frame)
        .show(ctx, |ui| {
            let area = pickers::well(ui, size);
            done = body(app, ui, area, tool, &mut params);
        });
    // Enter applies and Escape leaves, unless a number is being typed.
    if !ctx.egui_wants_keyboard_input() {
        let pressed = |key: Key| ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, key));
        done = done.or(pressed(Key::Enter).then_some(true)).or(pressed(Key::Escape).then_some(false));
    }
    // A command that refuses its parameters keeps the dialog open on the reason (in the hint bar).
    let closed = match done.filter(|_| open) {
        Some(true) => app.note_tool(tool.command, Value::Object(params.clone())),
        Some(false) => true,
        None => !open,
    };
    app.session.view.piano.dialog = (!closed).then_some(Dialog { params, ..shown });
}

/// Paints the dialog and applies what is clicked to `params`. Returns what its buttons said:
/// `Some(true)` to apply, `Some(false)` to leave.
fn body(app: &mut LoopcraftApp, ui: &mut Ui, area: Rect, tool: &Tool, params: &mut Map<String, Value>) -> Option<bool> {
    let mut y = area.top();
    for (key, caption, input) in tool.fields {
        if matches!(input, Input::Fixed) {
            continue;
        }
        let row = Rect::from_min_max(pos2(area.left(), y), pos2(area.right(), y + ROW - 6.0));
        y += ROW;
        widgets::label(ui.painter(), row, caption, 12.0, t::TEXT());
        let (rect, id) = (row.with_min_x(row.left() + CAPTION), format!("piano.dialog.{key}"));
        let Some(value) = params.get_mut(*key) else { continue };
        match *input {
            Input::Number(min, max, _, step) => {
                if let Some(to) = number(app, ui, &id, rect, value.as_f64().unwrap_or(min), (min, max, step)) {
                    *value = stored(to, step);
                }
            }
            Input::Choice(names) => {
                let choices: Vec<(Value, String)> = names.iter().map(|name| (json!(name), piano::title(name))).collect();
                pick(app, ui, &id, rect, value, &choices);
            }
            Input::Switch => {
                let lamp = Rect::from_min_size(rect.min, vec2(rect.height(), rect.height()));
                if widgets::led(app, ui, &id, lamp, value.as_bool() == Some(true), caption).clicked() {
                    *value = json!(value.as_bool() != Some(true));
                }
            }
            Input::Maybe => pick(app, ui, &id, rect, value, &[(Value::Null, "Keep".into()), (json!(true), "On".into()), (json!(false), "Off".into())]),
            Input::Fixed => {}
        }
    }

    let foot = Rect::from_min_max(pos2(area.left(), area.bottom() - 24.0), area.max);
    let (target, buttons) = foot.split_left_right_at_x(foot.right() - 172.0);
    let on = match app.note_targets() {
        Some(notes) if app.piano.selected.is_empty() => format!("On the {} notes in the time selection", notes.len()),
        Some(notes) if notes.len() == 1 => "On the selected note".to_string(),
        Some(notes) => format!("On the {} selected notes", notes.len()),
        None => "On every note".to_string(),
    };
    widgets::label(ui.painter(), target, &on, 12.0, t::TEXT_DIM());
    let (left, right) = buttons.split_left_right_at_fraction(0.5);
    let leave = widgets::text_button(app, ui, "piano.dialog.cancel", left.shrink2(vec2(2.0, 0.0)), "Close", false, "Close without changing the notes (Escape)");
    let go = widgets::text_button(app, ui, "piano.dialog.go", right.shrink2(vec2(2.0, 0.0)), "Apply", true, "Change the notes, as one step to undo (Enter)");
    if go { Some(true) } else { leave.then_some(false) }
}

/// A row of buttons, one per choice (value, caption), the one `value` is on lit: a click sets
/// it. Each registers as `<id>.<n>`.
fn pick(app: &mut LoopcraftApp, ui: &Ui, id: &str, rect: Rect, value: &mut Value, choices: &[(Value, String)]) {
    let pitch = (rect.width() + 4.0) / choices.len().max(1) as f32;
    for (n, (choice, name)) in choices.iter().enumerate() {
        let at = Rect::from_min_size(rect.min + vec2(pitch * n as f32, 0.0), vec2(pitch - 4.0, rect.height()));
        if widgets::text_button(app, ui, &format!("{id}.{n}"), at, name, choice == value, "") {
            *value = choice.clone();
        }
    }
}

/// A number set into the dialog, to drag or to type (`<id>`), between a key that lowers it by a
/// step and one that raises it (`<id>.less`, `<id>.more`). Returns what it was changed to.
fn number(app: &mut LoopcraftApp, ui: &mut Ui, id: &str, rect: Rect, value: f64, (min, max, step): (f64, f64, f64)) -> Option<f64> {
    let well = rect.shrink2(vec2(KEY + 6.0, 0.0));
    widgets::sunken(ui.painter(), well, 3.0, t::INSET_DARK());
    let mut typed = value;
    let mut inside =
        ui.new_child(egui::UiBuilder::new().max_rect(well.shrink2(vec2(4.0, 2.0))).layout(egui::Layout::centered_and_justified(egui::Direction::LeftToRight)));
    // The well is the frame: the field itself is bare until the pointer is on it.
    let look = &mut inside.visuals_mut().widgets;
    (look.inactive.weak_bg_fill, look.inactive.bg_stroke) = (egui::Color32::TRANSPARENT, egui::Stroke::NONE);
    let field = inside.add(egui::DragValue::new(&mut typed).range(min..=max).speed(step / 4.0).max_decimals(if step >= 1.0 { 0 } else { 2 }));
    app.register(id, field.rect);
    if field.hovered() {
        app.hint = "Drag to change, double-click to type a value".into();
    }
    let mut to = (typed != value).then_some(typed);
    for (name, caption, x, by) in [("less", "−", rect.left(), -step), ("more", "+", rect.right() - KEY, step)] {
        let key = Rect::from_min_size(pos2(x, rect.top()), vec2(KEY, rect.height()));
        if widgets::text_button(app, ui, &format!("{id}.{name}"), key, caption, false, "") {
            // Steps of a tenth must not drift: kept to the hundredths the field shows.
            to = Some(((value + by) * 100.0).round() / 100.0);
        }
    }
    to.map(|to| to.clamp(min, max))
}
