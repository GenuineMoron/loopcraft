//! The playlist's marker lane, under the ruler while the song has markers: each time marker a
//! flag in the colour of what it does. Click a flag to jump there, drag it to move the marker (on
//! the grid; Alt: off it), double-click to rename it, right-click for what it does to song
//! playback (where a jump goes, and the line jumps wait for) or to delete it. Everything it does
//! is a command (`transport.seek`, `marker.set`, `marker.remove`, `playlist.quantizeJumps`). A
//! change of time signature is a flag of the tempo and signature lane while that shows.

use craft::behavior::EditEvent;
use craft::timeline::ui::{MarkerEdit, MarkerGestures, MarkerStrip};
use craft::timeline::{MarkerColor, MarkerId, SnapTargets};
use craft::ui::contract::{Props as _, Show as _, ShowContainer as _};
use craft::ui::display::Divider;
use craft::ui::menu::{Menu, MenuItem};
use craft::ui::runtime::env::Env;
use egui::Ui;
use loopcraft_project::perform::Quantize;
use loopcraft_project::{MarkerKind, Project};
use serde_json::json;

use crate::LoopcraftApp;
use crate::grid;

/// The keys of the marker menu's rows: `playlist.marker.menu.<item>`.
const MENU: &str = "playlist.marker.menu";
const HINT: &str = "Time marker: click to jump, drag to move (Alt: off the grid), double-click to rename, right-click for more";

/// The markers the lane shows: all but the changes of signature while the tempo lane shows them.
pub(crate) fn shown(project: &Project, tempo_lane: bool) -> Vec<usize> {
    project.markers.iter().enumerate().filter(|(_, m)| !(tempo_lane && m.kind == MarkerKind::Signature)).map(|(i, _)| i).collect()
}

/// Plain and sample flags share the signature lane's accent so their narrow tips stand out.
pub(crate) fn accent(ui: &Ui) -> [u8; 3] {
    let color = egui::Color32::from(craft::theme::Srgba::from(Env::of(ui).tokens.color.accent.solid));
    [color.r(), color.g(), color.b()]
}

/// The framework palette distinguishes the playback actions. Each also has a name.
pub(crate) fn color(kind: MarkerKind) -> MarkerColor {
    MarkerColor(match kind {
        MarkerKind::Plain => 0,
        MarkerKind::Loop => 5,
        MarkerKind::End => 6,
        MarkerKind::Signature => 7,
        MarkerKind::Jump => 4,
        MarkerKind::Pause => 15,
        MarkerKind::Stop => 14,
        MarkerKind::Record => 11,
        MarkerKind::Skip => 10,
    })
}

/// The marker lane the playlist places in its track stack: reads the time axis from the
/// `TimelineView` env and snaps to the song grid.
pub(crate) fn show(app: &mut LoopcraftApp, ui: &mut Ui, project: &Project, marks: &[usize], targets: &SnapTargets) {
    let plain = accent(ui);
    let markers: Vec<craft::timeline::Marker> = marks
        .iter()
        .filter_map(|&i| {
            let marker = project.markers.get(i)?;
            Some(craft::timeline::Marker {
                id: MarkerId(i as u64),
                start: grid::tick(marker.tick as f32),
                name: marker.name.clone(),
                color: color(marker.kind),
                custom: (marker.kind == MarkerKind::Plain).then_some(plain),
                ..craft::timeline::Marker::default()
            })
        })
        .collect();
    let out = MarkerStrip::new("Markers", &markers).gestures(MarkerGestures::Point).marker_keys("playlist").snap(targets).tooltip(HINT).show(ui);
    let at = |id: MarkerId| usize::try_from(id.0).ok().and_then(|i| Some((i, project.markers.get(i)?)));
    for edit in &out.edits {
        match edit {
            MarkerEdit::Pressed(id) => {
                if let Some((_, marker)) = at(*id) {
                    app.exec("transport.seek", json!({"tick": marker.tick}));
                }
            }
            MarkerEdit::Open(id) => {
                if let Some((i, marker)) = at(*id) {
                    let title = if marker.kind == MarkerKind::Signature { "Time signature" } else { "Rename marker" };
                    app.ask(title, &marker.name, "marker.set", json!({"marker": i}));
                }
            }
            MarkerEdit::Delete(id) => {
                if let Some((i, _)) = at(*id) {
                    app.exec("marker.remove", json!({"marker": i}));
                    return;
                }
            }
            _ => {}
        }
    }
    // The drag is applied once, on its release: a move re-sorts the markers, and the strip holds the marker by its
    // place among them until then. A press that never moved commits no span.
    if let Some(EditEvent::Commit { after, .. }) = &out.span
        && let Some((i, marker)) = at(after.id)
    {
        // Commit the position the strip previewed, even if Alt was released before the pointer.
        let tick = grid::app_tick(after.start).round().max(0.0) as u32;
        if tick != marker.tick {
            app.exec("marker.set", json!({"marker": i, "tick": tick}));
        }
    }
    // The strip holds the marker a right-click named for as long as the menu it opened stays open.
    if let Some((i, _)) = out.context_held.and_then(at) {
        menu(app, ui, &out.response, project, i);
    }
}

/// A marker's right-click menu (`playlist.marker.menu.<kind>`, `….delete`): what the marker does;
/// for a jump, the marker it goes to (`….jump.<marker>`, `….jump.start`), and the line every
/// jump waits for (`….quantize.<line>`).
fn menu(app: &mut LoopcraftApp, ui: &mut Ui, opener: &egui::Response, project: &Project, i: usize) {
    let Some(marker) = project.markers.get(i) else { return };
    Menu::context("Marker", opener).show(ui, |ui, _| {
        for (kind, label) in MarkerKind::ACTIONS {
            let id = json!(kind).as_str().unwrap_or_default().to_string();
            if kind == MarkerKind::Jump {
                Menu::submenu_row_keyed(ui, label, format!("{MENU}.{id}"), true, None, |ui, _| {
                    let jumps = |to: u32| marker.kind == MarkerKind::Jump && marker.to == to;
                    let targets = project.markers.iter().enumerate().filter(|(j, m)| *j != i && m.kind != MarkerKind::Signature);
                    for (item, name, to) in
                        std::iter::once(("start".to_string(), "The start of the song", 0)).chain(targets.map(|(j, m)| (j.to_string(), m.name.as_str(), m.tick)))
                    {
                        let row = MenuItem::new(name.to_owned()).radio_mark(jumps(to)).automation_key(format!("{MENU}.jump.{item}"));
                        if row.show(ui).ran {
                            app.exec("marker.set", json!({"marker": i, "kind": kind, "to": to}));
                        }
                    }
                });
                continue;
            }
            let row = MenuItem::new(label).radio_mark(marker.kind == kind).automation_key(format!("{MENU}.{id}"));
            if row.show(ui).ran {
                app.exec("marker.set", json!({"marker": i, "kind": kind}));
            }
        }
        Menu::submenu_row_keyed(ui, "Quantise jumps", format!("{MENU}.quantize"), true, None, |ui, _| {
            for line in Quantize::ALL {
                let value = json!(line);
                let key = format!("{MENU}.quantize.{}", value.as_str().unwrap_or_default());
                if MenuItem::new(line.label()).radio_mark(project.jumps == line).automation_key(key).show(ui).ran {
                    app.exec("playlist.quantizeJumps", json!({"value": value}));
                }
            }
        });
        Divider::horizontal().show(ui);
        if MenuItem::new("Delete").automation_key(format!("{MENU}.delete")).show(ui).ran {
            app.exec("marker.remove", json!({"marker": i}));
        }
    });
}
