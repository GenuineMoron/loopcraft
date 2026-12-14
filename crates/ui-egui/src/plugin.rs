//! Plugin editors. One generic editor body serves every instrument and effect, in the floating dock
//! group of its `Panel::Plugin`: a cell (a dial, or a button stepping through choices) per entry of
//! the plugin's parameter table, in rows of six unless the table has its own shape. A plugin that
//! plays a file adds its sample well above the cells, the parametric equalizer its response curve,
//! the spectrum analyser what it measures, the loudness meter and the tuner what they read, the
//! Peak Controller what it drives ([`crate::plots`]). A plugin with more parameters than fit one
//! window names pages ([`PluginKind::pages`]): a row of tabs then picks which of them the cells
//! show, and the sampler draws the envelope a page shapes beside its cells. The Drum Pads show
//! their pads and the cells of one pad at a time ([`crate::pads`]).
//! An instrument's editor ends in a strip that opens on its channel's note settings (polyphony, cut
//! groups, arpeggiator, echoes, timing, tuning and levels), laid out from their table the same way.

<<<<<<< HEAD
use craft::audio::ui::controls::{ParamCell, ParamControl};
use craft::behavior::{ColumnWidth, SelectionChange, keyed};
use craft::theme::variant::Tone;
use craft::ui::buttons::Button;
use craft::ui::contract::{Bind, CollectionEvent, Gap, Pad, PopupKind, Props as _, Show as _, ShowCollection as _, ShowContainer as _, Sizing, Trigger};
use craft::ui::controls::disclosure::Disclosure;
use craft::ui::display::{Divider, Elide, Picture, PictureSize, Shade, Text};
use craft::ui::layout::{CellAlign, GridFit, RowAlign, empty_cell};
use craft::ui::layout_components::{Grid, Row, Stack};
use craft::ui::list::ThumbAspect;
use craft::ui::menu::{Menu, MenuItem};
use craft::ui::primitives::{HAlign, PaintShape, StrokeWidth};
use craft::ui::runtime::env::Label;
use craft::ui::style::{SurfaceKind, TypeRole};
use craft::ui::tabs::{Tab, TabKind, TabStrip, TabWidth};
use egui::{CornerRadius, Rect, Response, Ui, pos2, vec2};
use loopcraft_project::{ChannelSettings, Hosted, ParamDesc, Plugin, PluginKind, Project, loudness, parametric_eq as peq, tuner};
=======
use std::sync::Arc;

use egui::{Align2, Key, Modifiers, Pos2, Rect, Sense, Shape, Stroke, Ui, pos2, vec2};
use loopcraft_dsp::{AudioBuffer, gain_to_db};
use loopcraft_project::{
    ChannelSettings, Hosted, ParamDesc, Plugin, PluginKind, Project, analyser, envelope_controller, loudness, parametric_eq as peq, sampler, soundfont, tuner,
};
>>>>>>> c4fd5e6ee77b5313330cd9a9e65bea6f89b2d4f4
use serde_json::{Value, json};

use crate::{LoopcraftApp, PluginTarget, gesture, mixer, pads, plots, widgets};
use loopcraft_engine::userpresets;

/// The cells of a row where the plugin's table names no shape of its own.
const COLUMNS: usize = 6;

/// Where a window's plugin is in the project as it is now: a channel by its row, an effect by its
/// mixer track and slot. The commands and the controls' automation ids go by this.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Place {
    Channel(usize),
    Effect(usize, usize),
}

/// The plugin an open window showed in the project `then`, in the project as it is `now`; `None`
/// when it is gone or the plugin there is of another kind, and the window closes. A channel is
/// known by its id. An effect is the one in its slot if that is unchanged, else the one that has
/// turned up as it was in a slot that did not hold it (it was moved, or its mixer track was),
/// else the one in its slot, edited, as long as the track's effects are of the kinds they were.
/// A window on a plugin the project did not have `then` was opened on it since (an instrument or
/// an effect just added): it stays.
/// shortcut: two tracks with the same effects at the same settings cannot be told apart when
/// one of them is moved; give mixer tracks ids if a window is ever seen on the wrong one.
fn follow(then: &Project, now: &Project, target: PluginTarget) -> Option<PluginTarget> {
    fn slots(project: &Project, insert: usize) -> &[loopcraft_project::EffectSlot] {
        project.mixer.get(insert).map_or(&[], |track| &track.effects)
    }
    let (i, s) = match target {
        PluginTarget::Channel(id) => {
            let kind = |project: &Project| project.channels.iter().find(|c| c.id == id).map(|c| c.plugin.kind);
            return match (kind(then), kind(now)) {
                (None, Some(_)) => Some(target),
                (was, is) => was.filter(|was| is == Some(*was)).map(|_| target),
            };
        }
        PluginTarget::Effect(i, s) => (i, s),
    };
    let Some(was) = slots(then, i).get(s) else { return slots(now, i).get(s).map(|_| target) };
    if slots(now, i).get(s) == Some(was) {
        return Some(target);
    }
    let places = (0..now.mixer.len()).flat_map(|i| (0..slots(now, i).len()).map(move |s| (i, s)));
    let mut moved = places.filter(|&(i, s)| slots(now, i).get(s) == Some(was) && slots(then, i).get(s) != Some(was));
    let kinds = |project: &Project| slots(project, i).iter().map(|fx| fx.plugin.kind).collect::<Vec<_>>();
    match (moved.next(), moved.next()) {
        (Some((i, s)), None) => Some(PluginTarget::Effect(i, s)),
        (None, _) if then.mixer.len() == now.mixer.len() && kinds(then) == kinds(now) => Some(target),
        _ => None,
    }
}

/// Where `target`'s plugin is in `project`, and the plugin; `None` when it is gone. The one
/// resolution of an open editor: its body, its title and the follow step go by it.
fn located(project: &Project, target: PluginTarget) -> Option<(Place, &Plugin)> {
    match target {
        PluginTarget::Channel(id) => project.channels.iter().enumerate().find(|(_, c)| c.id == id).map(|(i, c)| (Place::Channel(i), &c.plugin)),
        PluginTarget::Effect(i, s) => project.mixer.get(i).and_then(|track| track.effects.get(s)).map(|fx| (Place::Effect(i, s), &fx.plugin)),
    }
}

/// Runs the follow and retain step of the open plugin windows without drawing, once per frame
/// before the desk: when the project changed, by whatever path, every window follows its plugin
/// or closes with it, and a window whose plugin has gone closes. The page an editor shows moves
/// with it. The dock group follows its panel, `Panel::Plugin(target)`, so no position is kept here.
pub(crate) fn follow_windows(app: &mut LoopcraftApp) {
    let project = app.session.project.clone();
    if let Some(then) = app.plugins_held.changed(&project) {
        let mut moved = Vec::new();
        app.plugin_windows.retain_mut(|window| {
            let Some(now) = follow(&then, &project, *window) else { return false };
            if now != *window {
                moved.push((*window, now));
            }
            *window = now;
            true
        });
        let pages: Vec<(PluginTarget, usize)> = moved.iter().filter_map(|(was, now)| app.plugin_pages.remove(was).map(|page| (*now, page))).collect();
        app.plugin_pages.extend(pages);
    }
    app.plugin_windows.retain(|window| located(&project, *window).is_some());
    let open = &app.plugin_windows;
    app.plugin_pages.retain(|target, _| open.contains(target));
}

/// The title of the plugin's window: `"{name} ({kind})"` for a channel's instrument and
/// `"{kind} ({mixer track})"` for an effect; `None` when the target is gone.
pub(crate) fn title(app: &LoopcraftApp, target: PluginTarget) -> Option<String> {
    let project = &app.session.project;
    let (place, plugin) = located(project, target)?;
    Some(match place {
        Place::Channel(i) => format!("{} ({})", project.channels.get(i)?.name, plugin.kind.label()),
        Place::Effect(i, _) => format!("{} ({})", plugin.kind.label(), mixer::insert_name(&app.session, i)),
    })
}

/// The floating-group body of `Panel::Plugin(target)`: the preset button, the plugin's own display,
/// the page tabs, the parameter cells and, for an instrument, its channel's settings. A target
/// whose plugin has gone closes its window.
pub(crate) fn editor_body(app: &mut LoopcraftApp, ui: &mut Ui, target: PluginTarget) {
    let project = app.session.project.clone();
    let Some((place, plugin)) = located(&project, target) else {
        app.plugin_windows.retain(|open| *open != target);
        return;
    };
    let tag = format!("plugin.{place:?}");
    if let Some(hosted) = plugin.hosted.as_deref() {
        return installed(app, ui, &tag, hosted);
    }
    let _ = widgets::built_apart(|| Stack::new().gap(Gap::Stack)).show(ui, |ui, _| {
        #[cfg(test)]
        crate::tests_stack::diag_probe("plugin editor body");
        presets(app, ui, place, plugin, &tag);
        display(app, ui, &project, place, plugin, &tag);
        parameters(app, ui, &project, target, place, plugin, &tag);
        if let Place::Channel(index) = place {
            channel_settings(app, ui, &project, index, &tag);
        }
    });
}

/// The page the editor of `target` shows, of a plugin with pages: the one last picked, clamped to
/// the pages there are.
fn page_of(app: &LoopcraftApp, target: PluginTarget, plugin: &Plugin) -> usize {
    app.plugin_pages.get(&target).copied().unwrap_or(0).min(plugin.kind.pages().len().saturating_sub(1))
}

/// The name of the page the editor of the plugin at `place` shows; `None` for a plugin without
/// pages. The envelope plot ([`plots::envelope`]) draws the envelope this page shapes.
pub(crate) fn shown_page(app: &LoopcraftApp, place: Place, plugin: &Plugin) -> Option<&'static str> {
    let target = match place {
        Place::Channel(i) => PluginTarget::Channel(app.session.project.channels.get(i)?.id),
        Place::Effect(i, s) => PluginTarget::Effect(i, s),
    };
    plugin.kind.pages().get(page_of(app, target, plugin)).map(|(name, _)| *name)
}

/// The command that sets a parameter of `target`, without the `param`/`value` fields.
fn param_command(target: Place) -> (&'static str, Value) {
    match target {
        Place::Channel(i) => ("channel.param", json!({"channel": i})),
        Place::Effect(i, s) => ("mixer.effect", json!({"insert": i, "slot": s})),
    }
}

/// What an automation clip of parameter `param` (its index) of `target` drives.
fn automation_target(project: &Project, target: Place, param: usize) -> Value {
    match target {
        Place::Channel(i) => json!({"type": "channel-param", "channel": project.channels.get(i).map(|c| c.id), "param": param}),
        Place::Effect(i, s) => json!({"type": "effect-param", "insert": i, "slot": s, "param": param}),
    }
}

/// Sets one parameter of the plugin at `place`; the one way to set a plugin parameter. `drag` is
/// the undo merge key of the gesture the value came from ([`gesture::steps`]), so a drag is one
/// undo step; `None` makes a step of its own.
pub(crate) fn set_param(app: &mut LoopcraftApp, place: Place, param: &str, value: f32, drag: Option<String>) {
    let (command, mut params) = param_command(place);
    params["param"] = json!(param);
    params["value"] = json!(value);
    if let Some(drag) = drag {
        params["drag"] = json!(drag);
    }
    app.exec(command, params);
}

/// Column and row of each of `count` knobs: rows as long as `shape` says, and where it says
/// nothing (or no more), rows of `columns`.
fn grid(shape: &[usize], columns: usize, count: usize) -> Vec<(usize, usize)> {
    let mut lengths = shape.iter().copied().chain(std::iter::repeat(columns));
    let mut cells = Vec::with_capacity(count);
    for row in 0.. {
        let Some(length) = lengths.next().filter(|_| cells.len() < count) else { break };
        cells.extend((0..length.max(1).min(count - cells.len())).map(|column| (column, row)));
    }
    cells
}

<<<<<<< HEAD
/// The preset button and its menu: the factory presets of this kind of plugin, then the user's own
/// (each a submenu: load, rename, delete), then the entry that saves the settings as one.
fn presets(app: &mut LoopcraftApp, ui: &mut Ui, place: Place, plugin: &Plugin, tag: &str) {
    let kind = plugin.kind;
    let factory: Vec<&'static str> = loopcraft_engine::presets::of(kind).map(|preset| preset.name).collect();
    let button = Button::new("Presets")
        .automation_key(format!("{tag}.presets"))
        .popup(PopupKind::Menu)
        .align(HAlign::Start)
        .sizing(Sizing::FillWidth)
        .tooltip("Presets: click to choose one, or to save these settings as your own")
        .show(ui);
=======
fn editor(app: &mut LoopcraftApp, ui: &mut Ui, project: &Project, target: Place, plugin: &Plugin) {
    if let Some(hosted) = plugin.hosted.as_deref() {
        return installed(app, ui, target, hosted);
    }
    let params = plugin.kind.params();
    let (filed, eq, measured) = (plugin.kind.takes_file(), plugin.kind == PluginKind::ParametricEq, plugin.kind == PluginKind::Analyser);
    let tag = format!("plugin.{target:?}");
    // The page in sight, of a plugin that has pages: which one is the window's own business.
    let (pages, turned) = (plugin.kind.pages(), egui::Id::new((&tag, "page")));
    let page = ui.data(|d| d.get_temp::<usize>(turned)).unwrap_or(0).min(pages.len().saturating_sub(1));
    // A kit shows one pad's knobs, the pad that was last touched, and its own.
    let kit = plugin.kind == PluginKind::DrumPads;
    let shown: Vec<usize> = match pages.get(page) {
        _ if kit => pads::shown(pads::selected(ui, &tag)),
        Some((_, on)) => on.to_vec(),
        None => (0..params.len()).collect(),
    };
    let tabs = if pages.is_empty() { 0.0 } else { TAB_ROW };
    // The equalizer's table is a row per property, so each column of knobs is a band.
    let cells = grid(if kit { pads::ROWS } else { plugin.kind.rows() }, if eq { peq::BANDS } else { COLUMNS }, shown.len());
    let (columns, rows) = cells.iter().fold((0, 0), |(columns, rows), (column, row)| (columns.max(column + 1), rows.max(row + 1)));
    // A page stands in the window its plugin's widest page makes.
    let columns = if pages.is_empty() { columns } else { COLUMNS };
    let metered = matches!(plugin.kind, PluginKind::Loudness | PluginKind::Tuner);
    // A controller (Peak or Envelope), where it is, and what it drives.
    let link = match target {
        Place::Effect(insert, slot) if plugin.kind.controller().is_some() => {
            Some(((insert, slot), project.mixer.get(insert).and_then(|m| m.effects.get(slot)?.link.as_ref())))
        }
        _ => None,
    };
    // What sits between the preset row and the knobs.
    let display = if filed || metered {
        WAVE_H + 6.0
    } else if eq || measured {
        EQ_H + 6.0
    } else if link.is_some() {
        PRESET_ROW
    } else if kit {
        pads::HEIGHT + 6.0
    } else {
        0.0
    };
    // An instrument's window ends in its channel's settings: a bar, and under it, when open, their knobs.
    let channel = match target {
        Place::Channel(i) => project.channels.get(i).map(|ch| (i, &ch.settings)),
        Place::Effect(..) => None,
    };
    let open = channel.is_some() && app.session.view.channel_settings;
    let settings = ChannelSettings::FIELDS;
    let strip = match channel {
        Some(_) if open => STRIP_ROW + CELL.y * settings.len().div_ceil(COLUMNS) as f32,
        Some(_) => STRIP_ROW,
        None => 0.0,
    };
    let width = CELL.x * if open { columns.max(COLUMNS) } else { columns.max(4) } as f32 + 12.0;
    let (rect, _) = ui.allocate_exact_size(vec2(width, CELL.y * rows as f32 + PRESET_ROW + display + tabs + strip + 12.0), Sense::hover());
    let p = ui.painter().clone();
    p.rect_filled(rect, egui::CornerRadius { nw: 0, ne: 0, sw: 4, se: 4 }, t::RACK());
    let mut top = rect.top() + 6.0;

    // Preset row: a menu of the factory presets for this kind of plugin, then the user's own
    // (each a submenu: load, rename, delete), then the entry that saves the settings as one.
    let (kind, menu) = (plugin.kind, format!("{tag}.presets.menu"));
    let presets: Vec<&'static str> = loopcraft_engine::presets::of(kind).map(|pr| pr.name).collect();
    // Listed when they change, not every frame.
    let own = widgets::cached(ui.ctx(), "plugin.presets", (kind, userpresets::revision()), || Arc::new(userpresets::of(kind)));
    let button = Rect::from_min_size(pos2(rect.left() + 6.0, top), vec2(rect.width() - 12.0, PRESET_ROW - 6.0));
    let resp = widgets::hit(app, ui, &format!("{tag}.presets"), button, Sense::click(), "Presets: click to choose one, or to save these settings as your own");
    widgets::button_face(&p, button, &resp, t::BUTTON(), false);
    p.text(button.left_center() + vec2(8.0, 0.0), Align2::LEFT_CENTER, "PRESETS", t::display(10.5), t::TEXT_DIM());
    let count = format!("{} to choose from", presets.len() + own.len());
    p.text(button.right_center() - vec2(24.0, 0.0), Align2::RIGHT_CENTER, count, font(10.5), t::TEXT());
    widgets::caret(&p, button.right_center() - vec2(12.0, 0.0), t::TEXT());
>>>>>>> c4fd5e6ee77b5313330cd9a9e65bea6f89b2d4f4
    // What was picked: a preset to load, or one of the user's to rename or delete, or to save one.
    let (mut chosen, mut renamed, mut deleted, mut save) = (None::<String>, None::<String>, None::<String>, false);
    let _ = Menu::new("Presets").automation_key(format!("{tag}.presets.menu")).opened_by(&button.response, Trigger::Click).show(ui, |ui, _| {
        for name in &factory {
            if MenuItem::new(*name).automation_key(widgets::menu_id(name)).show(ui).ran {
                chosen = Some(name.to_string());
            }
        }
        if !factory.is_empty() {
            Divider::horizontal().show(ui);
        }
        // The engine keeps the listing and refreshes it when a preset is saved, renamed or deleted.
        let own = userpresets::of(kind);
        for (n, name) in own.iter().enumerate() {
            let _ = Menu::submenu_row_keyed(ui, name.clone(), format!("own{n}"), true, None, |ui, _| {
                if MenuItem::new("Load").automation_key(format!("own{n}.load")).show(ui).ran {
                    chosen = Some(name.clone());
                }
                if MenuItem::new("Rename…").automation_key(format!("own{n}.rename")).show(ui).ran {
                    renamed = Some(name.clone());
                }
                if MenuItem::new("Delete").automation_key(format!("own{n}.delete")).show(ui).ran {
                    deleted = Some(name.clone());
                }
            });
        }
        if !own.is_empty() {
            Divider::horizontal().show(ui);
        }
        save |= MenuItem::new("Save preset…").automation_key("save").show(ui).ran;
    });
    let (_, here) = param_command(place);
    if let Some(name) = chosen {
        let mut params = here.clone();
        params["name"] = json!(name);
        app.exec("preset.apply", params);
    }
    if let Some(name) = renamed {
        app.ask("Rename preset", &name, "preset.rename", json!({"kind": kind.id(), "from": name}));
    }
    if let Some(name) = deleted {
        app.exec("preset.delete", json!({"kind": kind.id(), "name": name}));
    }
    if save {
        app.ask("Save preset", "", "preset.save", here);
    }
}

<<<<<<< HEAD
/// What a plugin shows between its preset button and its cells: the pads of a kit, the sample of a
/// plugin that plays a file, the equalizer's curve, the analyser's spectrum, the meters' readings,
/// what a Peak Controller drives.
fn display(app: &mut LoopcraftApp, ui: &mut Ui, project: &Project, place: Place, plugin: &Plugin, tag: &str) {
    match (plugin.kind, place) {
        (PluginKind::DrumPads, Place::Channel(i)) => pads::section(app, ui, i, plugin, tag),
        (PluginKind::ParametricEq, _) => plots::equalizer(app, ui, place, plugin, tag),
        (PluginKind::Analyser, Place::Effect(..)) => plots::spectrum(app, ui, place, plugin, tag),
        (PluginKind::Loudness | PluginKind::Tuner, Place::Effect(insert, slot)) => readings(app, ui, (insert, slot), plugin),
        (PluginKind::PeakController, Place::Effect(insert, slot)) => link_row(app, ui, project, (insert, slot), tag),
        (kind, _) if kind.takes_sample() => plots::sample_well(app, ui, place, plugin, tag),
        _ => {}
=======
    if filed {
        let wave = Rect::from_min_size(pos2(rect.left() + 6.0, top), vec2(rect.width() - 12.0, WAVE_H));
        // A host without a file picker (the web app) has no files to give an effect.
        let pickable = app.picker.is_some();
        let (what, a, tip) = match plugin.kind {
            PluginKind::SoundFont => ("SoundFont", "a SoundFont", "SoundFont: click to load an .sf2 file"),
            PluginKind::Convolution if pickable => (
                "Impulse response",
                "an impulse response",
                "Impulse response: click to load an audio file, or drop one from the browser; right-click to go back to the synthesised space",
            ),
            PluginKind::Convolution => (
                "Impulse response",
                "an impulse response",
                "Impulse response: loading one from a file is in the desktop app; right-click to go back to the synthesised space",
            ),
            _ => ("Sample", "a sample", "Sample: click to load an audio file"),
        };
        let resp = widgets::hit(app, ui, &format!("{tag}.sample"), wave, Sense::click(), tip);
        widgets::lcd(&p, wave, "", 10.0, t::TEXT(), Align2::LEFT_TOP);
        // An audio file from the browser, let go over an effect's display, becomes its file.
        if let Place::Effect(insert, slot) = target
            && app.drag.is_some()
            && ui.rect_contains_pointer(wave)
            && app.offer_drop(|payload| payload.on_effect(plugin.kind, insert, slot))
        {
            p.rect_stroke(wave, 3.0, egui::Stroke::new(1.5, t::ACCENT()), egui::StrokeKind::Inside);
        }
        let inner = wave.shrink(3.0);
        let shown = if plugin.kind == PluginKind::SoundFont {
            app.session.soundfont(&plugin.sample).map(|sf| {
                // The preset the knob picks: its place in the file and its name.
                let index = (plugin.get(soundfont::PRESET).round() as usize).min(sf.presets.len().saturating_sub(1));
                let name = sf.preset(index).map_or("", |preset| preset.name.as_str());
                p.text(wave.center(), Align2::CENTER_CENTER, format!("{} / {}  {name}", index + 1, sf.presets.len()), t::display(13.0), t::TEXT());
            })
        } else {
            // A response the reverb cannot play is not drawn as if it played: the hint says so.
            let playable = |buf: &&std::sync::Arc<AudioBuffer>| plugin.kind != PluginKind::Convolution || loopcraft_audio::unplayable_impulse(buf).is_none();
            app.session.sample(&plugin.sample).filter(playable).map(|buf| {
                waveform(&p, inner, buf);
                match plugin.kind {
                    PluginKind::Sampler => sample_regions(&p, inner, plugin, buf.frames() as f32 / buf.sample_rate.max(1) as f32),
                    PluginKind::Convolution => {}
                    _ => slice_marks(&p, inner, &app.session.slice_frames(plugin), buf.frames()),
                }
            })
        };
        if shown.is_none() {
            let hint = match (plugin.sample.is_empty(), target) {
                (true, Place::Effect(..)) if pickable => format!("Synthesised space — click to load {a}"),
                (true, Place::Effect(..)) => format!("Synthesised space — {a} loads from a file in the desktop app"),
                (true, _) => format!("Click to load {a}"),
                (false, Place::Effect(..)) if app.session.sample(&plugin.sample).is_some() => {
                    format!("{what} cannot be played — the synthesised space plays")
                }
                (false, Place::Effect(..)) => format!("{what} not found — the synthesised space plays"),
                (false, _) => format!("{what} not found — click to replace"),
            };
            p.text(wave.center(), Align2::CENTER_CENTER, hint, font(11.0), t::TEXT_DIM());
        }
        let file = std::path::Path::new(&plugin.sample).file_name().and_then(|f| f.to_str()).unwrap_or("");
        p.text(wave.left_top() + vec2(5.0, 3.0), Align2::LEFT_TOP, file, font(10.0), t::ACCENT());
        // An effect's file goes back to none with a right-click.
        let picked = if resp.secondary_clicked() && matches!(target, Place::Effect(..)) {
            Some(String::new())
        } else if resp.clicked() {
            app.pick(FileDialog::ImportAudio)
        } else {
            None
        };
        if let Some(path) = picked {
            let _ = match target {
                Place::Channel(i) => app.exec("channel.sample", json!({"channel": i, "path": path})),
                Place::Effect(insert, slot) => app.exec("mixer.effect", json!({"insert": insert, "slot": slot, "sample": path})),
            };
        }
        // The sampler's region, and its loop while it loops, are dragged by their handles.
        if let (PluginKind::Sampler, Some(())) = (plugin.kind, shown) {
            let looped = plugin.get(sampler::LOOP) > 0.0;
            wave_handles(app, ui, &format!("{tag}.wave"), inner, target, plugin, &SAMPLER_HANDLES[..if looped { 4 } else { 2 }]);
        }
        // A sampler's sample opens in the audio editor.
        let edit = Rect::from_min_size(wave.right_top() + vec2(-46.0, 4.0), vec2(42.0, 18.0));
        if let (PluginKind::Sampler, Place::Channel(i), Some(())) = (plugin.kind, target, shown)
            && widgets::text_button(
                app,
                ui,
                &format!("{tag}.edit"),
                edit,
                "Edit",
                false,
                "Open the sample in the audio editor: trim, fade, reverse, normalise…",
            )
        {
            app.exec("audio.edit", json!({"channel": i}));
        }
>>>>>>> c4fd5e6ee77b5313330cd9a9e65bea6f89b2d4f4
    }
}

/// A Peak Controller's link: like linking a hardware controller, the other way round, it waits and
/// takes the next knob that moves; a secondary click unlinks. Beside it, what it drives.
fn link_row(app: &mut LoopcraftApp, ui: &mut Ui, project: &Project, (insert, slot): (usize, usize), tag: &str) {
    let driven = project.mixer.get(insert).and_then(|track| track.effects.get(slot)?.link.as_ref());
    let waiting = app.session.controllers.linking == Some((insert, slot));
    let what = match driven {
        _ if waiting => Text::new("Move a knob or fader").tone(Tone::Accent),
        Some(driven) => Text::new(loopcraft_engine::controllers::target_name(&app.session, driven)),
        None => Text::new("Nothing yet").shade(Shade::Muted),
    };
    let mut what = Some(what);
    let _ = widgets::built_apart(|| Row::new().fill_width().align(RowAlign::Start)).show(ui, |ui, _| {
        let button =
            Button::new("Link to…").automation_key(format!("{tag}.link")).tooltip("Link to…: click, then move a knob or fader. Right-click unlinks").show(ui);
        if button.clicked() {
            app.exec("mixer.linkEffect", json!({"insert": insert, "slot": slot, "learn": !waiting}));
        } else if button.context {
            app.exec("mixer.linkEffect", json!({"insert": insert, "slot": slot, "clear": true}));
        }
        if let Some(what) = what.take() {
            what.elide(Elide::End).show(ui);
        }
    });
}

/// The parameter cells: the page tabs of a plugin with pages, then the cells of the page shown (of
/// a kit, the selected pad's and the kit's own), laid out as the plugin's table shapes them, and
/// beside them the envelope the page shapes.
fn parameters(app: &mut LoopcraftApp, ui: &mut Ui, project: &Project, target: PluginTarget, place: Place, plugin: &Plugin, tag: &str) {
    let (pages, page) = (plugin.kind.pages(), page_of(app, target, plugin));
    let kit = plugin.kind == PluginKind::DrumPads;
    let shown: Vec<usize> = match pages.get(page) {
        _ if kit => {
            let channel = match place {
                Place::Channel(i) => project.channels.get(i).map_or(0, |c| c.id),
                Place::Effect(..) => 0,
            };
            pads::shown(pads::selected(app, channel))
        }
        Some((_, on)) => on.to_vec(),
        None => (0..plugin.kind.params().len()).collect(),
    };
    if !pages.is_empty() {
        let order: Vec<usize> = (0..pages.len()).collect();
        let strip = TabStrip::new("Pages").kind(TabKind::Text).width(TabWidth::Even).shown(page).show_items(ui, &keyed(&order, |n| *n), &mut |n, _| {
            let name = pages.get(*n).map_or("", |(name, _)| *name);
            Tab::new(name).automation_key(format!("{tag}.page.{}", name.to_lowercase())).tooltip(format!("{name}: show these settings"))
        });
        for event in strip.response.events {
            let picked = match event {
                CollectionEvent::Selection { change: SelectionChange::Set(keys), .. } => keys.last().copied(),
                CollectionEvent::Selection { change: SelectionChange::Toggle(key), .. } => Some(key),
                _ => None,
            };
            if let Some(page) = picked {
                app.plugin_pages.insert(target, page);
            }
        }
    }
<<<<<<< HEAD
    // The equalizer's table is a row per property, so each column of cells is a band.
    let columns = if plugin.kind == PluginKind::ParametricEq { peq::BANDS } else { COLUMNS };
    let cells = grid(if kit { pads::ROWS } else { plugin.kind.rows() }, columns, shown.len());
    let used = cells.iter().map(|(column, _)| column + 1).max().unwrap_or(0);
    // A page stands in the window its plugin's widest page makes.
    let used = if pages.is_empty() { used } else { used.max(COLUMNS) };
    let _ = widgets::built_apart(|| Row::new().align(RowAlign::Start)).show(ui, |ui, _| {
        knob_grid(app, ui, project, place, plugin, tag, &shown, &cells, used);
        if !pages.is_empty() {
            plots::envelope(app, ui, place, plugin, tag);
=======
    top += tabs;

    let cell_at = |column: usize, row: usize| Rect::from_min_size(pos2(rect.left() + 6.0 + CELL.x * column as f32, top + CELL.y * row as f32), CELL);
    // The page in sight is a group to a screen reader, named as its tab is, its knobs within it.
    let knobs = Rect::from_min_size(pos2(rect.left() + 6.0, top), vec2(rect.width() - 12.0, CELL.y * rows as f32));
    let mut paged = pages.get(page).map(|(name, _)| widgets::group(app, ui, egui::Id::new((&tag, "page", page)), knobs, || (*name).to_string()));
    let knob_ui = match paged.as_mut() {
        Some(page_ui) => page_ui,
        None => &mut *ui,
    };
    for (i, (column, row)) in shown.iter().copied().zip(cells.iter().copied()) {
        let Some(listed) = params.get(i) else { continue };
        let (id, d) = if kit { pads::knob(&tag, i, listed) } else { (format!("{tag}.{}", listed.id), *listed) };
        // An Envelope Controller's channel is picked from the rack by name, not turned to.
        let picked = if plugin.kind == PluginKind::EnvelopeController && i == envelope_controller::CHANNEL {
            channel_picker(app, knob_ui, cell_at(column, row), &id, &d, project, plugin.get(i), automation_target(project, target, i))
        } else {
            control(app, knob_ui, cell_at(column, row), &id, &d, plugin.get(i), false, Some(automation_target(project, target, i)))
        };
        if let Some(v) = picked {
            set_param(app, target, &id, listed.id, v);
>>>>>>> c4fd5e6ee77b5313330cd9a9e65bea6f89b2d4f4
        }
    });
}

/// The cells of `shown` (indices into the plugin's table) at the column and row `cells` gives each,
/// in a grid of `columns`: a cell the shape leaves out of a row stays empty. Each cell sets its
/// parameter; a dial's secondary click offers its automation clip and controller link.
#[allow(clippy::too_many_arguments)]
fn knob_grid(
    app: &mut LoopcraftApp,
    ui: &mut Ui,
    project: &Project,
    place: Place,
    plugin: &Plugin,
    tag: &str,
    shown: &[usize],
    cells: &[(usize, usize)],
    columns: usize,
) {
    let kit = plugin.kind == PluginKind::DrumPads;
    let params = plugin.kind.params();
    let _ = Grid::of_columns(vec![ColumnWidth::Content; columns]).fit(GridFit::Fixed).cells(CellAlign::Top).show(ui, |ui, _| {
        // The grid places its cells row-major: the cell at (column, row) is the `row * columns + column`th.
        let mut placed = 0;
        for (&i, &(column, row)) in shown.iter().zip(cells) {
            let Some(listed) = params.get(i) else { continue };
            let at = row * columns + column;
            for _ in placed..at {
                empty_cell(ui);
            }
            placed = at + 1;
            let (id, d) = if kit { pads::knob(tag, i, listed) } else { (format!("{tag}.{}", listed.id), *listed) };
            let turned = cell(ui, &id, &d, plugin.get(i), false);
            if d.choices.is_empty() {
                let driven = automation_target(project, place, i);
                let mut picked = None;
                let _ = Menu::context(d.name, &turned.response).show(ui, |ui, _| picked = mixer::target_menu(ui, &id, driven.clone()));
                if let Some((command, params)) = picked {
                    app.exec(command, params);
                }
            }
            for (value, drag) in turned.steps {
                set_param(app, place, listed.id, value, drag);
            }
        }
    });
}

/// How a dial turns over a parameter's range: a range of many octaves (a frequency in Hz)
/// logarithmically, any other in a straight line. The dial turns from 0 to 1.
#[derive(Clone, Copy)]
struct Taper {
    min: f32,
    max: f32,
    /// The octaves of a logarithmic range; 0 for a straight one.
    octaves: f32,
}

impl Taper {
    fn of(d: &ParamDesc) -> Self {
        let octaves = if d.min > 0.0 && d.max / d.min >= 500.0 { (d.max / d.min).log2() } else { 0.0 };
        Taper { min: d.min, max: d.max, octaves }
    }

    /// How far round the dial `value` stands.
    fn turn(self, value: f32) -> f32 {
        if self.octaves > 0.0 { (value / self.min).log2() / self.octaves } else { (value - self.min) / (self.max - self.min).max(1e-9) }
    }

    /// The value the dial `turn` round stands for.
    fn value(self, turn: f32) -> f32 {
        if self.octaves > 0.0 { self.min * 2f32.powf(turn * self.octaves) } else { self.min + turn * (self.max - self.min) }
    }
}

/// A cell's edit this pass: its control's response, for the menu that hangs from it, and each value
/// it set, in the parameter's own units, with the undo merge key of its gesture.
struct Turned {
    response: Response,
    steps: Vec<(f32, Option<String>)>,
}

/// One parameter's cell, `id` naming its gesture: a dial over its range, its value under it, or
/// for a parameter with choices a button showing the chosen one that steps through them. `whole`
/// values show and step as whole numbers.
fn cell(ui: &mut Ui, id: &str, d: &ParamDesc, value: f32, whole: bool) -> Turned {
    if d.choices.is_empty() {
        let taper = Taper::of(d);
        let text = if whole || value.abs() >= 100.0 { format!("{value:.0}") } else { format!("{value:.2}") };
        let turn = Bind::given(f64::from(taper.turn(value))).reset(f64::from(taper.turn(d.default)));
        let edit = ParamCell::new(d.name, ParamControl::Dial(turn, 0.0..=1.0)).value_text(text).automation_key(id).show(ui);
        let steps = gesture::steps::<f64>(&edit.events, id).into_iter().map(|(turn, key)| (taper.value(turn as f32), key)).collect();
        Turned { response: edit.response, steps }
    } else {
        let choices: Vec<Label> = d.choices.iter().map(|choice| Label::from(*choice)).collect();
        let at = (if whole { value.round() } else { value }).max(0.0) as usize;
        let edit = ParamCell::new(d.name, ParamControl::Steps(Bind::given(at), &choices)).automation_key(id).show(ui);
        // A `Steps` edit reports the chosen index as a number.
        let steps = gesture::steps::<f64>(&edit.events, id).into_iter().map(|(at, key)| (at as f32, key)).collect();
        Turned { response: edit.response, steps }
    }
}

/// An instrument's channel settings: a disclosure that shows or hides them (what is set in there,
/// or the layer the channel is, beside it), and under it, while open, a cell per setting.
fn channel_settings(app: &mut LoopcraftApp, ui: &mut Ui, project: &Project, index: usize, tag: &str) {
    let Some(channel) = project.channels.get(index) else { return };
    let open = app.session.view.channel_settings;
    // What the bar says: the layer, if the channel is one, else what is in there.
    let layered: Vec<&str> = channel.settings.layer.iter().filter_map(|id| project.channels.iter().find(|c| c.id == *id)).map(|c| c.name.as_str()).collect();
    let summary = match (layered.is_empty(), open) {
        (false, _) => format!("Layer: {}", layered.join(", ")),
        (true, true) => "Hide".to_string(),
        (true, false) => "Polyphony, cut, arpeggio, echo, time, tuning".to_string(),
    };
    let _ = widgets::built_apart(|| Row::new().fill_width().align(RowAlign::Start)).show(ui, |ui, _| {
        let edit = Disclosure::new(Bind::given(open))
            .label("Channel settings")
            .automation_key(format!("{tag}.channel"))
            .tooltip("Channel settings: polyphony, cut groups, arpeggiator, echoes, timing, tuning and levels. Click to show or hide")
            .show(ui);
        if edit.events.committed().is_some() {
            app.exec("view.channelSettings", json!({}));
        }
        Text::new("Channel").role(TypeRole::Caption).shade(Shade::Muted).show(ui);
        Text::new(summary.clone()).elide(Elide::End).show(ui);
    });
    if !open {
        return;
    }
    let _ = Grid::of_columns(vec![ColumnWidth::Content; COLUMNS]).fit(GridFit::Fixed).cells(CellAlign::Top).show(ui, |ui, _| {
        for field in ChannelSettings::FIELDS {
            let id = format!("{tag}.channel.{}", field.desc.id);
            for (value, drag) in cell(ui, &id, &field.desc, (field.get)(&channel.settings), field.whole).steps {
                let mut params = json!({"channel": index, field.desc.id: value});
                if let Some(drag) = drag {
                    params["drag"] = json!(drag);
                }
                app.exec("channel.settings", params);
            }
        }
    });
}

<<<<<<< HEAD
/// An installed plugin's editor: what it is, whether it plays, and the button that shows its own
=======
/// The channel an Envelope Controller listens to, in a cell of its grid: a selector that shows
/// the channel's number in the rack and its name, and opens a scrolling menu of them all with
/// None (0) at the top; right-click has the menu of what drives it (`driven`), as a knob's has.
/// Returns the number picked.
fn channel_picker(app: &mut LoopcraftApp, ui: &mut Ui, cell: Rect, id: &str, d: &ParamDesc, project: &Project, value: f32, driven: Value) -> Option<f32> {
    let p = ui.painter().clone();
    let number = if value.is_finite() { value.round().max(0.0) as usize } else { 0 };
    let named = number.checked_sub(1).and_then(|row| project.channels.get(row)).map(|ch| format!("{number} {}", ch.name));
    let text = named.unwrap_or_else(|| "None".to_string());
    let selector = Rect::from_center_size(pos2(cell.center().x, cell.top() + 22.0), vec2(CELL.x - 8.0, 22.0));
    let resp = widgets::hit(
        app,
        ui,
        id,
        selector,
        Sense::click(),
        "Channel: click to choose the channel whose notes start the envelope (with Trigger set to Channel), right-click to automate or link a controller",
    );
    mixer::target_menu(app, ui, id, driven);
    widgets::access(app, ui, resp.id, |node| {
        node.set_label(d.name);
        node.set_value(text.as_str());
    });
    widgets::lcd(&p, selector, &text, 10.0, t::ACCENT(), Align2::LEFT_CENTER);
    // (`{id}.menu` is the right-click menu, as on a knob.)
    let (menu, mut picked) = (format!("{id}.list"), None);
    // A popup of its own: the right-click menu has the control's.
    egui::Popup::menu(&resp).id(egui::Id::new((id, "list"))).show(|ui| {
        // As tall as a mixer menu at most: a long rack scrolls, and only the rows in sight are
        // made, however long it is. None is the first row, then each channel by its number.
        let rows = 1 + project.channels.len().min(d.max as usize);
        ui.set_min_width(CELL.x * 2.0);
        // The keyboard goes along the whole list, not only the rows in sight: the row it is on
        // (known by the rows laid out last frame) and the row it is going to are kept here.
        let kept = egui::Id::new((id, "list", "keyboard"));
        let (laid, mut going): (Vec<(egui::Id, usize)>, Option<usize>) = ui.data(|d| d.get_temp(kept)).unwrap_or_default();
        let focused = ui.memory(|m| m.focused());
        let on = focused.and_then(|at| laid.iter().find(|(row, _)| *row == at)).map(|(_, number)| *number);
        let spacing = ui.spacing().item_spacing.y;
        egui::ScrollArea::vertical().max_height(320.0).show_rows(ui, widgets::MENU_ROW_H, rows, |ui, range| {
            let last = rows.saturating_sub(1);
            if let Some(on) = on {
                let page = range.len().saturating_sub(1).max(1);
                let keys = [Key::ArrowDown, Key::ArrowUp, Key::Home, Key::End, Key::PageDown, Key::PageUp];
                if let Some(key) = ui.input_mut(|i| keys.into_iter().find(|key| i.consume_key(Modifiers::NONE, *key))) {
                    going = Some(match key {
                        Key::ArrowDown => (on + 1).min(last),
                        Key::ArrowUp => on.saturating_sub(1),
                        Key::Home => 0,
                        Key::End => last,
                        Key::PageDown => (on + page).min(last),
                        _ => on.saturating_sub(page),
                    });
                    ui.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
                }
            }
            // The row it goes to is brought into sight, laid out yet or not, and takes it once it is.
            if let Some(to) = going {
                let top = ui.max_rect().top() + (to as f32 - range.start as f32) * (widgets::MENU_ROW_H + spacing);
                ui.scroll_to_rect(Rect::from_min_size(pos2(ui.max_rect().left(), top), vec2(1.0, widgets::MENU_ROW_H)), None);
                ui.ctx().request_repaint();
            }
            let mut laid = Vec::with_capacity(range.len());
            for number in range {
                let ch = number.checked_sub(1).and_then(|row| project.channels.get(row));
                let (item, label) = ch.map_or_else(|| ("none".to_string(), "None".to_string()), |ch| (format!("ch{number}"), format!("{number} {}", ch.name)));
                let row = ui.push_id(number, |ui| widgets::list_item(app, ui, &menu, &item, &label)).inner;
                if row.clicked() {
                    picked = Some(number as f32);
                }
                // In sight from top to bottom: a long name may run past the side, and it is the
                // row all the same.
                let clip = ui.clip_rect();
                if going == Some(number) && row.rect.top() >= clip.top() && row.rect.bottom() <= clip.bottom() {
                    row.request_focus();
                    going = None;
                }
                laid.push((row.id, number));
            }
            ui.data_mut(|d| d.insert_temp(kept, (laid, going)));
        });
    });
    p.text(pos2(cell.center().x, cell.top() + 48.0), Align2::CENTER_CENTER, d.name, font(10.0), t::TEXT());
    picked
}

/// One cell of a grid of parameters: a knob (for a stepped parameter, a selector) over its name
/// and value. Returns the new value while it is being changed. `whole` values show and step as
/// whole numbers; `driven` is what an automation clip of the parameter would drive, if it can
/// have one.
/// An installed plugin's window: what it is, whether it plays, and the button that shows its own
>>>>>>> c4fd5e6ee77b5313330cd9a9e65bea6f89b2d4f4
/// editor, where its knobs are.
fn installed(app: &mut LoopcraftApp, ui: &mut Ui, tag: &str, hosted: &Hosted) {
    let made = if hosted.vendor.is_empty() { hosted.format.label().to_string() } else { format!("{} · {}", hosted.vendor, hosted.format.label()) };
    // The copy the song plays, and what became of it.
    let hosts = app.session.with_renderer(|r| r.hosts());
    let handle = hosts.get(hosted.uid).and_then(|shared| shared.try_lock().ok().map(|plugin| plugin.handle())).filter(|handle| *handle != 0);
    let (status, open) = {
        let host = app.plugin_host.as_ref();
        let status = match (handle, hosts.failure(hosted.uid)) {
            (Some(handle), _) => host.and_then(|host| host.stopped(handle)).map_or_else(|| "Loaded".to_string(), |why| format!("Stopped after {why}")),
            (None, Some(why)) => why.to_string(),
            (None, None) => "Loading…".to_string(),
        };
        (status, handle.is_some_and(|handle| host.is_some_and(|host| host.editor_open(handle))))
    };
    let _ = widgets::built_apart(|| Stack::new().pad(Pad::Regular)).show(ui, |ui, _| {
        Text::new(hosted.name.clone()).role(TypeRole::Title).show(ui);
        Text::new(made.clone()).shade(Shade::Muted).show(ui);
        Text::new(status.clone()).shade(Shade::Muted).show(ui);
        let button = Button::new(if open { "Editor shown" } else { "Show editor" })
            .automation_key(format!("{tag}.editor"))
            .sizing(Sizing::FillWidth)
            .tooltip("Show the plugin's own editor, where its controls are")
            .show(ui);
        if button.clicked() {
            let shown = match (handle, app.plugin_host.as_mut()) {
                (Some(handle), Some(host)) => host.open_editor(handle, &hosted.name),
                (None, _) => Err(format!("{} is not loaded", hosted.name)),
                (_, None) => Err("this build of LoopCraft does not show plugin editors".to_string()),
            };
            if let Err(why) = shown {
                app.status = why;
            }
        }
    });
}

/// What the measuring effect in a slot of a mixer track measured, as it came with the frame's
/// [`loopcraft_engine::Snapshot`]. The first time there is nothing yet: it is asked for from the
/// next frame on, for as long as the effect's window is open: no hold of the renderer of its own,
/// and room for `room` numbers made here, once, not while the renderer is held.
pub(crate) fn heard<'a>(app: &'a mut LoopcraftApp, ui: &Ui, (insert, slot): (usize, usize), room: usize) -> Option<&'a [f32]> {
    match app.heard.spectra.iter().position(|(i, s, _)| (*i, *s) == (insert, slot)) {
        Some(found) => app.heard.spectra.get(found).map(|(.., measured)| &measured[..]),
        None => {
            app.heard.spectra.push((insert, slot, Vec::with_capacity(room)));
            ui.ctx().request_repaint();
            None
        }
    }
}

/// The loudness meter's and the tuner's display: a row of readings in a well, each a caption over
/// its value. The loudness meter shows how far the song's loudness is off its target; the tuner
/// the note, and under the row a needle for the cents it is off. A reading on its mark is in the
/// good tone, one off it in the accent, a true peak over full scale in the bad tone.
fn readings(app: &mut LoopcraftApp, ui: &mut Ui, at: (usize, usize), plugin: &Plugin) {
    let tuning = plugin.kind == PluginKind::Tuner;
    let count = if tuning { tuner::READINGS } else { loudness::READINGS };
    let read: Vec<f32> = heard(app, ui, at, count).filter(|read| read.len() == count).map_or_else(Vec::new, <[f32]>::to_vec);
    // Until the first readings come the cells show dashes, so the display keeps its size.
    let there = !read.is_empty();
    let value = |n: usize| read.get(n).copied().unwrap_or(0.0);
    let level = |n: usize| if !there || value(n) <= loudness::FLOOR { "–".to_string() } else { format!("{:.1}", value(n)) };
    let tint = |measured: bool, on: bool| match (measured, on) {
        (false, _) => Tone::Neutral,
        (true, true) => Tone::Good,
        (true, false) => Tone::Accent,
    };
    let (cells, needle, note, live) = if tuning {
        let (hz, cents) = (value(0), value(2));
        let sounding = hz > 0.0;
        let good = tint(sounding, cents.abs() < 5.0);
        let shown = |text: String| if sounding { text } else { "–".to_string() };
        let key = shown(crate::piano::key_name(value(1).clamp(0.0, 127.0) as u8));
        let cells = vec![("PITCH (Hz)", shown(format!("{hz:.1}")), Tone::Neutral), ("NOTE", key, good), ("CENTS", shown(format!("{cents:+.0}")), good)];
        (cells, sounding.then_some((cents, good)), None, sounding)
    } else {
        let off = value(2) - plugin.get(loudness::TARGET);
        let measured = there && value(2) > loudness::FLOOR;
        let good = tint(measured, off.abs() <= 1.0);
        let over = if there && value(3) > 0.0 { Tone::Bad } else { Tone::Neutral };
        let cells = vec![
            ("MOMENTARY", level(0), Tone::Neutral),
            ("SHORT-TERM", level(1), Tone::Neutral),
            ("INTEGRATED", level(2), good),
            ("TRUE PEAK (dB)", level(3), over),
        ];
        (cells, None, measured.then(|| (format!("{off:+.1} LU against the target"), good)), there && value(0) > loudness::FLOOR)
    };
    let _ = widgets::built_apart(|| Stack::new().surface(SurfaceKind::Well).pad(Pad::Control).fill_width()).show(ui, |ui, _| {
        let _ = widgets::built_apart(|| Row::new().fill_width().align(RowAlign::SpaceBetween)).show(ui, |ui, _| {
            for (name, text, tone) in &cells {
                let _ = Stack::new().gap(Gap::None).show(ui, |ui, _| {
                    Text::new(*name).role(TypeRole::Caption).shade(Shade::Muted).show(ui);
                    Text::new(text.clone()).role(TypeRole::Display).tone(*tone).show(ui);
                });
            }
        });
        if let Some((cents, tone)) = needle {
            tuning_needle(ui, cents, tone);
        }
        if let Some((text, tone)) = &note {
            Text::new(text.clone()).role(TypeRole::Caption).tone(*tone).show(ui);
        }
    });
    // The readings move for as long as there is sound: keep drawing until it has gone.
    if live {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
    }
}

/// The tuner's needle across the well: the middle is in tune, the ends half a semitone off; the
/// dot is in the good tone on the mark, else in the accent.
fn tuning_needle(ui: &mut Ui, cents: f32, tone: Tone) {
    let off = cents.clamp(-50.0, 50.0) / 50.0;
    let good = matches!(tone, Tone::Good);
    let _ = Picture::painter("Tuning", ThumbAspect::new(24, 1), move |cx, rect: Rect| {
        cx.with_draw(|draw| {
            let track = Rect::from_center_size(rect.center(), vec2(rect.width(), rect.height() / 3.0));
            draw.fill(&PaintShape::Rect(track, CornerRadius::ZERO), draw.role(|c| c.line.divider));
            draw.stroke(&PaintShape::Path(vec![rect.center_top(), rect.center_bottom()]), StrokeWidth::Thin, draw.role(|c| c.line.mark));
            // The dot stays whole inside the track at either end.
            let reach = (rect.width() - rect.height()) / 2.0;
            let dot = pos2(rect.center().x + off * reach, rect.center().y);
            draw.fill(&PaintShape::Circle(dot, rect.height() / 2.0), draw.role(|c| if good { c.status.good.fg } else { c.accent.solid }));
        });
    })
    .extent(PictureSize::Fill)
    .show(ui);
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::vec2;
    use loopcraft_dsp::AudioBuffer;
    use loopcraft_project::sampler;

    #[test]
    fn an_envelope_controllers_channel_is_picked_from_the_rack_by_name() {
        use crate::rig::Rig;
        let mut session = loopcraft_engine::Session::default();
        session.execute("mixer.addEffect", &json!({"insert": 1, "kind": "envelope-controller"})).unwrap();
        // A rack far longer than the window is tall, and than a thousand rows.
        let project = Arc::make_mut(&mut session.project);
        while project.channels.len() < 1005 {
            let at = project.channels.len();
            project.add_channel(loopcraft_project::Channel { name: format!("Extra {at}"), ..loopcraft_project::Channel::default() }).unwrap();
        }
        let mut rig = Rig::with(session, 1.0 / 60.0);
        rig.h.state_mut().open_plugin(PluginTarget::Effect(1, 0));
        rig.frames(3);
        let (picker, list) = ("plugin.Effect(1, 0).channel", "plugin.Effect(1, 0).channel.list");
        let set = |rig: &Rig| rig.app().session.project.mixer[1].effects[0].plugin.get(envelope_controller::CHANNEL);
        assert_eq!(set(&rig), 1.0);
        // None, then the channels of the rack by number and name: only the rows in sight are made.
        rig.click(picker);
        assert!(rig.has(&format!("{list}.none")) && rig.has(&format!("{list}.ch1")));
        let made = |rig: &Rig| rig.app().last_widgets.iter().filter(|(id, _)| id.starts_with(&format!("{list}."))).count();
        assert!(made(&rig) < 40, "{} rows made", made(&rig));
        assert!(!rig.has(&format!("{list}.ch1005")));
        // The list scrolls to the last, and back. (A row is picked in a frame after the click.)
        let over = rig.rect(&format!("{list}.ch3")).center();
        let pick = |rig: &mut Rig, item: &str, dy: f32| {
            if !rig.has(&format!("{list}.ch1")) && !rig.has(&format!("{list}.ch1000")) {
                rig.click(picker);
            }
            for _ in 0..200 {
                if rig.has(&format!("{list}.{item}")) {
                    break;
                }
                rig.send("ui.scroll", json!({"x": over.x, "y": over.y, "dy": dy}));
                rig.frames(2);
            }
            assert!(made(rig) < 40, "{} rows made", made(rig));
            rig.click(&format!("{list}.{item}"));
            rig.frames(3);
        };
        pick(&mut rig, "ch1005", -2000.0);
        assert_eq!(set(&rig), 1005.0);
        pick(&mut rig, "ch3", 2000.0);
        assert_eq!(set(&rig), 3.0);
        pick(&mut rig, "none", 2000.0);
        assert_eq!(set(&rig), 0.0);
        // Right-click has what every knob has: an automation clip of it, or a controller for it.
        let at = rig.rect(picker).center();
        rig.pick(at, &format!("{picker}.menu"), "createAutomationClip");
        let clips = &rig.app().session.project.automation;
        assert!(
            clips.iter().any(|clip| clip.target == loopcraft_project::Target::EffectParam { insert: 1, slot: 0, param: envelope_controller::CHANNEL }),
            "{}",
            rig.app().status
        );
    }

    #[test]
    fn an_envelope_controllers_channel_is_picked_from_the_whole_rack_with_the_keyboard() {
        use crate::rig::Rig;
        use egui_kittest::kittest::{NodeT, Queryable};
        let mut session = loopcraft_engine::Session::default();
        session.execute("mixer.addEffect", &json!({"insert": 1, "kind": "envelope-controller"})).unwrap();
        let project = Arc::make_mut(&mut session.project);
        // Channel 1003 has a name far wider than the window: its row runs past the side of the list.
        let long = format!("Extra 1002 {}", "with a very long name ".repeat(40));
        while project.channels.len() < 1005 {
            let at = project.channels.len();
            let name = if at == 1002 { long.clone() } else { format!("Extra {at}") };
            project.add_channel(loopcraft_project::Channel { name, ..loopcraft_project::Channel::default() }).unwrap();
        }
        let mut rig = Rig::with(session, 1.0 / 60.0);
        rig.h.state_mut().open_plugin(PluginTarget::Effect(1, 0));
        rig.frames(3);
        let set = |rig: &Rig| rig.app().session.project.mixer[1].effects[0].plugin.get(envelope_controller::CHANNEL);
        // (A key, and the frames the list takes to scroll to where it sends the keyboard.)
        let press = |rig: &mut Rig, key: Key| {
            rig.h.key_press_modifiers(Modifiers::NONE, key);
            rig.frames(40);
        };
        let focused = |rig: &Rig| {
            rig.h
                .query_by(|node| node.is_focused() && node.role() != egui::accesskit::Role::Window)
                .and_then(|node| node.accesskit_node().label())
                .unwrap_or_default()
        };
        // The selector opens its list with the keyboard on None.
        rig.h.get_by_label("Channel").focus();
        rig.frames(3);
        press(&mut rig, Key::Enter);
        assert_eq!(focused(&rig), "None");
        // Down goes along the rack, End to its last channel far out of sight, Up back from there,
        // Page Up a list's height up, and Home to None again.
        press(&mut rig, Key::ArrowDown);
        assert_eq!(focused(&rig), "1 Kick");
        press(&mut rig, Key::End);
        assert_eq!(focused(&rig), "1005 Extra 1004");
        press(&mut rig, Key::ArrowUp);
        assert_eq!(focused(&rig), "1004 Extra 1003");
        press(&mut rig, Key::PageUp);
        let paged = focused(&rig);
        let number: usize = paged.split(' ').next().and_then(|n| n.parse().ok()).unwrap_or(0);
        assert!((980..1004).contains(&number), "{paged}");
        press(&mut rig, Key::Home);
        assert_eq!(focused(&rig), "None");
        // Enter picks the row the keyboard is on.
        press(&mut rig, Key::End);
        press(&mut rig, Key::ArrowUp);
        press(&mut rig, Key::Enter);
        assert_eq!(set(&rig), 1004.0);
        // The row whose name runs past the side takes the keyboard too, and is picked.
        rig.h.get_by_label("Channel").focus();
        rig.frames(3);
        press(&mut rig, Key::Enter);
        press(&mut rig, Key::End);
        press(&mut rig, Key::ArrowUp);
        press(&mut rig, Key::ArrowUp);
        assert_eq!(focused(&rig), format!("1003 {long}"));
        let row = rig.rect("plugin.Effect(1, 0).channel.list.ch1003");
        assert!(row.width() > 1400.0, "wider than the window: {}", row.width());
        press(&mut rig, Key::Enter);
        assert_eq!(set(&rig), 1003.0);
    }

    #[test]
    fn a_window_follows_its_plugin_through_the_project_or_closes_with_it() {
        let mut s = loopcraft_engine::Session::default();
        // Runs a command and hands back the project as it was before.
        let run = |s: &mut loopcraft_engine::Session, id: &str, p: Value| {
            let then = s.project.clone();
            s.execute(id, &p).unwrap_or_else(|e| panic!("{id} {p}: {e}"));
            then
        };
        for kind in ["reverb", "delay"] {
            run(&mut s, "mixer.addEffect", json!({"insert": 2, "kind": kind}));
        }
        let (first, second) = (PluginTarget::Effect(2, 0), PluginTarget::Effect(2, 1));
        // A knob of its own turned: it is still the effect in that slot.
        let then = run(&mut s, "mixer.effect", json!({"insert": 2, "slot": 0, "param": "size", "value": 0.9}));
        assert_eq!(follow(&then, &s.project, first), Some(first));
        // Moved down its track, and back up by an undo.
        let then = run(&mut s, "mixer.moveEffect", json!({"insert": 2, "slot": 0, "to": 1}));
        assert_eq!((follow(&then, &s.project, first), follow(&then, &s.project, second)), (Some(second), Some(first)));
        let then = run(&mut s, "edit.undo", json!({}));
        assert_eq!(follow(&then, &s.project, second), Some(first));
        // Its track moves, and it with it.
        let then = run(&mut s, "mixer.moveInsert", json!({"insert": 2, "to": 4}));
        assert_eq!(follow(&then, &s.project, second), Some(PluginTarget::Effect(4, 1)));
        run(&mut s, "edit.undo", json!({}));
        // Another kind of effect takes its slot, or it is removed: its window closes, and the
        // window of the one after it moves up with that.
        let then = run(&mut s, "mixer.replaceEffect", json!({"insert": 2, "slot": 0, "kind": "chorus"}));
        assert_eq!((follow(&then, &s.project, first), follow(&then, &s.project, second)), (None, Some(second)));
        let then = run(&mut s, "mixer.removeEffect", json!({"insert": 2, "slot": 0}));
        assert_eq!((follow(&then, &s.project, first), follow(&then, &s.project, second)), (None, Some(first)));
        // A channel is known by its id wherever its row is, and its window closes when it goes.
        let clap = PluginTarget::Channel(2);
        let then = run(&mut s, "channel.move", json!({"channel": 1, "to": 3}));
        assert_eq!(follow(&then, &s.project, clap), Some(clap));
        let then = run(&mut s, "channel.remove", json!({"channel": 3}));
        assert_eq!(follow(&then, &s.project, clap), None);
    }

    #[test]
    fn an_impulse_response_that_cannot_be_played_is_reported_in_the_hint_bar() {
        let mut app = LoopcraftApp::new(loopcraft_engine::Session::default());
        app.exec("mixer.addEffect", json!({"insert": 1, "kind": "convolution"}));
        app.exec("mixer.effect", json!({"insert": 1, "slot": 0, "sample": "no/such/room.wav"}));
        assert!(app.status.contains("room.wav"), "a missing file: {}", app.status);
        app.session.add_sample("odd.wav", AudioBuffer { sample_rate: 1, channels: vec![vec![0.5; 10]] });
        app.exec("mixer.effect", json!({"insert": 1, "slot": 0, "sample": "odd.wav"}));
        assert!(app.status.contains("odd.wav") && app.status.contains("sample rate"), "a cached file it cannot play: {}", app.status);
        app.exec("mixer.effect", json!({"insert": 1, "slot": 0, "sample": ""}));
        assert!(app.status.is_empty(), "the synthesised space: {}", app.status);
    }

    #[test]
    fn a_meter_asks_for_its_readings_when_its_editor_opens_and_has_them_with_the_next_frame() {
        let mut session = loopcraft_engine::Session::default();
        session.view.browser = false;
        for kind in ["loudness", "tuner", "reverb"] {
            session.execute("mixer.addEffect", &json!({"insert": 0, "kind": kind})).unwrap();
        }
        // A second of the first channel's drum through the master.
        session.with_renderer(|r| {
            r.note_on(0, 60, 1.0);
            r.render(&mut vec![0.0; 2 * r.sample_rate() as usize]);
        });
        let mut h = egui_kittest::Harness::builder()
            .with_size(vec2(1400.0, 860.0))
            .build_eframe(|cc| LoopcraftApp::new(session).install(cc).expect("the app installs"));
        h.run_steps(3);
        assert!(h.state().heard.spectra.is_empty(), "nothing is asked for while no meter is shown");
        for slot in 0..3 {
            h.state_mut().open_plugin(PluginTarget::Effect(0, slot));
        }
        h.run_steps(3);
        // The reverb measures nothing and asks for nothing.
        let heard = &h.state().heard.spectra;
        assert_eq!(
            heard.iter().map(|(insert, slot, read)| (*insert, *slot, read.len())).collect::<Vec<_>>(),
            [(0, 0, loudness::READINGS), (0, 1, tuner::READINGS)]
        );
        assert!(heard[0].2[2] > -60.0 && heard[0].2[2] < 0.0 && heard[0].2[3] > -30.0, "the drum's loudness and peak: {:?}", heard[0].2);
        // Closed, they are no longer asked for.
        h.state_mut().plugin_windows.clear();
        h.run_steps(2);
        assert!(h.state().heard.spectra.is_empty());
    }

    #[test]
    fn the_samplers_region_and_loop_are_dragged_by_their_handles() {
        let mut session = loopcraft_engine::Session::default();
        session.add_sample("tone", AudioBuffer { sample_rate: 8000, channels: vec![(0..8000).map(|i| (i as f32 * 0.05).sin() * 0.5).collect()] });
        session.execute("channel.add", &json!({"kind": "sampler", "sample": "tone"})).unwrap();
        let (channel, id) = (session.channel, session.project.channels[session.channel].id);
        let mut rig = crate::rig::Rig::with(session, 1.0 / 60.0);
        rig.h.state_mut().open_plugin(PluginTarget::Channel(id));
        rig.frames(3);
        let grip = |name: &str| format!("plugin.Channel({channel}).wave.{name}");
        let get = |rig: &crate::rig::Rig, param: usize| rig.app().session.project.channels[channel].plugin.get(param);
        // No loop, no loop grips.
        assert!(rig.has(&grip("start")) && rig.has(&grip("end")), "the region's grips show");
        assert!(!rig.has(&grip("loopStart")) && !rig.has(&grip("loopEnd")), "no loop grips while the sampler does not loop");
        // The start dragged right moves right, as one undo step.
        let (start, end) = (rig.rect(&grip("start")).center(), rig.rect(&grip("end")).center());
        let (was, steps) = (get(&rig, sampler::START), rig.app().session.history().0.len());
        rig.drag(start, start + vec2((end.x - start.x) / 4.0, 0.0));
        assert!(get(&rig, sampler::START) > was, "the start moved right: {} from {was}", get(&rig, sampler::START));
        assert_eq!(rig.app().session.history().0.len(), steps + 1, "one drag is one undo step");
        // Looping, the loop's grips show; the end of the loop dragged left comes in.
        rig.run("channel.param", json!({"channel": channel, "param": "loop", "value": 1.0}));
        rig.frames(2);
        assert!(rig.has(&grip("loopStart")) && rig.has(&grip("loopEnd")), "the loop's grips show while it loops");
        let (loop_end, was) = (rig.rect(&grip("loopEnd")).center(), get(&rig, sampler::LOOP_END));
        rig.drag(loop_end, loop_end - vec2((end.x - start.x) / 2.0, 0.0));
        assert!(get(&rig, sampler::LOOP_END) < was, "the loop's end moved left: {} from {was}", get(&rig, sampler::LOOP_END));
    }

    #[test]
    fn knobs_fill_rows_of_six_unless_the_table_has_its_own_shape() {
        assert_eq!(grid(&[], 6, 8), [(0, 0), (1, 0), (2, 0), (3, 0), (4, 0), (5, 0), (0, 1), (1, 1)]);
        assert!(grid(&[], 6, 0).is_empty());
        // Whatever a shape leaves out goes on in rows of the usual length; one it has too much of is cut.
        assert_eq!(grid(&[2, 0], 3, 6), [(0, 0), (1, 0), (0, 1), (0, 2), (1, 2), (2, 2)]);
        assert_eq!(grid(&[4, 4], 6, 5), [(0, 0), (1, 0), (2, 0), (3, 0), (0, 1)]);
        for kind in PluginKind::ALL {
            let (shape, count) = (kind.rows(), kind.params().len());
            assert!(shape.is_empty() || shape.iter().sum::<usize>() == count, "{kind:?}: the rows cover the table");
            // Pages, where there are any, show every parameter once, and none has more rows than the tallest window has room for.
            let mut paged: Vec<usize> = kind.pages().iter().flat_map(|(_, on)| on.iter().copied()).collect();
            paged.sort_unstable();
            assert!(kind.pages().is_empty() || paged == (0..count).collect::<Vec<_>>(), "{kind:?}: the pages cover the table");
            assert!(kind.pages().iter().all(|(name, on)| !name.is_empty() && on.len() <= 3 * COLUMNS), "{kind:?}");
            let cells = grid(shape, COLUMNS, count);
            assert_eq!(cells.len(), count, "{kind:?}");
            if shape.is_empty() {
                assert!(cells.iter().enumerate().all(|(i, cell)| *cell == (i % COLUMNS, i / COLUMNS)), "{kind:?}");
            }
        }
        // The multiband compressor: a row per band, then the crossovers and the timing.
        let cells = grid(PluginKind::Multiband.rows(), COLUMNS, PluginKind::Multiband.params().len());
        assert_eq!((cells[8], cells[9], cells[12]), ((2, 2), (0, 3), (3, 3)));
    }
}
