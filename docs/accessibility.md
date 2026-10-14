# Accessibility

Where LoopCraft stands for people who work with the keyboard alone, with a screen reader, or who
need stronger contrast, larger lettering or less motion. The how-to is in the manual:
[Keyboard and screen readers](manual/interface.md#keyboard-and-screen-readers).

**The standard.** craftrules has no accessibility standard yet, so this page measures against the
parts of [WCAG 2.1](https://www.w3.org/TR/WCAG21/) level AA that apply to a desktop application.
When craftrules gains one, this page is where LoopCraft answers it.

**Not verified with a real screen reader.** Everything below about screen readers is what
LoopCraft puts into the accessibility tree, checked by tests that read that tree the way a screen
reader does. Nobody has yet listened to it. On Windows, try Narrator first (it is built in and
reads UI Automation directly, which is what the tree is published as), then NVDA.

## How it is built

- Every control is painted by LoopCraft and registered through `widgets::hit`
  (`crates/ui-egui/src/widgets.rs`). That one function makes the control focusable, and describes it
  to [AccessKit](https://accesskit.dev) through egui: a role, a name taken from the leading words of
  its hint, the whole hint as its description, and its shortcut when the hint names one. The helpers
  that know more say more (`knob` is a slider with a value, `led` a switch, a lit key a pressed
  button, `dropdown` a combo box with its choice, `menu_entry` a menu item), and call sites add what
  only they know through `widgets::access`: whose control it is ("Kick, channel 1, step 5"), a value
  in its own units ("-6.0 dB", "30% left").
- The desktop app is built with eframe's `accesskit` feature: UI Automation on Windows,
  NSAccessibility on macOS, AT-SPI on Linux and FreeBSD.
- **It costs nothing until someone listens.** egui builds the tree only while assistive technology
  is connected, and every description is written inside a closure that does not run otherwise.
- The keyboard model is `crates/ui-egui/src/focus.rs`; its module comment is the specification.
- Automation ids and `ui.widgets` are unchanged: what agents drive is what assistive technology
  reads.

Frame cost, from `cargo test --release -p loopcraft-ui-egui perf::bench -- --ignored --nocapture`
(mean milliseconds to lay a frame out; one run on the development machine, where runs differ by a tenth or so):

| Scene | No screen reader | Screen reader listening |
|---|---|---|
| Demo song | 0.36 | 0.47 |
| Large project (60 channels, 3000 clips) | 0.86 | 1.03 |
| Every tool window open | 0.99 | 1.97 |

An idle app asks for no frame either way (`perf::an_idle_app_stops_painting_and_its_frames_keep_nothing`).

## Against WCAG 2.1 AA

| Criterion | State | Notes |
|---|---|---|
| 1.1.1 Non-text content | Mostly | Icon buttons, lights, knobs and faders have names. The scope, the meters, waveforms and envelope drawings have none |
| 1.3.1 Info and relationships | Partly | Roles, states and values are told. The tree is flat: a rack row or a mixer strip is not a group, so each control's name leads with its owner instead |
| 1.3.2 Meaningful sequence | Yes | Focus and reading order are the order the controls are laid out in: menus, toolbar, browser, then each window |
| 1.4.1 Use of colour | Partly | A lit step, light or key is also told as pressed or on. On screen, a step that is on differs from one that is off by brightness alone |
| 1.4.3 Contrast, text (4.5:1) | With **High contrast** | Tested for lettering and dim lettering on every panel token in all three themes (`theme::tests::high_contrast_meets_wcag_aa_and_the_focus_ring_shows_on_every_panel`). Without it, dim lettering in Slate is as low as 2.4:1 on the lighter panels |
| 1.4.4 Resize text | Yes | **Interface scale** to 200% (250% from `options.set`). At 200% in a 1920×1080 window the settings window fits and the toolbar leaves out the groups that do not |
| 1.4.11 Non-text contrast (3:1) | With **High contrast** | Control outlines, the accent and the lights, tested as above. The focus ring is at least 3:1 on every panel with or without it |
| 1.4.13 Content on hover | Yes | Hints show in the hint bar, not in pop-ups over the content |
| 2.1.1 Keyboard | Partly | Every registered control can be focused and pressed; sliders turn from the arrows. Notes and clips cannot be drawn, moved or resized from the keyboard alone; drum pads are not struck by Enter; drag-only handles (the dock divider, clip fades) can be focused but not moved |
| 2.1.2 No keyboard trap | Yes | Tab leaves every panel; Ctrl+F6 goes round them; Escape lets go; closing a window or a menu gives the keyboard back to what opened it (tested) |
| 2.1.4 Character key shortcuts | Yes | Every shortcut can be rebound or removed, and the typing keyboard can be switched off |
| 2.3.3 Animation from interactions (AAA) | With **Reduce motion** | No fades, easing or smooth scrolling. The playhead and the meters still move: they are the information |
| 2.4.3 Focus order | Yes | Registration order, panel by panel |
| 2.4.7 Focus visible | Yes | A two-pixel ring in the theme's `FOCUS` colour over a dark seam; egui's own widgets (menu entries, text fields) are ringed in the same colour |
| 2.5.5 Target size (AAA; 2.2 asks 24 px) | Partly | See below |
| 3.2.1 On focus | Yes | Focusing a control does nothing but scroll it into sight |
| 4.1.2 Name, role, value | Mostly | See the first row; unverified with a real screen reader |

## Panels

| Panel | Keyboard | Screen reader |
|---|---|---|
| Menus, toolbar, hint bar | Full | Full |
| Browser | Full (from its search field, or with the pointer over it and nothing focused, the arrows also walk a cursor of its own) | Rows are tree items with their name and whether they are current; no levels |
| Channel rack | Full for what is in sight: mute, pan, volume, mixer track, name, selector, every step | Full |
| Mixer | Full for the strips in sight and the effect slots | Full; meters are not told |
| Plugin windows, channel settings | Knobs, selectors, presets, pages | Full; envelope and spectrum drawings are not told |
| Settings, export, pickers, tools, prompts and questions | Full | Full |
| Piano roll | Tools, strip and menus. The grid takes focus but notes are edited with the mouse (and the roll's own keys on a selection) | Summary on the grid; notes in sight as list items (pitch, place, length, selected), read-only |
| Playlist | Tools, pattern list, track headers, clip menu buttons. The grid as above | Summary on the grid; clips in sight as list items (name, track, place, length, selected), read-only |
| Audio editor, automation editor | Buttons and knobs; the drawings as above | Buttons and knobs only |

## Small targets

A control's hit area is at least 20×20 logical pixels where its neighbours leave it the room: the
lights (mute, effect switches, toggles) and the float and close marks answer in a 20×20 area around
a smaller drawing. These remain smaller, because what is beside them is in the way or because
their drawing is their hit area:

| Control | Size | Why |
|---|---|---|
| Rack steps | 13×20 | Sixteen to a bar, side by side |
| Rack channel selector | 6×20 | Between the name and the steps |
| Rack mixer-track box, pattern length | 24×18, 64×18 | Drawn as their hit area |
| Mixer peak read-out | 32×12 | Over the meter |
| Mixer fader | 17 wide | The strip's width |
| Mixer add-track and layout buttons | 18 high | Drawn as their hit area |
| Playlist pattern rows and track names | 17 to 19 high | Row height |
| Scroll bars | 9 to 10 thick | |
| Panel divider | 5 wide | |
| Menu titles, search field | 15 to 18 high | egui's own widgets |

## What is missing

1. A session with a real screen reader on each platform, and fixes for what it finds.
2. Editing notes and clips from the keyboard: a cursor on the grid, and actions on the list items.
3. Groups in the tree (a rack row, a mixer strip, a window's page) instead of names that repeat the owner.
4. The Menu key (the windowing layer does not deliver it), and Alt to reach the menu bar.
5. Following the system's own high-contrast, text-scale and reduced-motion settings instead of
   asking in the settings window.
6. The web build: it paints into a canvas and publishes no accessibility tree.
7. Localisation of names and hints.
