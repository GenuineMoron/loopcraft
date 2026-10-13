# For agents

Everything in LoopCraft is a command with an id, and the controls on screen have names, so a script
or an AI agent can do what a person does: over MCP, from the command line, or over a local control
channel that clicks, drags, types and takes screenshots.

That is documented once, in **[docs/agents.md](../agents.md)**. The methods of the control channel
are listed at the top of
[`crates/ui-egui/src/control.rs`](../../crates/ui-egui/src/control.rs).

Two things from this manual that help there:

- The [generated command table](_generated/shortcuts.md) lists every command id.
- The plugin ids and parameter ids that `channel.add`, `mixer.addEffect`, `channel.param` and
  `mixer.effect` take are in the generated [instrument](_generated/instruments.md) and
  [effect](_generated/effects.md) tables.

This manual was written that way: each page comes from scripted runs of the headless snapshot
example, checked against `engine.inspect`.

Menus are controls too while they are open. The main menu is `menu.file` … `menu.help`, a command
in it `menu.<command id>`; the menu of a control is `<control>.menu.<item>`; the rows of a
drop-down are `<control>.<n>`. The menus of the editors' grids are `playlist.menu.<item>` (a
clip), `playlist.point.<item>` (an automation point) and `piano.menu.<item>`. The full table is in
[docs/agents.md](../agents.md#automation-ids).

Checked for this manual, in the headless harness:

- `ui.click` with `"double": true` is a double-click.
- A click by id on a menu row that is scrolled out of sight scrolls to it first.
- `harness.advance` moves the playhead where no sound card does, so recording can be scripted.
- `file.exit` run as a command asks about unsaved changes, then closes the window.

## Known limits

- The playlist's tool is not in `engine.inspect`; the piano roll's is (`view.piano.tool`).
