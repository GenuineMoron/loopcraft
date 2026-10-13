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

## Known limits

- The main menu bar's entries have no control names; run the command by its id instead.
- A double-click sent over the control channel was not recognised in the runs behind this manual.
