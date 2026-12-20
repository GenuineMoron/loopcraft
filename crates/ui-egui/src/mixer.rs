//! The mixer: a strip per insert (number and name, mute, pan, stereo width, peak readout, fader,
//! meter, and at its foot the send it receives from the selected insert) and the selected insert's
//! effect rack on the right. The master's strip stays put at the left while the others scroll;
//! cables along the foot of the strips show where the selected insert goes.

use std::borrow::Cow;
use std::cell::RefCell;

use craft::audio::ui::controls::Fader;
use craft::audio::ui::meter::{ChannelLevel, MeterBridge, MeterLook, MeterZones};
use craft::audio::ui::mixer::{ChannelStrip, NameTurn, RouteKind, StripLayout, StripRoute, StripRow, StripWidth, fader_meter};
use craft::behavior::{ColumnKey, ColumnWidth, DisplayOrder, DropOperation, EditEvent, IconId, ItemSource, NavShape, Roving};
use craft::theme::Variant;
use craft::theme::variant::{Emphasis, Tone};
use craft::ui::buttons::{Button, IconButton};
use craft::ui::choice::{Switch, SwitchLook};
use craft::ui::contract::{
    ActivateOn, Bind, CollectionEvent, ColumnSpec, Gap, LeadOnOpen, LeastWidth, Props as _, ReorderRule, Scroll, SelectMode, Show as _, ShowCollection as _,
    ShowContainer as _, Sizing, ToggleColumn, clicked,
};
use craft::ui::display::{Badge, BadgeShape, Divider, Elide, Lamp, Text};
use craft::ui::layout_components::{Row, Stack};
use craft::ui::list::{List, ListRow, RowInk, ToggleCell, ToggleFace, ToggleState};
use craft::ui::menu::{Menu, MenuItem};
use craft::ui::primitives::IconSpec;
use craft::ui::runtime::drag::{self, DropMark, DropTarget, DropZone};
use craft::ui::runtime::env::{Env, Label, with_env};
use craft::ui::runtime::focus::focus_in_run;
use craft::ui::runtime::measure;
use craft::ui::style::{DataColor, SurfaceKind};
use craft::ui::text::TextField;
use craft::ui::value_drag::{AngleDial, DialDrag, DialFill, DialSize, SliderCapLook, SliderScale};
use egui::{Pos2, Rect, Response, Ui};
use loopcraft_engine::{MixerLayout, Session, presets, userpresets};
use loopcraft_project::{EffectSlot, Project};
use serde_json::{Value, json};

use crate::dialogs::Then;
use crate::{DragPayload, FileDialog, LoopcraftApp, PluginTarget, gesture, widgets};

const SLOTS: usize = 10;
/// The fader's floor: below it the readout says "-∞" and the command sets silence.
const FLOOR_DB: f64 = -96.0;
/// The labelled marks of a strip's fader, in dB, production's scale: every 6 dB near unity, then -36.
const MARKS: [f64; 6] = [0.0, -6.0, -12.0, -18.0, -24.0, -36.0];
/// The marks a strip too short for every label keeps first.
const THIN_MARKS: [f64; 3] = [0.0, -12.0, -24.0];
/// The meter's warning zone starts where production's amber started (70% of -48..+6 dB); the bad
/// zone at full scale.
const WARN_DB: f32 = -10.2;
const ENABLED: ColumnKey = ColumnKey::new("enabled");
const NAME: ColumnKey = ColumnKey::new("name");

/// What the mixer keeps from frame to frame; none of it is the project's.
#[derive(Default)]
pub struct State {
    /// The highest level each meter has shown since its readout was last clicked (linear gain).
    held: Vec<f32>,
    /// What is typed into the effect list of an empty slot.
    search: String,
    /// A new selection or a resized dock may put the selected strip beyond the scroll view.
    shown: Option<(usize, MixerLayout, f32)>,
    /// Arrow navigation can put the keyboard on a strip without selecting it.
    focused_strip: Option<usize>,
    /// Explicit requests from the control channel take priority over bringing the selection into view.
    reveal: Option<usize>,
    /// Whether the strip row, when it last ran, was still bringing the strip it was asked for into view
    /// (`StripRowOutput::revealing`).
    revealing: bool,
}

impl State {
    /// Asks the strip row to bring insert `i` into view when it next runs, as a click by key on one of
    /// its controls needs (`control.rs`).
    pub(crate) fn reveal(&mut self, i: usize) {
        self.reveal = Some(i);
    }

    /// Whether a strip asked for is still on its way into view: the strip row took the ask and has not
    /// run the strip in view yet. An ask the row has not taken (the mixer has not run since) is nothing
    /// to wait for.
    pub(crate) fn revealing(&self) -> bool {
        self.reveal.is_none() && self.revealing
    }

    /// Takes this frame's meter levels into the peaks held.
    pub(crate) fn hold(&mut self, meters: &[[f32; 2]]) {
        self.held.resize(meters.len(), 0.0);
        for (held, [l, r]) in self.held.iter_mut().zip(meters) {
            *held = held.max(*l).max(*r);
        }
    }
}

/// Fader travel ↔ gain: 80% of the travel is unity, the top is about +4 dB.
pub(crate) fn fader_to_gain(pos: f32) -> f32 {
    (pos.clamp(0.0, 1.0) / 0.8).powi(2)
}

pub(crate) fn gain_to_fader(gain: f32) -> f32 {
    (gain.max(0.0).sqrt() * 0.8).clamp(0.0, 1.0)
}

/// A linear gain in decibels, as the readouts show it.
fn db(gain: f32) -> String {
    if gain < 1e-4 { "-inf".to_string() } else { format!("{:+.1}", 20.0 * gain.log10()) }
}

/// A pan position (-1 to 1) as a screen reader says it: `30% left`.
pub(crate) fn pan_reading(pan: f32) -> String {
    let percent = (pan * 1000.0).round() / 10.0;
    if percent == 0.0 {
        "Centre".to_string()
    } else if percent < 0.0 {
        format!("{}% left", -percent)
    } else {
        format!("{percent}% right")
    }
}

/// Master fader steps near unity can be smaller than a tenth of a decibel.
pub(crate) fn db_reading(gain: f32) -> String {
    if gain > 0.0 { format!("{:+.2} dB", 20.0 * gain.log10()) } else { "-inf dB".to_string() }
}

pub fn insert_name(session: &Session, i: usize) -> String {
    name_of(&session.project, i)
}

/// The name of insert `i` of `project`: its own, else "Master" or "Insert <i>".
fn name_of(project: &Project, i: usize) -> String {
    match project.mixer.get(i) {
        Some(ins) if !ins.name.is_empty() => ins.name.clone(),
        _ if i == 0 => "Master".into(),
        _ => format!("Insert {i}"),
    }
}

/// What every control of a parameter offers on a right-click: an automation clip of `target`,
/// and a hardware controller for it.
pub(crate) fn target_items(target: Value) -> [(&'static str, &'static str, Value); 2] {
    [
        ("Create automation clip", "automation.add", json!({"target": target, "place": true})),
        ("Link to controller…", "controller.learn", json!({"target": target})),
    ]
}

/// A context-menu body attached to a control's response (the body of its `Menu::context`): the
/// command picked, when one is. Agents click an item as `<key>.menu.<label>`, the label spelled
/// as [`widgets::menu_id`] has it.
pub(crate) fn target_menu(ui: &mut Ui, key: &str, target: Value) -> Option<(&'static str, Value)> {
    menu_items(ui, &format!("{key}.menu"), target_items(target).map(|(label, command, params)| (label, command, params, true)))
}

/// One menu row per item (label, command, parameters, enabled), keyed `<menu>.<label as menu_id>`:
/// the command of the row that ran, if any.
fn menu_items<const N: usize>(ui: &mut Ui, menu: &str, items: [(&'static str, &'static str, Value, bool); N]) -> Option<(&'static str, Value)> {
    let mut picked = None;
    for (label, command, params, enabled) in items {
        if item(ui, menu, &widgets::menu_id(label), label, enabled) {
            picked = Some((command, params));
        }
    }
    picked
}

/// A menu row keyed `<menu>.<id>`: whether it ran this pass.
fn item(ui: &mut Ui, menu: &str, id: &str, label: impl Into<Label>, enabled: bool) -> bool {
    MenuItem::new(label).enabled(enabled).automation_key(format!("{menu}.{id}")).show(ui).ran
}

/// Mixer tracks were renumbered, or one took another's effects: the peaks held were other tracks'.
/// (The open effect editors see to themselves: `plugin::follow_windows`.)
pub(crate) fn renumbered(app: &mut LoopcraftApp) {
    app.mixer.held.clear();
}

/// The kinds on offer for an effect slot, the favourites first.
pub(crate) fn effect_kinds() -> impl Iterator<Item = loopcraft_project::PluginKind> {
    loopcraft_engine::workspace::visible_kinds().into_iter().filter(|kind| !kind.is_generator())
}

/// What a control of the mixer asked for this pass. The strips' and the rack's regions only read
/// the project, so they borrow nothing of the app; what they ask for is applied once the panel
/// has been shown. A region runs again in a layout's measuring run, which takes no input, so an
/// input's request is made once.
enum Act {
    Exec(&'static str, Value),
    /// A click on a peak readout: the peak held starts over.
    ClearHeld(usize),
    /// A double click on a strip's head.
    Rename(usize),
    /// The tracks are about to be renumbered.
    Renumber,
    /// A state file to pick for a command that reads or writes one.
    Pick(FileDialog, &'static str, Value),
    /// A click on a slot with an effect: its editor.
    Open(usize, usize),
    /// The slot menu's "Save preset…".
    SavePreset(Value),
}

/// What the strips read of the app this pass.
struct Desk<'a> {
    project: &'a Project,
    selected: usize,
    channel: usize,
    held: &'a [f32],
    meters: &'a [[f32; 2]],
    layout: MixerLayout,
    acts: &'a RefCell<Vec<Act>>,
}

impl Desk<'_> {
    fn act(&self, act: Act) {
        self.acts.borrow_mut().push(act);
    }

    fn exec(&self, command: &'static str, params: Value) {
        self.act(Act::Exec(command, params));
    }
}

/// The strip width of a mixer layout, for the master or for an insert.
fn strip_width(layout: MixerLayout, master: bool) -> StripWidth {
    match (layout, master) {
        (MixerLayout::Compact, false) => StripWidth::Narrow,
        (MixerLayout::Compact, true) => StripWidth::MasterNarrow,
        (MixerLayout::Wide, false) => StripWidth::Wide,
        (MixerLayout::Wide, true) => StripWidth::MasterWide,
        (MixerLayout::Large, false) => StripWidth::Large,
        (MixerLayout::Large, true) => StripWidth::MasterLarge,
    }
}

/// Leave room for the master, one insert and their dividers before sizing the effects column.
/// Give the column a definite width so the row cannot shrink it again after laying out the strips.
fn effects_width(ui: &Ui, layout: MixerLayout) -> LeastWidth {
    let tokens = &Env::of(ui).tokens;
    let lengths = &tokens.size.length;
    let pair = match layout {
        MixerLayout::Compact => lengths.strip_master_narrow + lengths.strip_narrow,
        MixerLayout::Wide => lengths.strip_master_wide + lengths.strip_wide,
        MixerLayout::Large => lengths.strip_master_large + lengths.strip_large,
    };
    let room = (ui.available_width() - pair - tokens.space.gap.item).max(0.0);
    LeastWidth::Points(room.min(LeastWidth::SideMenu.points(tokens)) as u16)
}

/// The mixer panel's body, as the dock shows it.
pub fn show(app: &mut LoopcraftApp, ui: &mut Ui) {
    let project = app.session.project.clone();
    let selected = app.session.insert;
    let layout = app.session.view.mixer_layout;
    // The ask stays through a sizing run, which registers no reveal: the real run asks the strip row.
    let sizing = ui.is_sizing_pass();
    let reveal = if sizing { app.mixer.reveal } else { app.mixer.reveal.take() };
    // The master is fixed. When a project opens on it, reveal the first scrolling insert
    // instead of leaving the row at the previous project's selection.
    let target = if selected == 0 && project.mixer.len() > 1 { 1 } else { selected };
    let shown = (selected, layout, ui.available_width());
    let reveal = reveal.or_else(|| match app.mixer.shown {
        Some(previous) if previous == shown => None,
        // Only the width changed. Keep the keyboard in sight even when the effects belong to another strip.
        Some((i, kind, _)) if (i, kind) == (selected, layout) => app.mixer.focused_strip.filter(|&i| i < project.mixer.len()).or(Some(target)),
        _ => Some(target),
    });
    let width = effects_width(ui, layout);
    let mut search = std::mem::take(&mut app.mixer.search);
    let acts = RefCell::new(Vec::new());
    let desk = Desk { project: &project, selected, channel: app.session.channel, held: &app.mixer.held, meters: &app.meters, layout, acts: &acts };
    let mut revealing = None;
    widgets::built_apart(|| Row::new().sizing(Sizing::Fill).gap(Gap::None)).show(ui, |ui, _| {
        revealing = Some(strips(ui, &desk, reveal));
        effects(ui, &desk, width, &mut search);
    });
    if !sizing && let Some((revealing, focused_strip)) = revealing {
        app.mixer.shown = Some(shown);
        app.mixer.focused_strip = focused_strip;
        app.mixer.revealing = revealing;
    }
    app.mixer.search = search;
    apply(app, acts.into_inner());
}

/// Runs what the mixer's controls asked for.
fn apply(app: &mut LoopcraftApp, acts: Vec<Act>) {
    for act in acts {
        match act {
            Act::Exec(command, params) => {
                app.exec(command, params);
            }
            Act::ClearHeld(i) => {
                if let Some(held) = app.mixer.held.get_mut(i) {
                    *held = 0.0;
                }
            }
            Act::Rename(i) => {
                let name = insert_name(&app.session, i);
                app.ask("Rename mixer track", &name, "mixer.set", json!({"insert": i}));
            }
            Act::Renumber => renumbered(app),
            Act::Pick(dialog, command, params) => app.pick(dialog, Then::Run(command, params, false)),
            Act::Open(insert, slot) => app.open_plugin(PluginTarget::Effect(insert, slot)),
            Act::SavePreset(here) => app.ask("Save preset", "", "preset.save", here),
        }
    }
}

/// The strip id of insert `i`: stable within a session, and never 0.
fn strip_id(i: usize) -> u64 {
    i as u64 + 1
}

/// The cables of the selected insert: a send or sidechain to every track it feeds (a send at
/// level 0 is none), and the master when it goes there.
fn routes_of(project: &Project, from: usize) -> Vec<StripRoute> {
    let Some(src) = project.mixer.get(from).filter(|_| from != 0) else { return Vec::new() };
    let sends = src.sends.iter().filter(|send| send.level > 0.0).map(|send| StripRoute {
        from: strip_id(from),
        to: strip_id(send.to),
        kind: if send.sidechain { RouteKind::Sidechain } else { RouteKind::Send },
        level: send.level,
    });
    let master = src.to_master.then(|| StripRoute { from: strip_id(from), to: strip_id(0), kind: RouteKind::Send, level: 1.0 });
    sends.chain(master).collect()
}

/// Whether the strip row is still revealing an insert and which scrolling strip has keyboard focus.
fn strips(ui: &mut Ui, desk: &Desk<'_>, reveal: Option<usize>) -> (bool, Option<usize>) {
    let tokens = &Env::of(ui).tokens;
    let row = tokens.size.control.md;
    // Six control lines cover the level head, mute, pan, peak, routing and their gaps.
    // Keep some travel beyond the cap itself, even if the user drags the splitter up close.
    let least = 6.0 * row + tokens.size.fader.least + tokens.space.gap.item;
    // Restore the turned names and the width dial together, across all strips in the bank.
    let turned = if desk.layout == MixerLayout::Large { 0.0 } else { tokens.size.length.strip_name - tokens.size.control.sm };
    let short = ui.available_height() < least + turned + row + tokens.space.gap.item;
    // Scroll the master and inserts together only if the short layout itself won't fit.
    // Keep the same parent across resizes so the separate sideways scroll keeps its position.
    let view = widgets::built_apart(|| Stack::new().fill());
    let fixed = (ui.available_height() < least).then_some(least);
    let view = if fixed.is_some() { view.scroll(Scroll::vertical()) } else { view };
    let mut shown = (false, None);
    view.show(ui, |ui, _| {
        shown = strip_bank(ui, desk, reveal, short, fixed);
    });
    shown
}

fn strip_bank(ui: &mut Ui, desk: &Desk<'_>, reveal: Option<usize>, short: bool, fixed: Option<f32>) -> (bool, Option<usize>) {
    let ids: Vec<u64> = (0..desk.project.mixer.len()).map(strip_id).collect();
    let mut revealing = false;
    let mut focused = None;
    let ctx = ui.ctx().clone();
    // The strips are one spatial group (L-234): Left and Right go to the same control of the strip beside, while a
    // fader keeps Up and Down. Leave Home and End to the controls and the scroll owner.
    // The roving group only knows the strips that have run, and includes the fixed master.
    let bank = widgets::built_apart(|| {
        // Inside the vertical scroller the master would otherwise take an unbounded height
        // while the sideways viewport gives the inserts a finite one. Align their footers.
        let row = Row::new().gap(Gap::None).roving(Roving::new(NavShape::Spatial).home_end(false));
        match fixed {
            Some(height) => row.fill_width().room_height(height),
            None => row.fill(),
        }
    });
    bank.show(ui, |ui, _| {
        let mut row =
            StripRow::new("Mixer").automation_key("mixer").fixed(1).strip_width(strip_width(desk.layout, false)).routes(routes_of(desk.project, desk.selected));
        if let Some(selected) = reveal {
            row = row.reveal(strip_id(selected));
        }
        revealing = row
            .show(ui, &ids, |ui, i| {
                let (_, ring) = focus_in_run(&ctx, || strip(ui, desk, i, short));
                if i != 0 && ring == Some(true) {
                    focused = Some(i);
                }
            })
            .revealing;
    });
    (revealing, focused)
}

/// A drop of the browser's payload on a strip: an effect joins the track's chain. The target
/// covers the whole strip, so a drop on its fader lands as one on its head.
struct StripDrop {
    insert: usize,
    rect: Rect,
}

impl DropTarget<DragPayload> for StripDrop {
    type Drop = (&'static str, Value);

    fn accept(&self, payload: &DragPayload, _at: Pos2, _op: DropOperation) -> Option<Self::Drop> {
        payload.on_mixer(self.insert)
    }

    fn mark(&self, _drop: &Self::Drop) -> DropMark {
        DropMark::Into(self.rect)
    }
}

fn strip(ui: &mut Ui, desk: &Desk<'_>, i: usize, short: bool) {
    let Some(ins) = desk.project.mixer.get(i) else { return };
    let id = |what: &str| format!("mixer.{i}.{what}");
    let name = name_of(desk.project, i);
    let number = if i == 0 { "M".to_string() } else { i.to_string() };
    let width = strip_width(desk.layout, i == 0);
    let turn = if short || desk.layout == MixerLayout::Large { NameTurn::Level } else { NameTurn::Upward };
    let audible = desk.project.insert_audible(i);
    let held = desk.held.get(i).copied().unwrap_or(0.0);
    let (muted, pan, stereo, volume) = (ins.muted, ins.pan, ins.width, ins.volume);

    let head_number = number.clone();
    let track_color = DataColor::new(widgets::srgba_of(ins.color).into());
    let selected = desk.selected == i;
    let switches = |ui: &mut Ui, _: &mut craft::ui::contract::BodyCx<'_>| {
        let out = Switch::new(Bind::given(audible))
            .look(SwitchLook::Lamp)
            .label("Audible")
            .tooltip("Mute: click to mute, Ctrl+click to solo this track alone, right-click for the track menu and Solo")
            .automation_key(id("mute"))
            .show(ui);
        if out.events.landed().is_some() {
            if i > 0 && out.activation_mods.cmd {
                desk.exec("mixer.soloOnly", json!({"insert": i}));
            } else {
                desk.exec("mixer.set", json!({"insert": i, "muted": !muted}));
            }
        }
        strip_menu(ui, desk, i, &out.response, &id("mute.menu"));
    };
    let pan_region = |ui: &mut Ui, _: &mut craft::ui::contract::BodyCx<'_>| {
        let out = with_env(
            ui,
            |overrides| {
                overrides.values.set(DialSize::Small);
            },
            |ui| {
                let reading = pan_reading(pan);
                AngleDial::new(Bind::given(f64::from(pan)).reset(0.0))
                    .range(-1.0..=1.0)
                    .step(0.001)
                    .key_step(0.02)
                    .drag(DialDrag::Relative)
                    .sweep(135.0)
                    .fill(DialFill::FromCentre)
                    .label("Panning")
                    .tooltip(format!("Mixer track panning: {reading}"))
                    .value_text(reading)
                    .automation_key(id("pan"))
                    .show(ui)
            },
        );
        for (value, drag) in gesture::steps(&out.events, &id("pan")) {
            desk.exec("mixer.set", with_drag(json!({"insert": i, "pan": value as f32}), drag));
        }
        let target = json!({"type": "insert-pan", "insert": i});
        let menu = Menu::context("Panning", &out.response).automation_key(format!("{}.menu", id("pan")));
        if let Some((command, params)) = menu.show(ui, |ui, _| target_menu(ui, &id("pan"), target.clone())).inner.flatten() {
            desk.exec(command, params);
        }
    };
    let width_region = |ui: &mut Ui, _: &mut craft::ui::contract::BodyCx<'_>| {
        let out = with_env(
            ui,
            |overrides| {
                overrides.values.set(DialSize::Small);
            },
            |ui| {
                // A double click goes back to the width as it comes, as an undo step of its own.
                let reading = format!("{:.1}%", stereo * 100.0);
                AngleDial::new(Bind::given(f64::from(stereo)).reset(1.0))
                    .range(0.0..=2.0)
                    .step(0.001)
                    .key_step(0.01)
                    .drag(DialDrag::Relative)
                    .sweep(135.0)
                    .fill(DialFill::FromCentre)
                    .label("Stereo width")
                    .tooltip(format!("Stereo width: {reading}. Double-click for 100%"))
                    .value_text(reading)
                    .automation_key(id("width"))
                    .show(ui)
            },
        );
        for (value, drag) in gesture::steps(&out.events, &id("width")) {
            desk.exec("mixer.set", with_drag(json!({"insert": i, "width": value as f32}), drag));
        }
    };
    let value = |ui: &mut Ui, _: &mut craft::ui::contract::BodyCx<'_>| {
        let clipped = held > 1.0;
        let hint = if clipped { "Peak: this track went over 0 dB and clips; click to reset" } else { "Peak level since the last reset, in dB: click to reset" };
        // A plain figure, without a frame, until the track clips.
        let look = if clipped { Variant::look(Emphasis::Solid, Tone::Bad) } else { Variant::look(Emphasis::Ghost, Tone::Neutral) };
        let button =
            Button::new(db(held)).tight().variant(look).automation_key(id("peak")).tooltip(hint).description(format!("Peak {}", db(held))).value(db(held));
        if button.show(ui).clicked() {
            desk.act(Act::ClearHeld(i));
        }
    };
    let fader = |ui: &mut Ui| {
        let fader = Fader::new("Volume", Bind::given(gain_db(volume)), FLOOR_DB..=top_db())
            .automation_key(id("volume"))
            .scale(SliderScale::custom(db_position, db_at))
            .floor_text(Label::from("-∞"))
            .reset(0.0);
        // In compact inserts the numbered scale would displace the right meter channel. The
        // fixed master keeps the scale in view even when the inserts scroll.
        let fader = if width == StripWidth::Narrow { fader } else { fader.marks(MARKS.to_vec()).thin_marks(THIN_MARKS.to_vec()) };
        // Keep the master recognisable while the inserts scroll or another strip is selected.
        let out = if i == 0 {
            with_env(
                ui,
                |overrides| {
                    overrides.values.set(SliderCapLook::AccentRidged);
                },
                |ui| fader.show(ui),
            )
        } else {
            fader.show(ui)
        };
        for (value, drag) in gesture::steps(&out.events, &id("volume")) {
            desk.exec("mixer.set", with_drag(json!({"insert": i, "volume": db_gain(value)}), drag));
        }
        let [automate, link] = target_items(json!({"type": "insert-volume", "insert": i}));
        let items =
            [(automate.0, automate.1, automate.2, true), (link.0, link.1, link.2, true), ("Reset this track", "mixer.reset", json!({"insert": i}), true)];
        let menu = Menu::context("Volume", &out.response).automation_key(format!("{}.menu", id("volume")));
        if let Some((command, params)) = menu.show(ui, |ui, _| menu_items(ui, &format!("{}.menu", id("volume")), items.clone())).inner.flatten() {
            desk.exec(command, params);
        }
    };
    let [left, right] = desk.meters.get(i).copied().unwrap_or_default();
    let peak = (held >= 1e-4).then(|| level_db(held));
    let levels = [ChannelLevel { level: level_db(left), peak }, ChannelLevel { level: level_db(right), peak }];
    let bridge = |ui: &mut Ui| {
        with_env(
            ui,
            |overrides| {
                overrides.values.set(MeterLook::Desk);
            },
            |ui| {
                MeterBridge::new("Level", &levels)
                    .automation_key(id("meter"))
                    .tooltip("Left and right channel levels in dB")
                    .range(-48.0..=6.0)
                    .zones(MeterZones::new(WARN_DB, 0.0))
                    .show(ui);
            },
        );
    };
    let routing = |ui: &mut Ui, _: &mut craft::ui::contract::BodyCx<'_>| send(ui, desk, i);

    // To a screen reader a strip is a group named by its track, and its controls are named by what they are within
    // it: `Volume` in `Insert 3`. `ChannelStrip` publishes that group, named by its `name`.
    let channel_strip = widgets::built_apart(|| {
        let strip = ChannelStrip::new(name.clone(), name.clone())
            .automation_key(format!("mixer.{i}"))
            .layout(StripLayout::Desk)
            .width(width)
            .name_turn(turn)
            .selected(desk.selected == i)
            .audible(audible)
            // The track's number on a cap, lit in the accent on the selected track.
            .head(move |ui, _| {
                let cap = Badge::new(head_number.clone()).shape(BadgeShape::Tag).sizing(Sizing::FillWidth);
                let cap = if selected { cap.variant(Variant::look(Emphasis::Solid, Tone::Accent)) } else { cap.tint(track_color) };
                cap.show(ui);
            })
            .switches(switches)
            .pan(pan_region)
            .value(value)
            .fader_meter(fader_meter(fader, bridge))
            .routing(routing);
        // Spend the space the level name saves on the fader, not on bringing back the second dial.
        // The strip menu's Stereo width submenu still carries its presets.
        if short { strip } else { strip.under_pan(width_region) }
    });
    let out = channel_strip.show(ui);
    match out.head_clicks {
        1 => desk.exec("mixer.select", json!({"insert": i})),
        2 => desk.act(Act::Rename(i)),
        _ => {}
    }
    if let Some(head) = &out.head {
        strip_menu(ui, desk, i, head, &id("menu"));
    }
    // Only the run that lays the strip out for real is a drop target. A sizing run measures it at
    // no size, and the target it registered would take the owner's ordinal, so the real run's
    // target would change ordinal from pass to pass and never be handed the drop it won.
    if ui.is_sizing_pass() {
        return;
    }
    let zone = DropZone::new(ui.layer_id(), out.response.rect);
    if let Some((command, params)) = drag::zone_target(ui, out.response.id.with("drop"), zone, &StripDrop { insert: i, rect: out.response.rect }) {
        desk.exec(command, params);
    }
}

/// `params` with the gesture's merge key, when the step has one.
fn with_drag(mut params: Value, drag: Option<String>) -> Value {
    if let Some(key) = drag {
        params["drag"] = json!(key);
    }
    params
}

/// The fader's top, in dB: the gain at the end of its travel.
fn top_db() -> f64 {
    20.0 * f64::from(fader_to_gain(1.0)).log10()
}

/// A gain in dB for the fader, at its floor for silence.
fn gain_db(gain: f32) -> f64 {
    if gain <= 0.0 { FLOOR_DB } else { (20.0 * f64::from(gain).log10()).max(FLOOR_DB) }
}

/// The gain of a fader value in dB: silence at the floor.
fn db_gain(value: f64) -> f32 {
    if value <= FLOOR_DB { 0.0 } else { 10f64.powf(value / 20.0) as f32 }
}

/// Where a dB value stands along the fader: the travel of [`gain_to_fader`], 0 at the floor.
fn db_position(value: f64, min: f64, max: f64) -> f64 {
    if value <= min { 0.0 } else { f64::from(gain_to_fader(db_gain(value.min(max)))) }
}

/// The dB value at a place along the fader, the inverse of [`db_position`].
fn db_at(position: f64, min: f64, max: f64) -> f64 {
    let gain = fader_to_gain(position as f32);
    if gain <= 0.0 { min } else { (20.0 * f64::from(gain).log10()).clamp(min, max) }
}

/// A meter level (linear gain) in dBFS, with silence far below the meter's range.
fn level_db(gain: f32) -> f32 {
    20.0 * gain.max(1e-6).log10()
}

/// The right-click menu of strip `i`, hung from `opener` (its head, where a double click renames
/// too, and its mute light, whose right-click is this menu's Solo) and keyed `menu`: what is done to
/// a mixer track as a whole.
fn strip_menu(ui: &mut Ui, desk: &Desk<'_>, i: usize, opener: &Response, menu: &str) {
    let Some(ins) = desk.project.mixer.get(i) else { return };
    let last = desk.project.mixer.len().saturating_sub(1);
    let routed = desk.project.channels.get(desk.channel);
    let shown = Menu::context("Mixer track", opener).automation_key(menu.to_string()).show(ui, |ui, _| {
        let mut picked = None;
        if item(ui, menu, "rename", "Rename…", true) {
            desk.act(Act::Rename(i));
        }
        if let Some(color) = widgets::color_menu(ui, menu, ins.color) {
            picked = Some(("mixer.set", json!({"insert": i, "color": color})));
        }
        if item(ui, menu, "solo", if ins.solo { "Unsolo" } else { "Solo" }, i > 0) {
            picked = Some(("mixer.set", json!({"insert": i, "solo": !ins.solo})));
        }
        Divider::horizontal().show(ui);
        let route = routed.map_or_else(|| "Route selected channel here".to_string(), |ch| format!("Route {} here", ch.name));
        if item(ui, menu, "routeChannel", route, routed.is_some_and(|ch| ch.insert != i)) {
            picked = Some(("channel.set", json!({"channel": desk.channel, "insert": i})));
        }
        Menu::submenu_row_keyed(ui, "Copy state to", format!("{menu}.copyTo"), last > 0, None, |ui, _| {
            for to in (0..=last).filter(|to| *to != i) {
                if item(ui, menu, &format!("copyTo{to}"), name_of(desk.project, to), true) {
                    picked = Some(("mixer.duplicate", json!({"insert": i, "to": to})));
                }
            }
        });
        if MenuItem::new("Reverse polarity").check(ins.invert).automation_key(format!("{menu}.polarity")).show(ui).ran {
            picked = Some(("mixer.set", json!({"insert": i, "invert": !ins.invert})));
        }
        // The presets of the width dial, which a strip too short for it leaves to this menu.
        Menu::submenu_row_keyed(ui, "Stereo width", format!("{menu}.width"), true, None, |ui, _| {
            for (label, width) in [("Mono", 0.0), ("50%", 0.5), ("100%", 1.0), ("150%", 1.5), ("200%", 2.0)] {
                let row = MenuItem::new(label).radio_mark((ins.width - width).abs() < 1e-3);
                if row.automation_key(format!("{menu}.width{}", (width * 100.0) as u32)).show(ui).ran {
                    picked = Some(("mixer.set", json!({"insert": i, "width": width})));
                }
            }
        });
        Divider::horizontal().show(ui);
        let items = [
            ("Move left", "mixer.moveInsert", json!({"insert": i, "to": i.saturating_sub(1)}), i > 1),
            ("Move right", "mixer.moveInsert", json!({"insert": i, "to": i + 1}), i > 0 && i < last),
            ("Add track after", "mixer.addInsert", json!({"after": i}), true),
            ("Save state…", "mixer.saveState", json!({"insert": i}), true),
            ("Load state…", "mixer.loadState", json!({"insert": i}), true),
            ("Reset", "mixer.reset", json!({"insert": i}), true),
            ("Delete track", "mixer.removeInsert", json!({"insert": i}), i > 0),
        ];
        menu_items(ui, menu, items).or(picked)
    });
    let Some((command, params)) = shown.inner.flatten() else { return };
    // The state files are picked in the host's dialog; a programmatic call names its path. Loading a
    // state into one insert renumbers nothing, so the held peaks stay.
    if let Some(dialog) = FileDialog::of_state(command) {
        desk.act(Act::Pick(dialog, command, params));
        return;
    }
    if !matches!(command, "channel.set" | "mixer.set") {
        desk.act(Act::Renumber);
    }
    desk.exec(command, params);
}

/// The routing control at the foot of strip `i`: how much of the selected insert it receives (its
/// light in the accent tone when that feeds the sidechain bus), or on the master whether the
/// selected insert feeds it. Right-click for the routing menu. The selected strip and the master's
/// own selection show none.
fn send(ui: &mut Ui, desk: &Desk<'_>, i: usize) {
    let from = desk.selected;
    let Some(src) = desk.project.mixer.get(from).filter(|_| from != 0 && from != i) else { return };
    let id = format!("mixer.{i}.send");
    let menu = format!("{id}.menu");
    let name = name_of(desk.project, from);
    let only = ("Route to this track only", "mixer.routeTo", json!({"insert": from, "to": i}), true);
    if i == 0 {
        let out = Switch::new(Bind::given(src.to_master))
            .look(SwitchLook::Lamp)
            // In the master's group: where it goes is the group, what comes is the name.
            .label(format!("Route from {name}"))
            .tooltip(format!("{name} to master: click to switch the route on or off, right-click for routing"))
            .automation_key(id.clone())
            .show(ui);
        if let Some(on) = out.events.landed() {
            desk.exec("mixer.route", json!({"insert": from, "to_master": *on}));
        }
        let shown = Menu::context("Routing", &out.response).automation_key(menu.clone()).show(ui, |ui, _| menu_items(ui, &menu, [only.clone()]));
        if let Some((command, params)) = shown.inner.flatten() {
            desk.exec(command, params);
        }
        return;
    }
    let (level, keyed) = src.sends.iter().find(|s| s.to == i).map_or((0.0, false), |s| (s.level, s.sidechain));
    let kind = if keyed { "Sidechain" } else { "Send" };
    widgets::built_apart(|| Row::new().gap(Gap::Tight)).show(ui, |ui, _| {
        let out = with_env(
            ui,
            |overrides| {
                overrides.values.set(DialSize::Icon);
            },
            |ui| {
                let reading = widgets::percent(level);
                AngleDial::new(Bind::given(f64::from(level)).reset(1.0))
                    .range(0.0..=1.0)
                    .step(0.001)
                    .key_step(0.01)
                    .drag(DialDrag::Relative)
                    .sweep(135.0)
                    .fill(DialFill::FromStart)
                    .label(format!("{kind} from {name}"))
                    .tooltip(format!(
                        "{kind} from {name}: {reading}. Click to connect, drag to set the level, drag to zero to disconnect, right-click for routing"
                    ))
                    .value_text(reading)
                    .automation_key(id.clone())
                    .show(ui)
            },
        );
        Lamp::new(format!("{kind} from {name} on"), if level > 0.0 { 1.0 } else { 0.0 }).tone(if keyed { Tone::Accent } else { Tone::Good }).show(ui);
        // A plain send is the sidechain switched off: either way the send is made when it is missing.
        let sidechain = |on: bool| json!({"insert": from, "to": i, "on": on});
        let items = [
            only.clone(),
            ("Sidechain to this track", "mixer.sidechain", sidechain(true), true),
            ("Send to this track", "mixer.sidechain", sidechain(false), true),
        ];
        let shown = Menu::context("Routing", &out.response).automation_key(menu.clone()).show(ui, |ui, _| menu_items(ui, &menu, items.clone()));
        if let Some((command, params)) = shown.inner.flatten() {
            desk.exec(command, params);
        } else if level == 0.0 && out.events.is_empty() && clicked(&out.response) {
            desk.exec("mixer.send", json!({"insert": from, "to": i, "level": 1.0}));
        } else {
            for (value, drag) in gesture::steps(&out.events, &id) {
                desk.exec("mixer.send", with_drag(json!({"insert": from, "to": i, "level": value as f32}), drag));
            }
        }
    });
}

/// The ten slots of an insert's effect rack, keyed by slot index.
struct Slots<'a>(&'a [EffectSlot]);

impl DisplayOrder<usize> for Slots<'_> {
    fn len(&self) -> usize {
        SLOTS
    }

    fn key(&self, at: usize) -> usize {
        at
    }

    fn index_of(&self, key: &usize) -> Option<usize> {
        (*key < SLOTS).then_some(*key)
    }

    fn text(&self, at: usize) -> Option<Cow<'_, str>> {
        Some(self.0.get(at).map_or_else(|| Cow::Owned(format!("Slot {}", at + 1)), |fx| Cow::Borrowed(fx.plugin.kind.label())))
    }
}

impl ItemSource<usize> for Slots<'_> {
    fn toggled(&self, at: usize, _column: &ColumnKey) -> bool {
        self.0.get(at).is_some_and(|fx| fx.enabled)
    }

    fn toggle_enabled(&self, at: usize, _column: &ColumnKey) -> bool {
        at < self.0.len()
    }

    /// A click on an empty slot lists the effects; one on an effect opens its editor.
    fn menu_on_click(&self, at: usize) -> bool {
        at >= self.0.len()
    }
}

/// The effect rack of the selected insert: a header (its name, a new track, the strip width) over
/// the ten slots. A click on an effect opens it, a drag moves it up or down the rack, the lamp
/// switches it on or off and the knob is its mix; the menu of an empty slot lists the effects.
fn effects(ui: &mut Ui, desk: &Desk<'_>, width: LeastWidth, search: &mut String) {
    let insert = desk.selected;
    let Some(ins) = desk.project.mixer.get(insert) else { return };
    let count = ins.effects.len();
    // The effect names sit between a switch and a mix dial. Reserve a side list beside the scrolling strips,
    // letting the track name yield to the header controls when the dock narrows.
    widgets::built_apart(|| Stack::new().sizing(Sizing::RoleWidth(width)).gap(Gap::Tight)).show(ui, |ui, _| {
        widgets::built_apart(|| Row::new().fill_width().gap(Gap::Tight)).show(ui, |ui, _| {
            Text::new(format!("Mixer – {}", name_of(desk.project, insert))).elide(Elide::End).show(ui);
            let add = IconButton::new(IconSpec::svg(IconId::new("plus")))
                .variant(Variant::look(Emphasis::Outline, Tone::Neutral))
                .label("Add a mixer track after this one")
                .tooltip("Add a mixer track after this one")
                .automation_key("mixer.addInsert")
                .show(ui);
            if add.clicked() {
                desk.act(Act::Renumber);
                desk.exec("mixer.addInsert", json!({"after": insert}));
            }
            // The caption names the width the strips have; a click goes to the next.
            let caption = match desk.layout {
                MixerLayout::Compact => "Compact",
                MixerLayout::Wide => "Wide",
                MixerLayout::Large => "Large",
            };
            let width = Button::new(caption).tooltip("Strip width: compact, wide, or large with taller meters").automation_key("mixer.layout").show(ui);
            if width.clicked() {
                desk.exec("mixer.layout", json!({}));
            }
        });
        let mixes = RefCell::new(Vec::new());
        let ctx = ui.ctx().clone();
        let columns = vec![ColumnSpec::toggle(ENABLED, Label::Empty, ToggleColumn::default()), ColumnSpec::new(NAME, Label::Empty, ColumnWidth::fill(1.0))];
        let source = Slots(&ins.effects);
        let shown = with_env(
            ui,
            |overrides| {
                overrides.values.set(DialSize::Icon);
            },
            |ui| {
                let list = widgets::built_apart(|| {
                    List::<usize>::new("Effects")
                        .select(SelectMode::None)
                        // A rack selects nothing, so the keyboard arrives on its first slot.
                        .lead_on_open(LeadOnOpen::First)
                        .header(false)
                        // Own the scroll in a short dock and stop on a whole slot. The strips scroll separately.
                        .sizing(Sizing::FillWidth)
                        .columns(columns.clone())
                        .activate(ActivateOn::Click)
                        .menu_on_click(true)
                        .reorder(ReorderRule::new())
                        .tooltip("Effect: click to open, drag to reorder, right-click for presets and more")
                        .automation_key("mixer.effects")
                });
                list.show_items(ui, &source, &mut |&s, icx| {
                    let key = format!("mixer.slot{s}");
                    let Some(fx) = ins.effects.get(s) else {
                        return ListRow::new(format!("Slot {}", s + 1))
                            .row_surface(SurfaceKind::Sunken)
                            .layer(true)
                            .ink(RowInk::Muted)
                            .automation_key(key)
                            .tooltip("Empty slot: click to add an effect, or to paste the one copied")
                            .cells(icx.cells())
                            .state(icx.row.clone());
                    };
                    let mix = format!("{key}.mix");
                    let reading = widgets::percent(fx.mix);
                    let dial = AngleDial::new(Bind::given(f64::from(fx.mix)).reset(1.0))
                        .range(0.0..=1.0)
                        .step(0.001)
                        .key_step(0.01)
                        .drag(DialDrag::Relative)
                        .sweep(135.0)
                        .fill(DialFill::FromStart)
                        .label("Effect mix")
                        .tooltip(format!("Effect mix: {reading} of the signal goes through the effect"))
                        .value_text(reading)
                        .automation_key(mix.clone());
                    let (mixes, ctx) = (&mixes, &ctx);
                    // A bypassed effect's name is dimmed.
                    ListRow::new(fx.plugin.kind.label())
                        .layer(true)
                        .ink(if fx.enabled { RowInk::Normal } else { RowInk::Muted })
                        .automation_key(key.clone())
                        .tooltip("Effect: click to open, drag to reorder, right-click for presets and more")
                        .cells(icx.cells())
                        .state(icx.row.clone())
                        // Lift occupied slots, including bypassed ones, above the empty rows.
                        .row_surface(SurfaceKind::Raised)
                        .striped(true)
                        .toggle(ToggleCell::new(ENABLED, ToggleFace::Lamp, ToggleState::of(fx.enabled), "Switch {row} on or off").key(format!("{key}.enabled")))
                        .trailing_field(dial, move |out| {
                            // The list's measuring run shows the row too; the dial it shows there is not the one on screen.
                            if measure::effect(ctx, "mixer::mix") {
                                mixes.borrow_mut().push((s, mix, out));
                            }
                        })
                })
            },
        );
        for event in &shown.events {
            match event {
                CollectionEvent::Activate(s) if *s < count => desk.act(Act::Open(insert, *s)),
                // The effect list of an empty slot starts with nothing typed.
                CollectionEvent::ContextMenu(request) if request.key >= count => search.clear(),
                CollectionEvent::Toggle(edit) => {
                    if let Some(cell) = edit.landed().filter(|cell| cell.key < count) {
                        desk.exec("mixer.effect", json!({"insert": insert, "slot": cell.key, "enabled": cell.on}));
                    }
                }
                // `to` is the moved slot's place once it is taken out, which is the slot it ends in:
                // what `mixer.moveEffect` takes. A drop where the drag began moves nothing.
                CollectionEvent::Reorder(edit @ (EditEvent::Commit { .. } | EditEvent::Set { .. })) => {
                    if let Some(moved) = edit.landed().filter(|moved| moved.key < count) {
                        let to = moved.to.min(count.saturating_sub(1));
                        if to != moved.key {
                            desk.exec("mixer.moveEffect", json!({"insert": insert, "slot": moved.key, "to": to}));
                        }
                    }
                }
                _ => {}
            }
        }
        for (s, mix, out) in mixes.into_inner() {
            for (value, drag) in gesture::steps(&out.events, &mix) {
                desk.exec("mixer.effect", with_drag(json!({"insert": insert, "slot": s, "mix": value as f32}), drag));
            }
            let target = json!({"type": "effect-mix", "insert": insert, "slot": s});
            let menu = Menu::context("Effect mix", &out.response).automation_key(format!("{mix}.menu"));
            if let Some((command, params)) = menu.show(ui, |ui, _| target_menu(ui, &mix, target.clone())).inner.flatten() {
                desk.exec(command, params);
            }
        }
        if let Some(s) = shown.menu.as_ref().map(|request| request.key) {
            slot_menu(ui, desk, &shown.response, s, &ins.effects, &mut *search);
        }
    });
}

/// The menu of slot `s`, hung from the effect list `list` while the list reports the slot's
/// request: for an effect, what is done to it; for an empty slot, the copied effect to paste and
/// the effects to add, narrowed by what is typed (Enter takes the first).
fn slot_menu(ui: &mut Ui, desk: &Desk<'_>, list: &Response, s: usize, effects: &[EffectSlot], search: &mut String) {
    let insert = desk.selected;
    let menu = format!("mixer.slot{s}.menu");
    let here = json!({"insert": insert, "slot": s});
    let with = |key: &str, value: Value| {
        let mut params = here.clone();
        params[key] = value;
        params
    };
    let shown = Menu::context("Effect slot", list).automation_key(menu.clone()).show(ui, |ui, _| {
        let mut picked = None;
        let Some(fx) = effects.get(s) else {
            if item(ui, &menu, "paste", "Paste", true) {
                picked = Some(Act::Exec("mixer.pasteEffect", json!({"insert": insert})));
            }
            Divider::horizontal().show(ui);
            let field = TextField::search("Search effects", Bind::bound(&mut *search))
                .placeholder("Search effects…")
                .submits()
                .automation_key(format!("{menu}.search"))
                // The list opens ready to type into.
                .default_stop()
                .show(ui);
            let query = search.trim().to_lowercase();
            let found: Vec<_> = effect_kinds().filter(|kind| kind.label().to_lowercase().contains(&query)).collect();
            if let Some(first) = found.first().filter(|_| field.submitted) {
                picked = Some(Act::Exec("mixer.addEffect", json!({"insert": insert, "kind": first.id()})));
                // The field is no menu row: its pick closes the list as a row's would, or the slot it filled would
                // show its own menu in its place.
                Menu::close_after_pick(ui);
            }
            for kind in &found {
                if item(ui, &menu, kind.id(), crate::workspace::kind_label(*kind).into_owned(), true) {
                    picked = Some(Act::Exec("mixer.addEffect", json!({"insert": insert, "kind": kind.id()})));
                }
            }
            if found.is_empty() {
                Text::new("No effect has that in its name.").show(ui);
            }
            return picked;
        };
        Menu::submenu_row_keyed(ui, "Replace with", format!("{menu}.replace"), true, None, |ui, _| {
            for kind in effect_kinds() {
                if item(ui, &menu, &format!("replace.{}", kind.id()), crate::workspace::kind_label(kind).into_owned(), kind != fx.plugin.kind) {
                    picked = Some(Act::Exec("mixer.replaceEffect", with("kind", json!(kind.id()))));
                }
            }
        });
        Menu::submenu_row_keyed(ui, "Presets", format!("{menu}.presets"), true, None, |ui, _| {
            for preset in presets::of(fx.plugin.kind) {
                if item(ui, &menu, &format!("preset.{}", widgets::menu_id(preset.name)), preset.name, true) {
                    picked = Some(Act::Exec("preset.apply", with("name", json!(preset.name))));
                }
            }
            // The user's own, under the factory ones (renamed and deleted in the effect's window).
            let own = userpresets::of(fx.plugin.kind);
            if !own.is_empty() {
                Divider::horizontal().show(ui);
            }
            for (n, name) in own.iter().enumerate() {
                if item(ui, &menu, &format!("preset.own{n}"), name.clone(), true) {
                    picked = Some(Act::Exec("preset.apply", with("name", json!(name))));
                }
            }
            Divider::horizontal().show(ui);
            if item(ui, &menu, "preset.save", "Save preset…", true) {
                picked = Some(Act::SavePreset(here.clone()));
            }
        });
        Divider::horizontal().show(ui);
        let count = effects.len();
        for (id, label, command, params, enabled) in [
            ("moveUp", "Move up", "mixer.moveEffect", with("to", json!(s.saturating_sub(1))), s > 0),
            ("moveDown", "Move down", "mixer.moveEffect", with("to", json!(s + 1)), s + 1 < count),
            ("bypass", if fx.enabled { "Bypass" } else { "Switch on" }, "mixer.effect", with("enabled", json!(!fx.enabled)), true),
            (
                "smartDisable",
                if fx.smart_disable { "Smart disable: on" } else { "Smart disable: off" },
                "mixer.effect",
                with("smart_disable", json!(!fx.smart_disable)),
                true,
            ),
            ("copy", "Copy", "mixer.copyEffect", here.clone(), true),
            ("paste", "Paste over", "mixer.pasteEffect", here.clone(), true),
            ("delete", "Delete", "mixer.removeEffect", here.clone(), true),
        ] {
            if item(ui, &menu, id, label, enabled) {
                picked = Some(Act::Exec(command, params));
            }
        }
        picked
    });
    if let Some(act) = shown.inner.flatten() {
        desk.act(act);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rig::Rig;

    fn rig() -> Rig {
        // Without the browser: what a command asks of it waits process-wide for the first browser
        // to draw, and the browser's own test must be the one to take it.
        let mut session = Session::default();
        session.view.browser = false;
        Rig::with(session, 1.0 / 60.0)
    }

    #[test]
    fn double_click_restores_send_and_effect_mix_independently() {
        let mut rig = rig();
        rig.set_size(egui::vec2(1600.0, 900.0));
        rig.run("mixer.select", json!({"insert": 1}));
        rig.run("mixer.send", json!({"insert": 1, "to": 2, "level": 1.0}));
        rig.run("mixer.addEffect", json!({"insert": 1, "kind": "delay"}));
        let send = |rig: &Rig| rig.app().session.project.mixer[1].sends.iter().find(|s| s.to == 2).unwrap().level;
        let mix = |rig: &Rig| rig.app().session.project.mixer[1].effects[0].mix;
        let initial = (send(&rig), mix(&rig));
        rig.run("mixer.send", json!({"insert": 1, "to": 2, "level": 0.4}));
        rig.run("mixer.effect", json!({"insert": 1, "slot": 0, "mix": 0.3}));
        let changed = (send(&rig), mix(&rig));
        assert!(changed.0 < initial.0 && changed.1 < initial.1);
        rig.double_click("mixer.2.send");
        assert_eq!((send(&rig), mix(&rig)), (initial.0, changed.1));
        rig.double_click("mixer.slot0.mix");
        assert_eq!((send(&rig), mix(&rig)), initial);
        rig.run("edit.undo", json!({}));
        assert_eq!((send(&rig), mix(&rig)), (initial.0, changed.1));
    }

    #[test]
    fn home_and_end_scroll_the_whole_mixer_without_selecting_an_insert() {
        let mut rig = rig();
        rig.run("mixer.select", json!({"insert": 1}));
        let last = rig.app().session.project.mixer.len() - 1;
        let visible = |rig: &Rig, index: usize| {
            let key = format!("mixer.{index}.select");
            rig.has(&key) && rig.rect("mixer.scroll").x_range().contains(rig.rect(&key).center().x)
        };
        let master = rig.rect("mixer.0.select");
        assert!(visible(&rig, 1) && !visible(&rig, last));
        rig.send("ui.focus", json!({"id": "mixer.1.peak"}));
        rig.key("End");
        assert!(visible(&rig, last) && !visible(&rig, 1), "End must reach the last scrolling strip");
        assert_eq!(rig.rect("mixer.0.select"), master);
        assert_eq!(rig.app().session.insert, 1);
        rig.key("Home");
        assert!(visible(&rig, 1) && !visible(&rig, last), "Home must return to the first scrolling strip");
        assert_eq!(rig.app().session.insert, 1);
    }

    #[test]
    fn selecting_a_visible_insert_keeps_the_strips_beside_it_in_view() {
        let mut rig = rig();
        rig.set_size(egui::vec2(1600.0, 900.0));
        rig.run("mixer.layout", json!({"layout": "compact"}));
        rig.run("mixer.select", json!({"insert": 1}));
        rig.frames(4);
        let before = rig.rect("mixer.1.select");
        let third = rig.rect("mixer.3.select");
        assert!(rig.rect("mixer.scroll").x_range().contains(third.right()));
        rig.run("mixer.select", json!({"insert": 3}));
        rig.frames(4);
        assert_eq!(rig.rect("mixer.1.select"), before, "selecting a visible strip must not move its neighbours");
    }

    #[test]
    fn selecting_an_insert_by_command_reveals_its_strip_beside_the_master() {
        let mut rig = rig();
        rig.run("mixer.layout", json!({"layout":"large"}));
        // Read both strips after the same number of layout frames.
        rig.frames(4);
        let last = rig.app().session.project.mixer.len() - 1;
        let head = format!("mixer.{last}.select");
        let master = rig.rect("mixer.0.select");
        assert!(!rig.has(&head));
        rig.run("mixer.select", json!({"insert":last}));
        rig.frames(4);
        assert_eq!(rig.rect("mixer.0.select"), master, "the fixed master moved when the selection scrolled into view");
        assert!(rig.rect("mixer.scroll").x_range().contains(rig.rect(&head).center().x));
    }

    #[test]
    fn a_new_template_shows_the_first_insert_after_scrolling_to_the_last() {
        let mut rig = rig();
        rig.run("mixer.layout", json!({"layout":"large"}));
        let last = rig.app().session.project.mixer.len() - 1;
        rig.run("mixer.select", json!({"insert": last}));
        rig.frames(4);
        assert!(!rig.has("mixer.1.select"));
        rig.run("file.newFromTemplate", json!({"template": "basic"}));
        rig.frames(4);
        assert!(rig.rect("mixer.scroll").x_range().contains(rig.rect("mixer.1.select").center().x));
    }

    #[test]
    fn strips_hold_peaks_solo_alone_scroll_beside_the_master_and_change_width() {
        let mut rig = rig();
        // A peak is held until its readout is clicked, however the meter falls. (There is a meter
        // for every track once the first block has been rendered.)
        rig.h.state_mut().session.with_renderer(|r| r.render(&mut [0.0; 64]));
        rig.frames(1);
        rig.h.state_mut().mixer.hold(&[[0.0, 0.0], [0.2, 1.5], [0.5, 0.1]]);
        rig.h.state_mut().mixer.hold(&[[0.0, 0.0], [0.0, 0.0], [0.0, 0.0]]);
        rig.frames(3);
        assert_eq!(rig.app().mixer.held[..3], [0.0, 1.5, 0.5]);
        rig.click("mixer.1.peak");
        assert_eq!(rig.app().mixer.held[..3], [0.0, 0.0, 0.5]);

        // A click on a strip's head selects the track.
        rig.click("mixer.2.select");
        assert_eq!(rig.app().session.insert, 2);

        // Ctrl+click solos a track alone, and again lets everything play; a plain click mutes.
        rig.run("mixer.set", json!({"insert": 3, "solo": true}));
        let solos = |rig: &Rig| rig.app().session.project.mixer.iter().enumerate().filter(|(_, ins)| ins.solo).map(|(i, _)| i).collect::<Vec<_>>();
        rig.send("ui.click", json!({"id": "mixer.2.mute", "ctrl": true}));
        assert_eq!(solos(&rig), [2]);
        rig.send("ui.click", json!({"id": "mixer.2.mute", "ctrl": true}));
        assert!(solos(&rig).is_empty() && !rig.app().session.project.mixer[2].muted);
        rig.click("mixer.2.mute");
        assert!(rig.app().session.project.mixer[2].muted);
        // A right-click on the mute light opens the track's menu, whose Solo solos the track.
        rig.pick(rig.rect("mixer.2.mute").center(), "mixer.2.mute.menu", "solo");
        assert_eq!(solos(&rig), [2]);

        // With more tracks than fit, a track the mixer selects (here each one its button adds after
        // the selected one) scrolls into view; the master stays put.
        let master = rig.rect("mixer.0.select");
        for _ in 0..40 {
            rig.click("mixer.addInsert");
        }
        let selected = rig.app().session.insert;
        assert_eq!(selected, 2 + 40, "each added track is selected");
        assert!(rig.has(&format!("mixer.{selected}.volume")) && !rig.has("mixer.1.select"));
        assert_eq!(rig.rect("mixer.0.select"), master);
        assert!(rig.rect(&format!("mixer.{selected}.select")).left() > master.right());
    }

    #[test]
    fn stereo_width_knob_adjusts_between_presets_resets_and_reads_the_saved_value() {
        let dir = crate::rig::sandbox("mixer-width");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("width.loopproj");
        let mut rig = rig();
        let id = "mixer.1.width";
        let knob = rig.rect(id).center();
        rig.drag(knob, knob - egui::vec2(0.0, 20.0));
        let width = rig.app().session.project.mixer[1].width;
        assert!(width > 1.0 && width < 1.5, "{width}");
        // The reset is an undo step of its own, apart from the drag's.
        rig.double_click(id);
        assert_eq!(rig.app().session.project.mixer[1].width, 1.0);
        rig.run("edit.undo", json!({}));
        assert_eq!(rig.app().session.project.mixer[1].width, width);
        rig.run("file.save", json!({"path": path}));
        rig.run("edit.undo", json!({}));
        assert_eq!(rig.app().session.project.mixer[1].width, 1.0);
        rig.run("file.open", json!({"path": path}));
        assert_eq!(rig.value(id), Some(format!("{:.1}%", width * 100.0)));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_click_by_fader_key_reaches_the_cap_beside_the_numbered_scale() {
        let mut rig = rig();
        rig.set_size(egui::vec2(1600.0, 900.0));
        rig.run("mixer.layout", json!({"layout": "wide"}));
        let volume = |rig: &Rig| rig.app().session.project.mixer[1].volume;
        let unity = volume(&rig);
        rig.run("mixer.set", json!({"insert": 1, "volume": 0.3}));
        assert!(volume(&rig) < unity);
        rig.double_click("mixer.1.volume");
        assert_eq!(volume(&rig), unity);
    }

    #[test]
    fn a_compact_insert_keeps_the_stereo_meter_inside_its_strip_beside_the_fader() {
        let mut rig = rig();
        rig.run("mixer.layout", json!({"layout": "compact"}));
        rig.run("mixer.select", json!({"insert": 1}));
        rig.frames(4);
        let strip = rig.rect("mixer.1.select");
        let fader = rig.rect("mixer.1.volume");
        let meter = rig.rect("mixer.1.meter");
        assert!(fader.right() <= meter.left() && meter.right() <= strip.right(), "{fader:?} and {meter:?} under {strip:?}");
    }

    #[test]
    fn short_docked_strips_keep_the_fader_and_send_usable() {
        let mut rig = rig();
        rig.run("view.channelRack", json!({"open": false}));
        rig.run("mixer.select", json!({"insert": 1}));
        // The docked mixer gets shorter until its strips leave the width dial out: that goes first.
        while rig.has("mixer.2.width") && rig.size().y > 240.0 {
            let size = rig.size() - egui::vec2(0.0, 20.0);
            rig.set_size(size);
            rig.frames(3);
        }
        assert!(!rig.has("mixer.2.width"), "a short strip leaves the width dial out");
        let apart = |a: Rect, b: Rect| {
            let shared = a.intersect(b);
            shared.width() <= 0.0 || shared.height() <= 0.0
        };
        for (layout, target) in [("compact", 2), ("wide", 3)] {
            rig.run("mixer.layout", json!({"layout": layout}));
            let [fader, peak, send] = ["volume", "peak", "send"].map(|part| rig.rect(&format!("mixer.{target}.{part}")));
            assert!(apart(fader, peak) && apart(fader, send) && apart(peak, send), "{layout}: {fader:?} {peak:?} {send:?}");
            let before = rig.app().session.project.mixer[target].volume;
            // The cap, as a hand grabs it (the fader's rect holds its labelled scale beside the track too).
            let thumb = rig.rect(&format!("mixer.{target}.volume.thumb")).center();
            rig.drag(thumb, thumb + egui::vec2(0.0, 10.0));
            assert!(rig.app().session.project.mixer[target].volume < before, "{layout}: the fader still moves");
            let key = format!("mixer.{target}.send");
            assert_eq!(rig.value(&key).as_deref(), Some("0%"));
            rig.click(&key);
            assert_eq!(rig.value(&key).as_deref(), Some("100%"));
            assert!(rig.app().session.project.mixer[1].sends.iter().any(|s| s.to == target && s.level > 0.0), "{layout}: the send still connects");
        }
    }

    fn short_demo(size: egui::Vec2) -> Rig {
        let mut session = Session::default();
        session.execute("file.openDemo", &json!({})).unwrap();
        session.view.browser = false;
        crate::rig::tiled(&mut session);
        let mut rig = Rig::sized(session, 1.0 / 60.0, size, 1.0, LoopcraftApp::with_custom_chrome);
        rig.run("mixer.select", json!({"insert": 1}));
        rig
    }

    #[test]
    fn a_short_desk_scrolls_the_master_and_inserts_down_to_their_sends() {
        let mut rig = short_demo(egui::vec2(960.0, 540.0));
        let visible = |rig: &Rig, key: &str| {
            let tree = rig.tree();
            tree.find_key(key).into_iter().any(|node| !tree.clipped(node))
        };
        let sends = ["mixer.0.send", "mixer.2.send"];
        let before = sends.map(|key| rig.rect(key));
        assert!(!visible(&rig, sends[0]), "the short view must need a scroll");
        rig.send("ui.scroll", json!({"id": "mixer.0.select", "dy": -400.0}));
        for (key, start) in sends.into_iter().zip(before) {
            let end = rig.rect(key);
            assert!(end.top() < start.top() && visible(&rig, key), "{key} should come into view: {start:?} to {end:?}");
        }
        for i in [0, 2] {
            let volume = rig.rect(&format!("mixer.{i}.volume"));
            let send = rig.rect(&format!("mixer.{i}.send"));
            assert!(volume.bottom() <= send.top(), "fader and send after scrolling: {volume:?} {send:?}");
        }
        let routed = rig.app().session.project.mixer[1].to_master;
        rig.click("mixer.0.send");
        assert_ne!(rig.app().session.project.mixer[1].to_master, routed, "the revealed switch works");
    }

    #[test]
    fn a_short_desk_scrolls_the_effect_rack_independently_to_the_last_slot() {
        let mut rig = short_demo(egui::vec2(1024.0, 600.0));
        rig.run("mixer.addEffect", json!({"insert": 1, "kind": "delay"}));
        let fixed = |rig: &Rig| ["mixer.layout", "mixer.addInsert", "mixer.effects", "mixer.scroll", "mixer.0.volume", "mixer.2.send"].map(|key| rig.rect(key));
        let before = fixed(&rig);
        let list = rig.rect("mixer.effects");
        assert!(rig.rect("panel.mixer").contains_rect(list));
        assert!(rig.rect("mixer.scroll").right() <= list.left() && rig.rect("mixer.layout").bottom() <= list.top());
        let lamp = rig.rect("mixer.slot0.enabled");
        let mix = rig.rect("mixer.slot0.mix");
        assert!(
            list.contains_rect(lamp) && list.contains_rect(mix) && lamp.right() < list.center().x && list.center().x < mix.left() && mix.right() < list.right(),
            "keep room for the effect name"
        );

        let last = format!("mixer.slot{}", SLOTS - 1);
        let visible = |rig: &Rig| rig.has(&last) && list.contains_rect(rig.rect(&last));
        assert!(!visible(&rig), "the rack has more rows than fit");
        rig.send("ui.scroll", json!({"id": "mixer.slot1", "dy": -400.0}));
        assert!(visible(&rig), "the wheel must reveal the whole last slot");
        assert_eq!(fixed(&rig), before, "the header and strips must stay put");
        rig.click(&last);
        assert!(rig.has(&format!("{last}.menu.search")), "the last slot opens its effect picker");
    }

    #[test]
    fn a_short_desk_with_the_rack_keeps_sends_below_live_faders() {
        let mut rig = short_demo(egui::vec2(1024.0, 600.0));
        for i in [0, 2] {
            let [pan, peak, fader, send, cap] = ["pan", "peak", "volume", "send", "volume.thumb"].map(|part| rig.rect(&format!("mixer.{i}.{part}")));
            assert!(
                pan.bottom() <= peak.top() && peak.bottom() <= fader.top() && fader.bottom() <= send.top(),
                "strip {i}: {pan:?} {peak:?} {fader:?} {send:?}"
            );
            assert!(send.bottom() <= rig.rect("mixer.scroll").bottom(), "strip {i} send in view");
            assert!(fader.height() > cap.height(), "strip {i} needs travel beyond its cap");
        }
        let before = rig.app().session.project.mixer[2].volume;
        let cap = rig.rect("mixer.2.volume.thumb").center();
        rig.drag(cap, cap + egui::vec2(0.0, 10.0));
        assert!(rig.app().session.project.mixer[2].volume < before);
        rig.set_size(egui::vec2(1024.0, 900.0));
        rig.frames(4);
        assert!(rig.has("mixer.2.width"), "the second dial comes back with room");
    }

    #[test]
    fn a_narrow_mixer_keeps_the_selected_strip_and_its_effects_in_reach() {
        let mut rig = rig();
        rig.run("mixer.layout", json!({"layout": "compact"}));
        rig.run("mixer.select", json!({"insert": 3}));
        rig.run("mixer.addEffect", json!({"insert": 3, "kind": "delay"}));
        let original = rig.rect("panel.mixer");
        // Leave the playlist and mixer just enough room for their dock minima.
        rig.set_size(egui::vec2(584.0, 900.0));
        rig.frames(4);
        let panel = rig.rect("panel.mixer");
        assert!(panel.width() < original.width());
        let scroll = rig.rect("mixer.scroll");
        let effects = rig.rect("mixer.effects");
        let selected = rig.rect("mixer.3.select");
        assert!(rig.rect("mixer.0.select").right() <= scroll.left() && scroll.right() <= effects.left());
        assert!(scroll.width() >= selected.width() && scroll.x_range().contains(selected.center().x), "{selected:?} outside {scroll:?}");
        assert!(panel.contains_rect(effects) && effects.contains_rect(rig.rect("mixer.slot0.mix")));
    }

    #[test]
    fn narrowing_the_mixer_keeps_the_keyboard_on_a_different_strip_from_the_selection() {
        let mut rig = rig();
        rig.run("mixer.layout", json!({"layout": "compact"}));
        rig.run("mixer.select", json!({"insert": 1}));
        rig.send("ui.focus", json!({"id": "mixer.2.volume"}));
        rig.key("ArrowRight");
        rig.frames(4);
        let fader = "mixer.3.volume";
        assert_eq!(rig.focused().as_deref(), Some(fader));
        assert_eq!(rig.app().session.insert, 1);
        rig.set_size(egui::vec2(584.0, 900.0));
        rig.frames(4);
        let view = rig.rect("mixer.scroll");
        assert_eq!(rig.focused().as_deref(), Some(fader));
        assert!(view.x_range().contains(rig.rect(fader).center().x), "keyboard focus scrolled out of {view:?}");
        assert_eq!(rig.app().session.insert, 1, "resizing must not select the focused strip");
    }

    #[test]
    fn long_track_names_leave_the_effect_rack_controls_inside_the_mixer() {
        let mut rig = rig();
        rig.run("mixer.select", json!({"insert": 1}));
        rig.run("mixer.set", json!({"insert": 1, "name": "Backing vocals and harmonies through the long hall"}));
        rig.run("mixer.addEffect", json!({"insert": 1, "kind": "delay"}));
        let panel = rig.rect("panel.mixer");
        let effects = rig.rect("mixer.effects");
        for key in ["mixer.addInsert", "mixer.layout", "mixer.slot0.enabled", "mixer.slot0.mix"] {
            let control = rig.rect(key);
            assert!(panel.contains_rect(control), "{key} at {control:?} outside {panel:?}");
            assert!(control.left() >= effects.left() && control.right() <= effects.right(), "{key} at {control:?} outside the column {effects:?}");
        }
        assert!(rig.rect("mixer.1.select").right() <= effects.left(), "the first insert fits beside the effects");
    }

    #[test]
    fn slots_take_effects_from_the_list_reorder_by_a_drag_and_carry_a_mix_knob() {
        let mut rig = rig();
        let kinds = |rig: &Rig| rig.app().session.project.mixer[2].effects.iter().map(|fx| fx.plugin.kind.id()).collect::<Vec<_>>();
        rig.run("mixer.select", json!({"insert": 2}));
        // A click on an empty slot lists the effects; typing narrows the list and Enter takes the first.
        rig.click("mixer.slot0");
        assert!(rig.has("mixer.slot0.menu.search") && rig.has("mixer.slot0.menu.reverb"));
        rig.text("chor");
        assert!(rig.has("mixer.slot0.menu.chorus") && !rig.has("mixer.slot0.menu.reverb"));
        rig.key("Enter");
        assert_eq!(kinds(&rig), ["chorus"]);
        assert!(rig.keys("mixer.slot0.menu").is_empty(), "the list closes on a pick: {:?}", rig.keys("mixer.slot0.menu"));
        // The next empty slot's list starts over, and a click takes from it.
        rig.click("mixer.slot1");
        assert_eq!(rig.app().mixer.search, "");
        rig.click("mixer.slot1.menu.delay");
        rig.run("mixer.addEffect", json!({"insert": 2, "kind": "filter"}));
        assert_eq!(kinds(&rig), ["chorus", "delay", "filter"]);
        // An effect added by hand opens its editor; one added by a command does not.
        assert_eq!(rig.app().plugin_windows, [PluginTarget::Effect(2, 0), PluginTarget::Effect(2, 1)]);
        rig.h.state_mut().plugin_windows.clear();
        rig.frames(3);

        // Dragging the first slot onto the third puts it there, as one undo step.
        let (from, to) = (rig.rect("mixer.slot0").center(), rig.rect("mixer.slot2").center());
        rig.drag(from, to);
        assert_eq!(kinds(&rig), ["delay", "filter", "chorus"]);
        rig.run("edit.undo", json!({}));
        assert_eq!(kinds(&rig), ["chorus", "delay", "filter"]);
        // A drag that ends where it began moves nothing, and opens nothing.
        rig.drag(from, from + egui::vec2(30.0, 3.0));
        assert_eq!(kinds(&rig), ["chorus", "delay", "filter"]);

        // The knob on a slot is its mix: a drag down turns it down, and one undo restores it.
        let before = rig.app().session.project.mixer[2].effects[1].mix;
        let knob = rig.rect("mixer.slot1.mix").center();
        rig.drag(knob, knob + egui::vec2(0.0, 70.0));
        let mix = rig.app().session.project.mixer[2].effects[1].mix;
        assert!(mix < before, "{before} → {mix}");
        assert_eq!(rig.value("mixer.slot1.mix"), Some(format!("{:.0}%", mix * 100.0)));
        rig.run("edit.undo", json!({}));
        assert_eq!(rig.app().session.project.mixer[2].effects[1].mix, before);
        // A click on its name opens the editor, and not the slot's menu.
        rig.h.state_mut().plugin_windows.clear();
        rig.click("mixer.slot1");
        assert_eq!(rig.app().plugin_windows, [PluginTarget::Effect(2, 1)]);
        assert!(!rig.has("mixer.slot1.menu.replace"), "a click on an effect opens no menu");

        // The editor's presets are a menu like the others: every entry goes by its id.
        rig.click("plugin.Effect(2, 1).presets");
        rig.click("plugin.Effect(2, 1).presets.menu.pingPong");
        let delay = &rig.app().session.project.mixer[2].effects[1].plugin;
        assert_eq!(delay.kind.param_index("ping_pong").map(|bounce| delay.get(bounce)), Some(1.0));
        // The editor stays on its effect as the rack changes under it, by whatever path (here as
        // the control channel runs a command), and closes with it.
        rig.run("mixer.moveEffect", json!({"insert": 2, "slot": 1, "to": 0}));
        assert_eq!(rig.app().plugin_windows, [PluginTarget::Effect(2, 0)]);
        rig.run("edit.undo", json!({}));
        assert_eq!(rig.app().plugin_windows, [PluginTarget::Effect(2, 1)]);
        rig.run("mixer.removeEffect", json!({"insert": 2, "slot": 1}));
        assert!(rig.app().plugin_windows.is_empty());
    }
}
