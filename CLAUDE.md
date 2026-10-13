# LoopCraft — instructions for agents

LoopCraft is a clean-room, open-source, pure-Rust pattern-based music workstation targeting FL Studio workflow parity (and beyond). Native on macOS, Windows, Linux and FreeBSD; web via WASM. Sibling of `../photocraft`, `../vectorcraft`, `../filmcraft`, `../lightcraft`, `../pdfcraft`, `../effectcraft` and `../designcraft`, with the same conventions.

## Start every session here
`plan/` is maintainer-local (gitignored). Public equivalents: [`ROADMAP.md`](ROADMAP.md), [`docs/`](docs/).
1. Read `plan/STATUS.md` and `plan/execution-plan.md` if they exist, then [`ROADMAP.md`](ROADMAP.md) and [`docs/parity.md`](docs/parity.md): the catalog entries that aren't live are the work list.
2. Read `../craftrules/AGENTS.md` and the standards it points to.
3. Don't stop to ask; pick the next arc, land it green, commit, push.

## Non-negotiables
**Read [`AGENTS.md`](AGENTS.md) first; its rules override everything here.** No Image-Line, Adobe, Avid or Autodesk assets; every asset licensed + attributed (`cargo xtask assets`).
- **Never crash** (AGENTS.md "Never crash"). No `unwrap()`/`expect()`/`panic!`/`unreachable!`/`todo!`/`unimplemented!`/`unsafe` outside tests. Audio is never NaN and never above full scale.
- **Clean-room.** Behaviour and public docs only. No GPL/LGPL/AGPL code. No Tauri, no webview, no JavaScript.
- **Layering** (`cargo xtask layers`): `dsp` < `project` < `audio`, `audiofile` < `engine` < `automation` < `ui-egui`. Nothing below `ui-egui` depends on egui/eframe/winit/rfd/cpal; everything but `automation` builds for wasm32.
- **Time is ticks:** `loopcraft_project::PPQ` (96) per quarter note; a step is `STEP` (24). Keys are MIDI numbers; C5 = 60.
- **The project is serde data** (`crates/project`). Instruments and effects are `Plugin { kind, params }` described by static tables in `plugins.rs`: add a parameter there and the editor window, commands, CLI and MCP pick it up.
- **Everything is a command** (`crates/engine/src/commands.rs`): id, label, menu path, shortcut, params, run. UI, CLI, control channel and MCP dispatch by id through `Session::execute`, which makes the undo step. Register new commands under the id the parity catalog (`catalog.rs`) already names.
- **Everything is agent-drivable:** every interactive control goes through `widgets::hit` with an automation id (`rack.0.step4`, `mixer.3.volume`); UI state that matters is in `Session` (serde) and shows up in `inspect`.
- **Programmatic calls never open dialogs.** Only `LoopcraftApp::invoke` (menus, shortcuts) asks the host for a file path.
- **Design tokens:** colours and metrics come from `crates/ui-egui/src/theme.rs`, never hard-coded in a panel. The default Slate theme follows the incumbent's layout, tone and density (indigo-slate panels, gold accent, mint lights, recessed toolbar groups, tactile keys) with every pixel drawn by us; Dark and Light are alternatives (tokens are functions, `t::ACCENT()`, so all themes work; the UI font is the bundled Archivo variable font, set condensed in two cuts: `t::font()` for labels, `t::display()` for menus, headers and displays). Workspace windows are docked by default (`LoopcraftApp::windows`: rack over mixer on the left, playlist/piano roll tabs on the right, following the app window) and each can be floated from its header`, so both themes work; the UI font is the bundled Archivo variable font, set condensed in two cuts: `t::font()` for labels, `t::display()` for menus, headers and displays): match the incumbent's workflow, never its skin.
- **Community links** (Help menu): https://discord.gg/artcraft, https://getartcraft.com, https://getartcraft.com/apps/loopcraft, https://github.com/storytold/loopcraft (`loopcraft_engine::LINKS`).
- **Quality gates** before every commit: `cargo xtask ci` (fmt, clippy -D warnings, tests, layers, assets, wasm, parity).
- **Commits:** one arc per commit, only green states; push to `main`. `release` is protected and builds signed installers.

## Running and looking at the app
- `cargo run -p loopcraft -- --demo --control 9878` opens the desktop app with the JSON-lines control server (`crates/ui-egui/src/control.rs` documents the methods).
- For UI work, **look at the result**. Headless (no window, works while the user is busy): `cargo run -p loopcraft-ui-egui --example snapshot -- --out ui.png --step '{"method":"ui.click","params":{"id":"rack.0.step4"}}'` (steps are control-channel requests; `--script steps.jsonl`; `{"method":"snap","params":{"path":…}}` for intermediate shots). Or drive the live app: `loopcraft-cli control 9878 ui.screenshot '{"path":"shot.png"}'`.
- Listen to the result too: `loopcraft-cli render --demo -o demo.wav`, and assert on audio in tests (energy at the beats, peak, length) rather than trusting it.
- Incumbent reference: observe FL Studio on the maintainer's machine; keep captures in `plan/flstudio/ref/` (gitignored), never commit them.
- The desktop exe is locked while it runs on Windows: close the app before `cargo build`.
