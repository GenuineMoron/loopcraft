# LoopCraft for agents

Everything in LoopCraft is a command, and every control on screen has an automation id. There are
three ways in; they share one command set.

## MCP

```bash
loopcraft-cli mcp --demo
```

serves the Model Context Protocol on stdio with a headless session. Tools: `execute` (run a command),
`commands` (list them with parameters), `inspect` (the whole state as JSON).

To drive the real window, start the app with a control port and bridge to it:

```bash
loopcraft --demo --control 9878
```

```bash
loopcraft-cli mcp --bridge 9878
```

The bridge adds the UI tools: `ui_widgets`, `ui_click`, `ui_drag`, `ui_scroll`, `ui_key`, `ui_text`
and `ui_screenshot`. The repository's `.mcp.json` registers both servers for Claude Code.

A first session usually goes: `commands` → a few `execute` calls → `inspect` to check →
`execute file.export` to hear it.

## Command line

```bash
loopcraft-cli run -c 'channel.step {"channel": 0, "step": 0}' -c 'transport.tempo {"bpm": 140}' --save beat
```

```bash
loopcraft-cli render beat.loopproj -o beat.wav
loopcraft-cli render beat.loopproj -o loop.flac --pattern --bits 16 --tail wrap --normalize -1
loopcraft-cli render beat.loopproj -o beat.mp3 --kbps 320
loopcraft-cli render beat.loopproj --stems stems/ --rate 48000
```

`render` takes the options of the export commands (`file.export`, `file.exportFlac`,
`file.exportMp3`, `file.exportStems`), which share one set of parameters: `format` (wav, flac, mp3,
midi), `mode` (song, pattern, or loop for the loop region), `sample_rate`, `bits`, `bitrate` (of an
MP3 file, in kbit/s: 128, 160, 192, 256, 320; at 32000, 44100 or 48000 Hz), `dither`, `tail_mode` (cut, leave,
wrap) and `tail` seconds, `normalize` (peak in dBFS), `split` (single, tracks, channels; `path` is
then a folder) and `master_fx`. In the app, File ▸ Export opens a dialog over the same options
(`view.export` in `inspect`; its controls are `export.*`).

`loopcraft-cli` with no arguments prints every subcommand: `commands`, `info`, `run`, `render`,
`convert`, `mcp`, `control`.

## Control channel

`loopcraft --control <port>` listens on localhost. One JSON object per line:

```json
{"id": 1, "method": "ui.click", "params": {"id": "rack.0.step4"}}
```

answers `{"id": 1, "ok": true, "result": …}`. The methods are documented at the top of
[`crates/ui-egui/src/control.rs`](../crates/ui-egui/src/control.rs). `loopcraft-cli control <port>
<method> [params]` sends one request.

## Looking without a window

```bash
cargo run -p loopcraft-ui-egui --example snapshot -- --out ui.png --step '{"method":"ui.key","params":{"key":"F7"}}'
```

renders the real UI offscreen, plays the given control requests, and writes a PNG.

## Automation ids

`ui_widgets` lists what is on screen. The patterns: `transport.play`, `transport.tempo`,
`view.mixer`, `pattern.picker`, `rack.<channel>.step<n>`, `rack.<channel>.volume`,
`rack.<channel>.name`, `playlist.grid`, `playlist.clip<n>`, `playlist.track<n>.mute`, `piano.grid`,
`piano.note<n>`, `piano.keys`, `piano.ruler`, `piano.tool.<tool>`, `piano.channel`, `piano.stamp`,
`piano.tools` (its entries are `piano.menu.<item>`, a tool's dialog `piano.menu.dialog.<tool>` with
the controls `piano.dialog.<param>`, `piano.dialog.go`), `piano.view`, `mixer.<insert>.volume`, `mixer.<insert>.mute`,
`mixer.<insert>.peak`, `mixer.slot<n>`, `mixer.slot<n>.mix`, `mixer.layout`, `mixer.scroll`,
`plugin.<target>.<param>`, `browser.plugin.<kind>`.
