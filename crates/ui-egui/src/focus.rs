//! The keyboard on the painted controls, and what assistive technology is told about them.
//!
//! Every control registered through [`crate::widgets::hit`] can take egui's keyboard focus, and
//! egui does the walking: Tab and Shift+Tab go through the controls in the order they are
//! registered (which is panel by panel, in reading order), the arrow keys go to the nearest
//! control in their direction (along a row of steps, down a list, across the pads), Space and
//! Enter press the focused control, Escape lets go of it (and, when the control is in a tool
//! window, closes that window; in a docked panel it does nothing else). This module adds what egui
//! has no word for:
//!
//! - **the ring** around the focused control, in the theme's `FOCUS` colour;
//! - **panels**: Ctrl+F6 and Ctrl+Shift+F6 (F6 and Shift+F6 too, for a user who has taken F6 off
//!   the channel rack) put the focus on the first control of the next or previous panel;
//! - **sliders**: on a focused knob or fader the arrows turn it instead ([`Nudge`]): a step a
//!   press, a tenth of one with Shift, ten with Ctrl; Home and End go to the ends, Delete to the
//!   default;
//! - **menus**: Shift+F10 opens the focused control's right-click menu, and a menu or a tool
//!   window opened from the keyboard takes the focus, which goes back to what opened it when it
//!   closes; Tab with nothing focused goes back to the control the keyboard was last on.
//!
//! **The rule for keys.** A control that has the focus keeps only the bare keys it answers to
//! itself: Space and Enter press it, Tab and the arrows move from it or adjust it, Home, End and
//! Delete set it, Escape lets it go. Every other shortcut runs as always and the typing keyboard
//! plays on, since a letter is never a control's: one stray Tab must not silence the transport.
//! A text field that is typed in keeps everything but the shortcuts with Ctrl. Escape (or a click
//! anywhere else) lets go of the focus and gives Space and the rest back.
//!
//! What a screen reader hears is written into egui's AccessKit tree by `hit` ([`describe`]) and
//! refined by the helpers and call sites that know more ([`crate::widgets::access`]). All of it
//! runs only while assistive technology is listening: egui builds no tree otherwise.

use egui::accesskit::{self, Action, ActionData, Role};
use egui::{Event, Id, Key, Modifiers, Rect, Response, Ui};

use crate::LoopcraftApp;
use crate::theme as t;

/// What one press of an arrow key is worth on a focused slider, as the pixels of a drag.
const STEP: f32 = 2.0;
/// The drag that takes a slider from one end to the other: an arrow press is a hundredth of it.
const TRAVEL: f32 = 200.0;

/// What the keyboard, or assistive technology, asks of a slider.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Nudge {
    /// Moved as by a drag of so many pixels, up being positive.
    By(f32),
    Min,
    Max,
    Default,
    /// Set to this much of its travel, 0 to 1.
    To(f32),
}

impl Nudge {
    /// Where it puts a slider that stands at `at` of its travel (0 to 1) and rests at `default`.
    pub fn of(self, at: f32, default: f32) -> f32 {
        let to = match self {
            Nudge::By(pixels) => at + pixels / TRAVEL,
            Nudge::Min => 0.0,
            Nudge::Max => 1.0,
            Nudge::Default => default,
            Nudge::To(to) => to,
        };
        if to.is_finite() { to.clamp(0.0, 1.0) } else { at }
    }

    /// For a value that is dragged by the pixel (a tempo): the pixels asked for, if it is a step.
    pub fn pixels(self) -> Option<f32> {
        if let Nudge::By(pixels) = self { Some(pixels) } else { None }
    }
}

/// A tool window or an open menu, and the control that had the keyboard when it opened.
struct Scope {
    id: Id,
    opener: Option<Id>,
    seen: bool,
}

#[derive(Default)]
pub struct Focus {
    /// Assistive technology is listening this frame: egui builds its tree, and the controls
    /// describe themselves ([`crate::widgets::access`]). Nothing of that runs otherwise.
    pub heard: bool,
    /// The control that had the keyboard when the frame began, and whether it has only just got it.
    at: Option<Id>,
    arrived: bool,
    /// The control it was last on: Tab with nothing focused goes back there.
    last: Option<Id>,
    /// What this frame's keys (or assistive technology) ask of which slider.
    nudge: Option<(accesskit::NodeId, Nudge)>,
    /// Panels begun so far this frame, how many the last frame had, and the one the focus is in.
    panels: usize,
    panels_last: usize,
    panel_at: Option<usize>,
    /// The panel whose first control is to take the focus, and whether that panel is being laid out.
    enter: Option<usize>,
    entering: bool,
    /// The tool window being laid out, and the one the focused control was in last frame (`None`
    /// inside: a docked panel); unset while the keyboard is on no painted control.
    window: Option<Id>,
    home: Option<Option<Id>>,
    /// A menu opened from the keyboard: its first entry takes the focus.
    menu: bool,
    scopes: Vec<Scope>,
    /// The opener of a window or menu that closed last frame.
    restore: Option<Id>,
    /// The control the keyboard is to go back to: that opener, or where it last was. Asked of
    /// egui as assistive technology asks ([`Focus::wanted`]).
    want: Option<Id>,
    /// Where the ring goes: the focused control's layer, clip and rect.
    ring: Option<(egui::LayerId, Rect, Rect)>,
}

fn popup() -> Id {
    Id::new("focus.popup")
}

/// What the events of a frame ask of a slider: the keys of the one that has the keyboard, or a
/// request from assistive technology, which names its own.
fn asked(input: &egui::InputState, at: Option<Id>) -> Option<(accesskit::NodeId, Nudge)> {
    let (mut by, mut set) = (0.0, None);
    for event in &input.events {
        match event {
            Event::Key { key, pressed: true, modifiers, .. } if at.is_some() && !modifiers.alt => {
                let step = STEP
                    * if modifiers.shift {
                        0.1
                    } else if modifiers.command {
                        10.0
                    } else {
                        1.0
                    };
                match key {
                    Key::ArrowUp | Key::ArrowRight => by += step,
                    Key::ArrowDown | Key::ArrowLeft => by -= step,
                    Key::Home => set = Some(Nudge::Min),
                    Key::End => set = Some(Nudge::Max),
                    Key::Delete => set = Some(Nudge::Default),
                    _ => {}
                }
            }
            Event::AccessKitActionRequest(request) => {
                let nudge = match (&request.action, &request.data) {
                    (Action::Increment, _) => Nudge::By(STEP),
                    (Action::Decrement, _) => Nudge::By(-STEP),
                    // Sliders tell their place in hundredths ([`slider`]).
                    (Action::SetValue, Some(ActionData::NumericValue(value))) => Nudge::To(*value as f32 / 100.0),
                    _ => continue,
                };
                return Some((request.target_node, nudge));
            }
            _ => {}
        }
    }
    Some((at?.accesskit_id(), set.or((by != 0.0).then_some(Nudge::By(by)))?))
}

impl Focus {
    /// Start of a frame: where the keyboard is, and what its keys ask.
    pub fn begin(&mut self, ctx: &egui::Context) {
        self.heard = ctx.accesskit_node_builder(egui::accesskit_root_id(), |_| ()).is_some();
        let at = ctx.memory(|m| m.focused());
        // What a closed window or menu left the keyboard on went with it: back to what opened it.
        // (When the keyboard is somewhere that is still there, it stays.)
        self.want = self.restore.take().filter(|_| at.is_none());
        // Tab with nothing focused: back to where the keyboard last was, if that is still there.
        let tab = at.is_none() && ctx.input(|i| i.key_pressed(Key::Tab) && !i.modifiers.command && !i.modifiers.alt);
        if let Some(last) = self.last.filter(|last| tab && ctx.read_response(*last).is_some()) {
            // The Tab that asked is answered: it does not also go to the first control there is.
            ctx.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
            self.want = Some(last);
        }
        // Escape lets go of a control in a docked panel, and that is all it does: it is not also
        // the Escape that closes the tool window in front. (In such a window it closes it.)
        if self.home.take() == Some(None) && self.at.is_some() && at.is_none() {
            ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        }
        self.arrived = at != self.at;
        self.at = at;
        self.last = at.or(self.last);
        self.nudge = ctx.input(|i| asked(i, at));
        self.panels_last = std::mem::take(&mut self.panels);
        self.entering = false;
        for scope in &mut self.scopes {
            scope.seen = false;
        }
    }

    /// A panel begins: the toolbar, the browser, a docked or floating editor. The controls
    /// registered until the next one are its controls, in reading order.
    pub fn panel(&mut self) {
        self.panels += 1;
        self.window = None;
        // A panel with nothing to focus hands the request on to the next.
        self.entering |= self.enter.take_if(|panel| *panel == self.panels).is_some();
    }

    /// A tool window is shown (call before its controls): a panel that, opened while a control had
    /// the keyboard, takes the focus, and gives it back to that control when it closes.
    pub fn window(&mut self, id: Id) {
        self.panel();
        self.window = Some(id);
        self.entering |= self.scope(id, self.at) && self.at.is_some();
    }

    /// Notes that the window or menu `id` is open; one that has just opened (then the answer is
    /// yes) was opened from the control `from`, if the keyboard was on one.
    fn scope(&mut self, id: Id, from: Option<Id>) -> bool {
        if let Some(scope) = self.scopes.iter_mut().find(|scope| scope.id == id) {
            scope.seen = true;
            return false;
        }
        // What a menu entry opens was opened by what opened the menu: the entry itself is gone.
        let opener = self.scopes.iter().find(|scope| scope.id == popup()).map_or(from, |menu| menu.opener);
        self.scopes.push(Scope { id, opener, seen: true });
        true
    }

    /// A question or a prompt is shown: when it is answered the keyboard goes back to where it was.
    pub fn dialog(&mut self, id: Id) {
        self.scope(id, self.at);
    }

    /// Called by [`crate::widgets::hit`] for every painted control.
    pub fn control(&mut self, ui: &Ui, resp: &Response) {
        if self.entering && resp.sense.is_focusable() {
            self.entering = false;
            resp.request_focus();
        }
        if self.at == Some(resp.id) {
            self.panel_at = Some(self.panels);
            self.home = Some(self.window);
            self.ring = Some((resp.layer_id, ui.clip_rect(), resp.rect));
            if self.arrived {
                ui.scroll_to_rect(resp.rect, None);
            }
        }
    }

    /// The request that puts the keyboard where [`Focus::begin`] or [`Focus::end`] want it, for the
    /// next frame's input. It is the request assistive technology makes, which egui grants only to
    /// a control that is there: asking for one that has gone is nothing, where focusing it by hand
    /// would name a missing node to the screen reader.
    pub fn wanted(&mut self) -> Option<Event> {
        let target_node = self.want.take()?.accesskit_id();
        Some(Event::AccessKitActionRequest(accesskit::ActionRequest { action: Action::Focus, target_node, target_tree: accesskit::TreeId::ROOT, data: None }))
    }

    /// Whether a menu was just opened from the keyboard and waits for its first entry: asked by
    /// the entry, which then takes the focus.
    pub fn enters_menu(&mut self) -> bool {
        std::mem::take(&mut self.menu)
    }

    /// What is asked of the slider behind `resp` this frame. While it has the keyboard the arrows
    /// are its own: they do not move the focus.
    pub fn nudge(&self, ui: &Ui, resp: &Response) -> Option<Nudge> {
        if self.at == Some(resp.id) {
            let arrows = egui::EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() };
            ui.memory_mut(|m| m.set_focus_lock_filter(resp.id, arrows));
        }
        self.nudge.filter(|(node, _)| *node == resp.id.accesskit_id()).map(|(_, nudge)| nudge)
    }

    /// Puts the focus on the first control of the next panel (the previous one, going `back`).
    fn cycle(&mut self, ctx: &egui::Context, back: bool) {
        let count = self.panels_last.max(1);
        // Panels count from one. From nowhere, the first press lands on the first (or the last).
        let from = self.panel_at.unwrap_or(if back { 1 } else { count });
        self.enter = Some(if back { (from + count - 2) % count + 1 } else { from % count + 1 });
        ctx.request_repaint();
    }

    /// End of a frame: the ring, and the windows and menus that opened or closed in it.
    pub fn end(&mut self, ctx: &egui::Context) {
        let now = ctx.memory(|m| m.focused());
        if egui::Popup::is_any_open(ctx) {
            // A click with the mouse took the keyboard off whatever had it: a menu that opens
            // with the keyboard still on a control was opened from there, by a key.
            if self.scope(popup(), now) && now.is_some() {
                self.menu = true;
                ctx.request_repaint();
            }
        } else {
            self.menu = false;
        }
        // Of the ones that closed, the outermost opened first.
        let mut closed = None;
        self.scopes.retain(|scope| {
            if !scope.seen {
                closed = closed.or(Some(scope.opener));
            }
            scope.seen
        });
        if let Some(opener) = closed.flatten() {
            self.restore = Some(opener);
            ctx.request_repaint();
        }
        // The ring is drawn, and a slider takes the arrows, from the frame after the focus came.
        if now != self.at {
            ctx.request_repaint();
        }
        // A request for a panel that was not there is not kept for one that opens later.
        self.enter = None;
        if let Some((layer, clip, rect)) = self.ring.take() {
            let p = ctx.layer_painter(layer).with_clip_rect(clip.expand(4.0));
            let ring = rect.expand(2.0);
            // A dark seam under the ring keeps it in sight on a control of its own colour.
            p.rect_stroke(ring, 4.0, egui::Stroke::new(4.0, egui::Color32::from_black_alpha(150)), egui::StrokeKind::Middle);
            p.rect_stroke(ring, 4.0, egui::Stroke::new(2.0, t::FOCUS()), egui::StrokeKind::Middle);
        }
    }
}

/// The keys of the focus that are no control's own. Runs after the shortcuts, so F6 alone is the
/// focus's only when no command has it.
pub fn keys(app: &mut LoopcraftApp, ctx: &egui::Context) {
    if !ctx.input(|i| i.key_pressed(Key::F6) || i.key_pressed(Key::F10)) {
        return;
    }
    let pressed = |modifiers: Modifiers, key: Key| ctx.input_mut(|i| i.consume_key(modifiers, key));
    // Shift first: a pattern without it matches a press with it.
    if pressed(Modifiers::COMMAND | Modifiers::SHIFT, Key::F6) || pressed(Modifiers::SHIFT, Key::F6) {
        app.focus.cycle(ctx, true);
    } else if pressed(Modifiers::COMMAND, Key::F6) || pressed(Modifiers::NONE, Key::F6) {
        app.focus.cycle(ctx, false);
    }
    // The menu a right click would open, on the focused control.
    if let Some(at) = app.focus.at.and_then(|at| ctx.read_response(at)).filter(|_| pressed(Modifiers::SHIFT, Key::F10)) {
        let pos = at.rect.center();
        let button = |pressed| Event::PointerButton { pos, button: egui::PointerButton::Secondary, pressed, modifiers: Modifiers::NONE };
        app.synthetic.extend([Event::PointerMoved(pos), button(true), button(false)]);
        ctx.request_repaint();
    }
}

/// Whether a shortcut runs while a control has the keyboard (see the module's rule): any but the
/// bare keys a focused control answers to itself, which press it, move from it and adjust it.
/// Letters are never among those, so the typing keyboard plays on.
pub fn passes(shortcut: &egui::KeyboardShortcut) -> bool {
    use egui::Key as K;
    let own = matches!(
        shortcut.logical_key,
        K::Space | K::Enter | K::Tab | K::Escape | K::ArrowUp | K::ArrowDown | K::ArrowLeft | K::ArrowRight | K::Home | K::End | K::Delete
    );
    shortcut.modifiers.command || shortcut.modifiers.alt || !own
}

/// The name a hint leads with, and the shortcut it ends on: `Play (Space)` is Play and Space,
/// `Tempo: drag up or down` is Tempo.
fn name_of(hint: &str) -> (&str, Option<&str>) {
    let end = hint.find([':', '.', ',', ';', '(']).unwrap_or(hint.len());
    let (name, rest) = hint.split_at(end);
    (name.trim(), rest.strip_prefix('(').and_then(|keys| keys.strip_suffix(')')).filter(|keys| !keys.contains(' ')))
}

/// What assistive technology is told of a painted control from what `hit` is given: a button (a
/// handle, when it can only be dragged) named by its hint, or by its automation id when it has none.
pub fn describe(node: &mut accesskit::Node, id: &str, hint: &str, sense: egui::Sense) {
    let (name, keys) = name_of(hint);
    node.set_role(match (sense.senses_click(), sense.senses_drag()) {
        (true, _) => Role::Button,
        (false, true) => Role::Splitter,
        (false, false) => Role::Label,
    });
    if name.is_empty() {
        node.set_label(id.replace('.', " "));
    } else {
        node.set_label(name);
    }
    if hint.len() > name.len() {
        node.set_description(hint);
    }
    if let Some(keys) = keys {
        node.set_keyboard_shortcut(keys);
    }
}

/// A slider that stands at `at` of its travel (0 to 1), told in hundredths; `reading` is its value
/// in its own units (`-6.0 dB`), when the caller has it.
pub fn slider(node: &mut accesskit::Node, at: f32, reading: Option<String>) {
    node.set_role(Role::Slider);
    node.set_min_numeric_value(0.0);
    node.set_max_numeric_value(100.0);
    node.set_numeric_value_step(f64::from(100.0 * STEP / TRAVEL));
    node.set_numeric_value(f64::from(100.0 * at.clamp(0.0, 1.0)));
    for action in [Action::Increment, Action::Decrement, Action::SetValue] {
        node.add_action(action);
    }
    if let Some(reading) = reading {
        node.set_value(reading);
    }
}

/// Something drawn on a canvas that is no control of its own (a note, a clip), told as an item of
/// a list under `id`: assistive technology can read what and where it is, not press it. `told`
/// gives its name and whether it is selected, and runs only while a screen reader is listening.
pub fn item(app: &LoopcraftApp, ui: &Ui, id: Id, rect: Rect, told: impl FnOnce() -> (String, bool)) {
    crate::widgets::access(app, ui, id, |node| {
        let (name, selected) = told();
        node.set_role(Role::ListItem);
        node.set_bounds(accesskit::Rect { x0: rect.min.x.into(), y0: rect.min.y.into(), x1: rect.max.x.into(), y1: rect.max.y.into() });
        node.set_label(name);
        node.set_selected(selected);
    });
}

/// Where `tick` is and how long `len` ticks are, in the words of the grid: `bar 2 step 5, 2 steps`.
pub fn place(tick: u32, len: u32, bar: u32) -> String {
    let (bar, step) = (bar.max(1), loopcraft_project::STEP);
    let long = match len {
        len if len % bar == 0 => format!("{} bars", len / bar),
        len if len % step == 0 => format!("{} steps", len / step),
        len => format!("{len} ticks"),
    };
    format!("bar {} step {}, {long}", tick / bar + 1, tick % bar / step + 1)
}

#[cfg(test)]
mod tests {
    use egui::accesskit::{ActionRequest, Toggled};
    use egui_kittest::kittest::{NodeT, Queryable};
    use loopcraft_engine::{Session, prefs};
    use loopcraft_project::STEP as TICKS;
    use serde_json::json;

    use super::*;
    use crate::rig::Rig;

    fn rig() -> Rig {
        Rig::with(Session::default(), 1.0 / 60.0)
    }

    /// Presses and lets go of a key, and runs the frames what it starts takes.
    fn press(rig: &mut Rig, modifiers: Modifiers, key: Key) {
        rig.h.key_press_modifiers(modifiers, key);
        rig.frames(8);
    }

    /// Puts the keyboard on a control the way a screen reader does.
    fn focus(rig: &mut Rig, role: Role, label: &str) {
        rig.h.get_by_role_and_label(role, label).focus();
        rig.frames(3);
    }

    /// The name of the control that has the keyboard, as a screen reader says it.
    fn focused(rig: &Rig) -> String {
        rig.h.query_by(|node| node.is_focused() && node.role() != Role::Window).and_then(|node| node.accesskit_node().label()).unwrap_or_default()
    }

    fn toggled(rig: &Rig, role: Role, label: &str) -> Option<Toggled> {
        rig.h.get_by_role_and_label(role, label).accesskit_node().toggled()
    }

    fn click(rig: &mut Rig, role: Role, label: &str) {
        rig.h.get_by_role_and_label(role, label).click_accesskit();
        rig.frames(4);
    }

    #[test]
    fn a_screen_reader_finds_the_controls_by_role_and_name_and_presses_them() {
        let mut rig = rig();
        // The transport: buttons named by their hints, a shortcut told as one; pressing Play by the default action plays.
        for name in ["Stop", "Record", "Pattern / song mode"] {
            rig.h.get_by_role_and_label(Role::Button, name);
        }
        assert_eq!(rig.h.get_by_role_and_label(Role::Button, "Stop sound").accesskit_node().data().keyboard_shortcut(), Some("Ctrl+H"));
        assert_eq!(toggled(&rig, Role::Button, "Play"), None);
        click(&mut rig, Role::Button, "Play");
        assert!(rig.app().transport.playing && toggled(&rig, Role::Button, "Play") == Some(Toggled::True));
        click(&mut rig, Role::Button, "Stop");
        assert!(!rig.app().transport.playing);

        // A step of the rack says whose it is and whether it is on.
        let step = "Kick, channel 1, step 5";
        assert_eq!(toggled(&rig, Role::Button, step), Some(Toggled::False));
        click(&mut rig, Role::Button, step);
        assert_eq!(toggled(&rig, Role::Button, step), Some(Toggled::True));
        let project = rig.app().session.project.clone();
        assert_eq!(project.patterns[0].notes[&project.channels[0].id][0].start, 4 * TICKS);
        // A light is a switch; its hit area is no smaller than the least there is room for.
        assert_eq!(toggled(&rig, Role::Switch, "Kick, audible"), Some(Toggled::True));
        assert!(rig.rect("rack.0.mute").size().min_elem() >= crate::widgets::MIN_HIT);

        // A mixer fader is a slider that reads in decibels, and takes a step when asked to.
        let fader = rig.h.get_by_role_and_label(Role::Slider, "Insert 1, volume");
        assert_eq!(
            (fader.value().as_deref(), fader.accesskit_node().numeric_value(), fader.accesskit_node().max_numeric_value()),
            (Some("+0.0 dB"), Some(80.0), Some(100.0))
        );
        let (target_node, target_tree) = fader.accesskit_node().locate();
        rig.h.event(Event::AccessKitActionRequest(ActionRequest { action: Action::Increment, target_node, target_tree, data: None }));
        rig.frames(3);
        assert_eq!(rig.h.get_by_role_and_label(Role::Slider, "Insert 1, volume").value().as_deref(), Some("+0.2 dB"));

        // The channel's button opens its instrument, whose knobs are sliders named by their parameter, with its value.
        click(&mut rig, Role::Button, "Kick, channel 1");
        let knob = loopcraft_project::PluginKind::DrumSynth.params().iter().find(|param| param.choices.is_empty()).unwrap();
        let knobs: Vec<_> = rig.h.query_all_by_role_and_label(Role::Slider, knob.name).collect();
        let told = knobs.first().unwrap_or_else(|| panic!("no slider called {}", knob.name));
        assert!(told.value().is_some_and(|value| value.parse::<f32>().is_ok()) && (0.0..=100.0).contains(&told.accesskit_node().numeric_value().unwrap()));

        // A menu entry is a menu item, and choosing it runs its command.
        rig.h.get_by_role_and_label(Role::Button, "OPTIONS").click_accesskit();
        rig.frames(4);
        rig.h.get_by(|node| node.role() == Role::MenuItem && node.label().is_some_and(|label| label.starts_with("General settings"))).click_accesskit();
        rig.frames(4);
        assert_eq!(rig.app().session.view.settings, Some(prefs::Tab::General));

        // The settings: a tab that says it is the one shown, switches that say how they stand, a button to close.
        assert!(rig.h.get_by_role_and_label(Role::Button, "General").accesskit_node().toggled() == Some(Toggled::True));
        assert_eq!(toggled(&rig, Role::Switch, "High contrast"), Some(Toggled::False));
        click(&mut rig, Role::Switch, "High contrast");
        assert!(toggled(&rig, Role::Switch, "High contrast") == Some(Toggled::True) && t::high_contrast() && t::TEXT() == egui::Color32::WHITE);
        click(&mut rig, Role::Switch, "Reduce motion");
        assert!(!t::eases() && rig.h.ctx.global_style().animation_time == 0.0);
        rig.run("options.set", json!({"high_contrast": false, "reduce_motion": false}));
        assert!(!t::high_contrast() && t::eases());
        click(&mut rig, Role::Button, "Close");
        assert_eq!(rig.app().session.view.settings, None);

        // A question's buttons are named by their words alone, and answer when pressed.
        rig.h.state_mut().invoke("file.new");
        rig.frames(3);
        for answer in ["Save", "Don't save"] {
            rig.h.get_by_role_and_label(Role::Button, answer);
        }
        click(&mut rig, Role::Button, "Cancel");
        assert!(rig.app().confirm.is_none() && rig.app().session.dirty);

        // The editors are drawings: each says what is on it, and tells of what is in sight as items of a list.
        rig.run("view.pianoRoll", json!({"open": true}));
        rig.h.get_by_label("Piano roll, 1 notes of Kick in Pattern 1, 0 selected");
        rig.h.get_by_role_and_label(Role::ListItem, "C5, bar 1 step 5, 1 steps");
        rig.run("playlist.addClip", json!({"track": 1, "start": 0}));
        rig.h.state_mut().dock.top_tab = crate::Panel::Playlist;
        rig.frames(3);
        rig.h.get_by_label_contains("Playlist, 1 clips on");
        rig.h.get_by_role_and_label(Role::ListItem, "Pattern 1, track 2, bar 1 step 1, 1 bars");
    }

    #[test]
    fn the_keyboard_walks_the_controls_turns_sliders_and_opens_menus_and_is_never_trapped() {
        let mut rig = rig();
        let none = Modifiers::NONE;
        // Tab from nowhere lands on the first thing read: the menus.
        press(&mut rig, none, Key::Tab);
        assert_eq!(focused(&rig), "FILE");

        // Space presses the focused control once: the shortcut that is a bare Space does not run as well.
        focus(&mut rig, Role::Button, "Play");
        press(&mut rig, none, Key::Space);
        assert!(rig.app().transport.playing);
        press(&mut rig, none, Key::Tab);
        assert_eq!(focused(&rig), "Stop");
        press(&mut rig, none, Key::Enter);
        assert!(!rig.app().transport.playing);
        // The typing keyboard plays on while a control has the keys (a letter is never a control's).
        rig.h.key_down(Key::Z);
        rig.frames(3);
        assert!(!rig.app().held.is_empty());
        rig.h.key_up(Key::Z);
        press(&mut rig, none, Key::Escape);
        assert_eq!(focused(&rig), "");
        rig.h.key_down(Key::Z);
        rig.frames(3);
        assert_eq!(rig.app().held.len(), 1);
        rig.h.key_up(Key::Z);
        rig.frames(3);
        // Tab goes back to where the keyboard was; a function key is a shortcut all along.
        press(&mut rig, none, Key::Tab);
        assert_eq!(focused(&rig), "Stop");
        press(&mut rig, none, Key::F6);
        assert!(!rig.app().session.view.channel_rack);
        press(&mut rig, none, Key::F6);
        assert!(rig.app().session.view.channel_rack && focused(&rig) == "Stop");

        // On a slider the arrows turn it and stay on it: a hundredth of the travel, a tenth of that with Shift.
        let fader = |rig: &Rig| crate::mixer::gain_to_fader(rig.app().session.project.mixer[0].volume);
        focus(&mut rig, Role::Slider, "Master volume");
        press(&mut rig, none, Key::ArrowUp);
        assert!((fader(&rig) - 0.81).abs() < 1e-4 && focused(&rig) == "Master volume", "{}", fader(&rig));
        press(&mut rig, Modifiers::SHIFT, Key::ArrowDown);
        assert!((fader(&rig) - 0.809).abs() < 1e-4, "{}", fader(&rig));
        press(&mut rig, none, Key::Home);
        assert_eq!(fader(&rig), 0.0);
        press(&mut rig, none, Key::Delete);
        assert!((fader(&rig) - 0.8).abs() < 1e-4);
        let volume = |rig: &Rig| rig.app().session.project.channels[0].volume;
        focus(&mut rig, Role::Slider, "Kick, volume");
        press(&mut rig, none, Key::End);
        assert_eq!(volume(&rig), 1.0);
        press(&mut rig, Modifiers::COMMAND, Key::ArrowLeft);
        assert!((volume(&rig) - 0.9).abs() < 1e-4 && focused(&rig) == "Kick, volume");

        // Elsewhere the arrows go to the neighbour: along a row of steps, and down to the next row.
        focus(&mut rig, Role::Button, "Kick, channel 1, step 1");
        press(&mut rig, none, Key::ArrowRight);
        assert_eq!(focused(&rig), "Kick, channel 1, step 2");
        press(&mut rig, none, Key::ArrowDown);
        assert_eq!(focused(&rig), "Clap, channel 2, step 2");
        press(&mut rig, none, Key::Enter);
        let project = rig.app().session.project.clone();
        assert_eq!(project.patterns[0].notes[&project.channels[1].id][0].start, TICKS);

        // Ctrl+F6 goes round the panels and comes back: toolbar, browser, rack, mixer, playlist.
        let panels = rig.app().focus.panels_last;
        let from = rig.app().focus.panel_at.unwrap();
        let round: Vec<usize> = (0..panels)
            .map(|_| {
                press(&mut rig, Modifiers::COMMAND, Key::F6);
                rig.app().focus.panel_at.unwrap()
            })
            .collect();
        assert!(panels >= 4 && round == (0..panels).map(|n| (from + n) % panels + 1).collect::<Vec<_>>(), "{round:?} of {panels} from {from}");
        press(&mut rig, Modifiers::COMMAND | Modifiers::SHIFT, Key::F6);
        assert_eq!(rig.app().focus.panel_at, Some((from + panels - 2) % panels + 1));

        // Shift+F10 opens the focused control's menu with the keyboard on its first entry; Escape closes it and goes back.
        focus(&mut rig, Role::Button, "Kick, channel 1");
        press(&mut rig, Modifiers::SHIFT, Key::F10);
        assert!(
            rig.has("rack.0.menu.rename")
                && rig.h.get_by(|node| node.is_focused() && node.role() == Role::MenuItem).accesskit_node().label().as_deref() == Some("Rename…")
        );
        press(&mut rig, none, Key::Escape);
        assert!(!rig.has("rack.0.menu.rename") && focused(&rig) == "Kick, channel 1");

        // Enter opens the instrument and the keyboard goes into its window; Escape closes it and goes back.
        press(&mut rig, none, Key::Enter);
        assert!(rig.app().plugin_windows.len() == 1 && !focused(&rig).is_empty() && focused(&rig) != "Kick, channel 1", "{}", focused(&rig));
        press(&mut rig, none, Key::Escape);
        assert!(rig.app().plugin_windows.is_empty() && focused(&rig) == "Kick, channel 1", "{}", focused(&rig));
        // On a control of a docked panel Escape only lets go: the window in front closes at the next.
        press(&mut rig, none, Key::Enter);
        focus(&mut rig, Role::Button, "Stop");
        press(&mut rig, none, Key::Escape);
        assert!(rig.app().plugin_windows.len() == 1 && focused(&rig).is_empty());
        press(&mut rig, none, Key::Escape);
        assert!(rig.app().plugin_windows.is_empty());
    }

    #[test]
    fn a_hint_gives_a_name_and_a_shortcut_and_a_nudge_stays_on_the_travel() {
        assert_eq!(name_of("Play (Space)"), ("Play", Some("Space")));
        assert_eq!(name_of("Tempo: drag up or down, right-click to tap it in"), ("Tempo", None));
        assert_eq!(name_of("Mixer track volume: -3.0 dB (drag, with Alt for fine steps)"), ("Mixer track volume", None));
        assert_eq!(name_of("Master volume"), ("Master volume", None));
        assert_eq!(name_of("Mute / solo (click to mute)"), ("Mute / solo", None));
        assert_eq!(
            (place(384 + 96, 48, 384), place(0, 768, 384), place(5, 7, 384)),
            ("bar 2 step 5, 2 steps".into(), "bar 1 step 1, 2 bars".into(), "bar 1 step 1, 7 ticks".into())
        );

        assert_eq!(Nudge::By(STEP).of(0.5, 0.0), 0.51);
        assert_eq!((Nudge::By(-400.0).of(0.5, 0.0), Nudge::Max.of(0.5, 0.0), Nudge::Default.of(0.5, 0.8)), (0.0, 1.0, 0.8));
        assert_eq!((Nudge::To(f32::NAN).of(0.5, 0.0), Nudge::To(7.0).of(0.5, 0.0)), (0.5, 1.0));
    }
}
