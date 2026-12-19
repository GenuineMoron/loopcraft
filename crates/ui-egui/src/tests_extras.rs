//! The playlist's track heights by Alt+wheel, its marker lane and its groups of tracks; the
//! browser's favourites, tags, Back and Collapse all.

use egui::{pos2, vec2};
use loopcraft_engine::{Session, library};
use serde_json::json;

use crate::browser::model::Tab;
use crate::rig::{Rig, scratch_data};

/// A sixtieth of a second a frame: the notches of one request are one turn of the wheel.
const STEP: f32 = 1.0 / 60.0;

fn heights(rig: &Rig) -> Vec<f32> {
    rig.app().session.project.tracks.iter().map(|track| track.height).collect()
}

#[test]
fn alt_wheel_sets_a_tracks_height_one_undo_step_a_turn_and_a_short_track_keeps_one_line() {
    let mut rig = Rig::with(Session::default(), STEP);
    let name = rig.rect("playlist.track2.name").center();
    // Three notches up over the header: 18 points taller, one undo step.
    rig.send("ui.scroll", json!({"x": name.x, "y": name.y, "dy": 120.0, "alt": true}));
    assert_eq!(heights(&rig)[1..4], [48.0, 66.0, 48.0]);
    rig.run("edit.undo", json!({}));
    assert!(heights(&rig).iter().all(|h| *h == 48.0));
    // Over the grid too, and without Alt the wheel scrolls instead.
    let grid = rig.rect("playlist.grid");
    let row = pos2(grid.center().x, rig.rect("playlist.track0.name").center().y);
    rig.send("ui.scroll", json!({"x": row.x, "y": row.y, "dy": -40.0, "alt": true}));
    assert_eq!(heights(&rig)[0], 42.0);
    rig.send("ui.scroll", json!({"x": row.x, "y": row.y, "dy": -40.0}));
    assert_eq!(heights(&rig)[0], 42.0, "no Alt, no height");
    rig.send("ui.scroll", json!({"x": row.x, "y": row.y, "dy": 400.0}));
    // Alt+Shift: every track, to the height of the one under the pointer and a notch more; held to the least.
    rig.send("ui.scroll", json!({"x": name.x, "y": name.y, "dy": 40.0, "alt": true, "shift": true}));
    assert!(heights(&rig).iter().all(|h| *h == 54.0), "{:?}", heights(&rig));
    rig.run("playlist.trackHeight", json!({"height": 54.0}));
    let top = rig.rect("playlist.track0.name").center();
    rig.send("ui.scroll", json!({"x": top.x, "y": top.y, "dy": -40.0 * 10.0, "alt": true}));
    assert_eq!(heights(&rig)[0], 16.0);

    // The menu key opens the track's menu, whose heights are the named ones.
    rig.click("playlist.track1.more");
    rig.click("playlist.track1.menu.height");
    rig.click("playlist.track1.menu.large");
    assert_eq!(heights(&rig)[1], 80.0);
}

#[test]
fn a_marker_tab_jumps_the_playhead_and_drags_on_the_grid_in_one_undo_step() {
    let mut rig = Rig::with(Session::default(), STEP);
    assert!(!rig.has("playlist.marker.0"), "no markers, no lane");
    rig.run("marker.add", json!({"tick": 768, "name": "Verse"}));
    rig.click("transport.mode");
    // The lane lies between the ruler and the first track.
    let tab = rig.rect("playlist.marker.0");
    assert!(tab.top() >= rig.rect("playlist.ruler").bottom() - 0.5 && tab.bottom() <= rig.rect("playlist.track0.name").top() + 0.5);
    // A pointer click seeks; the control's node click is the flag's key activation, which opens it.
    rig.click_at(tab.center(), json!({}));
    assert_eq!(rig.app().transport.tick, 768.0);
    // Two beats and a little later: on the nearest beat of the grid.
    let beat = rig.app().playlist.px_per_tick() * 96.0;
    let from = tab.center();
    rig.drag(from, from + vec2(2.0 * beat + 3.0, 0.0));
    assert_eq!(rig.app().session.project.markers[0].tick, 960);
    rig.run("edit.undo", json!({}));
    assert_eq!(rig.app().session.project.markers[0].tick, 768, "the whole drag is one step");
    // A local playlist grid overrides the toolbar for markers as well as clips.
    rig.run("playlist.snap", json!({"snap": "bar"}));
    let from = rig.rect("playlist.marker.0").center();
    rig.drag(from, from + vec2(3.0 * beat, 0.0));
    assert_eq!(rig.app().session.project.markers[0].tick, 768 + rig.app().session.project.bar_ticks());
    // A right-click opens its menu.
    rig.pick(rig.rect("playlist.marker.0").center(), "playlist.marker.menu", "delete");
    assert!(rig.app().session.project.markers.is_empty());
}

#[test]
fn favourites_are_starred_from_a_menu_or_the_star_and_kept_for_a_new_start() {
    scratch_data();
    let mut rig = Rig::with(Session::default(), STEP);
    rig.h.state_mut().browser.tab = Tab::Plugins;
    rig.h.state_mut().browser.closed.extend(["generators", "presets"]);
    rig.frames(3);
    let reverb = rig.rect("browser.plugin.reverb").center();
    rig.pick(reverb, "browser.plugin.reverb.menu", "addToFavourites");
    // The star shows on the row under the pointer.
    let delay = rig.rect("browser.plugin.delay");
    rig.h.event(egui::Event::PointerMoved(delay.center()));
    rig.frames(3);
    let starred = |rig: &Rig| {
        let tree = rig.tree();
        tree.find_key("browser.plugin.delay.star").into_iter().find_map(|node| tree.toggled_of(node))
    };
    assert_eq!(starred(&rig), Some(craft::behavior::Mixed::Same(false)));
    rig.click("browser.plugin.delay.star");
    assert_eq!(starred(&rig), Some(craft::behavior::Mixed::Same(true)));
    assert_eq!(library::favorite_items(), ["browser.plugin.reverb", "browser.plugin.delay"]);
    drop(rig);

    // A new start reads them again, and the Favourites tab shows them.
    library::reload();
    let mut rig = Rig::with(Session::default(), STEP);
    rig.click("browser.tab.favorites");
    assert!(rig.has("browser.plugin.reverb") && rig.has("browser.plugin.delay") && !rig.has("browser.plugin.chorus"));
    // Its star takes one off again.
    rig.click("browser.plugin.delay.star");
    assert!(!rig.has("browser.plugin.delay") && rig.has("browser.plugin.reverb"));
}

#[test]
fn the_tags_key_narrows_the_tree_to_what_carries_the_tags_chosen() {
    scratch_data();
    let mut rig = Rig::with(Session::default(), STEP);
    rig.run("browser.tag", json!({"key": "browser.plugin.reverb", "tag": "Space"}));
    rig.run("browser.tag", json!({"key": "browser.plugin.pluck", "tag": "Keys"}));
    assert!(rig.has("browser.pattern0"));
    rig.click("browser.tags");
    rig.click("browser.tags.menu.space");
    assert!(rig.has("browser.plugin.reverb") && !rig.has("browser.plugin.pluck") && !rig.has("browser.pattern0") && !rig.has("browser.addFolder"));
    rig.click("browser.tags");
    rig.click("browser.tags.menu.keys");
    assert!(rig.has("browser.plugin.reverb") && rig.has("browser.plugin.pluck"));
    rig.click("browser.tags");
    rig.click("browser.tags.menu.clear");
    assert!(rig.has("browser.pattern0"));
    // A row's menu ticks a tag on it, from the tags there are.
    rig.pick(rig.rect("browser.pattern0").center(), "browser.pattern0.menu", "tags.keys");
    assert!(library::tags().get("browser.pattern0").is_some_and(|tags| tags == &["Keys"]));
}

#[test]
fn the_narrowest_browser_keeps_its_header_tools_clear_of_the_title_and_menu() {
    let mut rig = Rig::with(Session::default(), STEP);
    let divider = rig.rect("dock.browser").center();
    rig.drag(divider, pos2(0.0, divider.y));
    assert!(rig.rect("dock.browser").center().x < divider.x);

    let menu = rig.rect("panel.browser.menu");
    let title = rig.rect("panel.browser.tab");
    let tabs = rig.rect("browser.tabs");
    for key in ["browser.options", "browser.collapse", "browser.back"] {
        let tool = rig.rect(key);
        assert!(tool.is_positive() && tool.bottom() <= tabs.top(), "{key} outside the header at {tool:?}");
        assert!(!tool.intersects(menu) && !tool.intersects(title), "{key} at {tool:?}, menu at {menu:?}, title at {title:?}");
    }

    // The file manager action stays in reach even to the right of the search field.
    for key in ["browser.tags", "browser.search", "browser.find", "browser.reveal"] {
        let button = rig.rect(key);
        assert!(button.is_positive() && tabs.left() <= button.left() && button.right() <= tabs.right(), "{key} at {button:?} outside {tabs:?}");
    }

    // A hit at the button's center must reach Back even with the dock's drag handle beside it.
    rig.click("browser.channel0");
    rig.click("browser.channel1");
    rig.click_at(rig.rect("browser.back").center(), json!({}));
    assert_eq!(rig.app().browser.cursor.as_deref(), Some("browser.channel0"));
}

#[test]
fn back_returns_to_the_row_selected_before_and_collapse_all_closes_every_folder() {
    let mut rig = Rig::with(Session::default(), STEP);
    let selected = |rig: &Rig| rig.app().browser.cursor.clone();
    rig.click("browser.back");
    assert_eq!(selected(&rig), None, "nothing to go back to");
    rig.click("browser.channel0");
    rig.click("browser.channel2");
    rig.click("browser.channel1");
    assert_eq!(selected(&rig).as_deref(), Some("browser.channel1"));
    rig.click("browser.back");
    assert_eq!(selected(&rig).as_deref(), Some("browser.channel2"));
    rig.click("browser.back");
    assert_eq!(selected(&rig).as_deref(), Some("browser.channel0"));

    rig.click("browser.collapse");
    let folders = rig.keys("browser.folder.");
    // Each folder row and its disclosure, which the framework keys `<row>.toggle` (L-177: readers take framework keys).
    assert_eq!(
        folders,
        [
            "browser.folder.project",
            "browser.folder.project.toggle",
            "browser.folder.plugins",
            "browser.folder.plugins.toggle",
            "browser.folder.files",
            "browser.folder.files.toggle"
        ]
    );
    assert!(!rig.has("browser.channel0"));
    // The options menu shows a tab, and lists what the keys do.
    rig.click("browser.options");
    rig.click("browser.options.menu.plugins");
    assert_eq!(rig.app().browser.tab, Tab::Plugins);
}

#[test]
fn tracks_grouped_from_their_menu_fold_under_a_header_row_that_mutes_and_ungroups_them() {
    let mut rig = Rig::with(Session::default(), STEP);
    rig.run("channel.step", json!({"channel": 0, "step": 0}));
    rig.run("playlist.addClip", json!({"track": 2, "start": 0}));
    rig.frames(2);
    let below = rig.rect("playlist.track3.name");
    rig.pick(rig.rect("playlist.track1.name").center(), "playlist.track1.menu", "group");
    rig.pick(rig.rect("playlist.track2.name").center(), "playlist.track2.menu", "groupBelow");
    let project = |rig: &Rig| rig.app().session.project.clone();
    assert_eq!(project(&rig).tracks[..5].iter().map(|t| t.group).collect::<Vec<_>>(), [0, 1, 1, 1, 0]);
    rig.frames(2);
    // The header row sits above the group's first track, and pushes the tracks down by its height.
    let row = rig.rect("playlist.group1.name");
    assert!(row.bottom() <= rig.rect("playlist.track1.name").top() + 0.5 && row.top() >= rig.rect("playlist.track0.name").bottom() - 0.5);
    let pushed = rig.rect("playlist.track3.name");
    assert!(pushed.top() > below.top(), "the header row pushes the tracks below it down: {pushed:?} {below:?}");

    // Folded, its tracks and their clips go out of sight, and the track below comes up under the row.
    let before = rig.rect("playlist.track4.name");
    rig.click("playlist.group1.fold");
    assert!(project(&rig).track_groups[0].folded);
    rig.frames(2);
    assert!(!rig.has("playlist.track1.name") && !rig.has("playlist.track3.name") && !rig.has("playlist.clip.0"));
    let (row, next) = (rig.rect("playlist.group1.name"), rig.rect("playlist.track4.name"));
    assert!(next.top() >= row.bottom() - 0.5 && next.top() < before.top(), "{next:?} comes up under {row:?}");
    rig.click("playlist.group1.mute");
    assert!(project(&rig).track_groups[0].muted && !project(&rig).track_audible(2));
    rig.click("playlist.group1.fold");
    rig.frames(2);
    assert!(rig.has("playlist.track2.name") && rig.has("playlist.clip.0"));
    rig.pick(rig.rect("playlist.group1.name").center(), "playlist.group1.menu", "ungroup");
    assert!(project(&rig).track_groups.is_empty() && project(&rig).track_audible(2));
}

#[test]
fn a_folded_groups_tracks_stay_hidden_above_the_header_row_of_the_group_after_it() {
    let mut rig = Rig::with(Session::default(), STEP);
    rig.run("channel.step", json!({"channel": 0, "step": 0}));
    rig.run("playlist.addClip", json!({"track": 2, "start": 0}));
    rig.run("playlist.groupTracks", json!({"from": 1, "to": 2}));
    rig.run("playlist.groupTracks", json!({"from": 3, "to": 4}));
    rig.frames(2);
    // A track ends where its own height does: the next group's header row is not part of it.
    let (clip, second) = (rig.rect("playlist.clip.0"), rig.rect("playlist.group2.name"));
    assert!(clip.bottom() <= second.top(), "{clip:?} runs into {second:?}");
    rig.click("playlist.group1.fold");
    rig.frames(2);
    assert!(!rig.has("playlist.clip.0") && !rig.has("playlist.track2.name"));
    // The next group's header row comes up right under the folded one: no row of the folded group between them.
    let (first, after) = (rig.rect("playlist.group1.name"), rig.rect("playlist.group2.name"));
    assert!(after.top() >= first.bottom() - 0.5 && after.top() < second.top(), "{first:?} {after:?}");
    assert!(!rig.has("playlist.track1.name"));
}

#[test]
fn a_folded_groups_clips_are_out_of_reach_of_the_selection_and_of_what_is_put_down() {
    let mut rig = Rig::with(Session::default(), STEP);
    rig.run("channel.step", json!({"channel": 0, "step": 0}));
    rig.run("playlist.addClip", json!({"track": 1, "start": 0}));
    rig.run("playlist.groupTracks", json!({"from": 1, "to": 2}));
    rig.frames(2);
    // A selected clip leaves the selection as its group folds, so Delete cannot reach it.
    rig.h.state_mut().playlist.selected = vec![0];
    rig.run("playlist.trackGroup", json!({"group": 1, "folded": true}));
    rig.frames(2);
    assert!(rig.app().playlist.selected.is_empty());
    // A click on the folded group's overview puts nothing down, on it or on a track beside it; one
    // on a lane in sight does.
    let (grid, header, lane) = (rig.rect("playlist.grid"), rig.rect("playlist.group1.name"), rig.rect("playlist.track3.name"));
    let clips = |rig: &Rig| rig.app().session.project.clips.iter().map(|c| c.track).collect::<Vec<_>>();
    rig.click_at(pos2(grid.left() + 200.0, header.center().y), json!({}));
    assert_eq!(clips(&rig), [1]);
    rig.click_at(pos2(grid.left() + 200.0, lane.center().y), json!({}));
    assert_eq!(clips(&rig), [1, 3]);
    // Ctrl+A over the grid selects only the clips in sight.
    rig.h.event(egui::Event::PointerMoved(pos2(grid.left() + 400.0, lane.center().y)));
    rig.frames(2);
    rig.h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    rig.frames(2);
    assert_eq!(rig.app().playlist.selected, [1]);
}
