<p align="center">
  <a href="https://getartcraft.com/">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="docs/brand/artcraft-logo-white.png">
      <img alt="ArtCraft" src="docs/brand/artcraft-logo.png" width="200">
    </picture>
  </a>
</p>

<p align="center">
  <img src="assets/app-icon/hicolor/256x256/apps/ai.storyteller.loopcraft.png" width="128" height="128" alt="LoopCraft icon: an engraved woodpecker on a purple tile">
</p>

<h1 align="center">LoopCraft</h1>

<p align="center">
  <b>Beats, patterns and songs; an open-source, clean-room reimplementation of the FL Studio workflow, rebuilt in pure Rust.</b>
</p>

<p align="center">
  A pattern-based music workstation: a step sequencer and piano roll for writing parts, a playlist for
  arranging them, a mixer with effects for finishing them. Native on Windows, macOS, Linux and FreeBSD,
  headed for the web, and drivable end to end by AI agents.
</p>

<p align="center">
  <img alt="Status: early alpha" src="https://img.shields.io/badge/status-early%20alpha-fab040">
  <img alt="Pure Rust" src="https://img.shields.io/badge/pure-Rust-b7410e">
  <img alt="License: MIT OR Apache-2.0" src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue">
</p>

<p align="center">
  <a href="https://discord.gg/artcraft"><img alt="Join the ArtCraft community on Discord" src="https://img.shields.io/badge/Join%20us%20on%20Discord-5865F2?style=for-the-badge&logo=discord&logoColor=white" height="40"></a>
</p>

<p align="center">
  <a href="https://getartcraft.com/apps/loopcraft"><b>LoopCraft on getartcraft.com</b></a> ·
  <a href="https://getartcraft.com/">ArtCraft</a> ·
  <a href="https://getartcraft.com/apps">All Crafting Apps</a>
</p>

<p align="center">
  <img alt="LoopCraft with its demo song open: the browser on the left, the playlist with coloured pattern clips across fourteen bars under its song overview, and on the right the channel rack with its step sequencer over the mixer" src="docs/images/loopcraft-hero.png">
  <br>
  <sub>LoopCraft playing its built-in demo song, "First Light". Every sound in it is synthesised by LoopCraft; there isn't a sample in the file.</sub>
</p>

> [!NOTE]
> **ArtCraft is a community of artists from all walks of life.** Painters, photographers,
> filmmakers, illustrators, designers, animators, beatmakers, hobbyists, and people who picked up a
> pencil or a drum pad last week. If you make things, you're one of us. **[Come say hi on Discord](https://discord.gg/artcraft).**

<p align="center">
  <a href="#what-works-today">What works today</a> ·
  <a href="#a-look-around">A look around</a> ·
  <a href="#build-and-run">Build and run</a> ·
  <a href="#made-for-agents">Made for agents</a> ·
  <a href="#roadmap">Roadmap</a> ·
  <a href="#downloads">Downloads</a> ·
  <a href="#the-crafting-apps">The Crafting Apps</a> ·
  <a href="#license-and-credits">License</a>
</p>

## What works today

LoopCraft is young. This is what you can do with it right now, nothing we only hope to do later.
Every window is covered step by step in the [user manual](docs/manual/README.md).

### Write

- **Step sequencer.** Program drums in the channel rack: up to four bars a row, swing, step fills,
  rotate and randomise, and a graph editor for each step's velocity, pan, pitch and shift. Mute, solo,
  route, colour, clone, layer or group channels, one at a time or several together.
- **Channel settings.** Cut groups (a closed hat chokes the open one), mono with portamento, a
  polyphony limit, an arpeggiator, note echoes, time shift, transpose, key range and velocity response.
- **Piano roll.** Draw, paint, slice and select; stamp chords and scale runs; quantise, strum, chop,
  arpeggiate, humanise and more from the Tools menu. Slide notes, a scale to snap to, ghost notes from
  other channels, and velocity, pan and fine pitch per note in the lane below.
- **Play it in.** The computer keyboard is a two-octave piano; MIDI keyboards and the on-screen Touch
  controller play too. Record notes into the looping pattern with a metronome, count-in and step entry,
  and link any knob or fader to your MIDI controller with a right-click.
- **Record audio.** Takes from your input device land in the playlist where they were played,
  corrected for latency, with punch in and out, a take per loop pass, input monitoring and armed tracks.

### Arrange and perform

- **Playlist.** Place pattern, audio and automation clips; move, resize, copy, slice and mute them;
  insert or delete time; loop a region. Markers, time signature and tempo changes along the song, an
  overview bar to scroll and zoom, and track heights you set with Alt+wheel.
- **Audio clips.** Gain, fades (straight, equal power or S-curve), reverse, pitch, time-stretch, crossfades, slip editing,
  chopping at transients and stripping silence.
- **Automation.** An automation clip for any fader, knob, send, effect switch, note setting or the
  tempo. Draw curves with six shapes, add an LFO on top, or record your moves while the song plays.
- **Performance mode.** Turn the playlist into pads: launch clips on the beat or bar, fire whole
  scenes, play from a MIDI controller, and record the jam back into the arrangement.

### Sound

- **Sixteen instruments.** A sampler with regions and time-stretch, a three-oscillator synth, drum
  synth, bass line, drum machine, drum pads for your own samples, plucked string, FM, super saw,
  wavetable, additive, SoundFont 2 player, slicer, granular, string ensemble and a test tone generator.
- **Thirty-three effects**, each with factory presets: reverbs (including convolution), delays, EQs,
  compressors (multiband and sidechain), gate, limiter and maximizer, distortion, modulation, pitch and
  frequency shifters, stutter, vocoder, lo-fi, a stereo imager, plus a spectrum analyser, loudness
  meter and tuner.
- **Your own plugins.** CLAP and VST3 instruments and effects installed on your computer are listed in the plugin
  picker, play in channels and mixer slots, keep their settings in the project and open their own editors.
- **Mixer.** A master and as many insert tracks as you need, ten effect slots each, sends, sidechains
  and delay compensation. Meters with peak hold, master volume and pitch, and track states saved to files.
- **Audio editor.** Cut, copy, paste, fade, normalise (peak or LUFS), time-stretch, pitch-shift, repair
  clicks, draw a gain envelope, and run any effect over a selection, as a waveform or a spectrogram.
  Your original files are never changed.

### Files

- **Projects.** Start from the welcome window, six templates or four demo songs. Save, reopen, or pack a
  project with its samples into one zip. Undo everything, jump anywhere in the history, and get unsaved
  work back after a crash.
- **Import and export.** WAV, FLAC and MP3 (rendered by the same code as playback), stems per track or
  channel, and MIDI both ways. Exports run in the background while you keep working. Freeze tracks,
  consolidate clips, and render patterns to audio.
- **Browser.** Add your own folders, preview files with a click, drag sounds, instruments and effects
  where you want them, star favourites, tag files and search everything. The sampler reads WAV, AIFF,
  FLAC, MP3, Ogg Vorbis, AAC/M4A, ALAC and CAF.

### The app

- **Look and layout.** Three themes (Charcoal, Dark and Light), interface scale, trimmable toolbars, and
  a tiled desk whose windows float from their title bars, or a layout where windows float over the
  workspace.
- **Keyboard and screen readers.** Tab, the arrows and Ctrl+F6 reach every control; every control tells
  a screen reader its role, name and value. High contrast and reduce motion are in the settings
  ([docs/accessibility.md](docs/accessibility.md)).
- **Made for agents.** A command-line tool, an MCP server, scripts and a control channel can do anything
  the window can ([more below](#made-for-agents)).

## A look around

<table>
  <tr>
    <td width="50%"><img alt="The piano roll showing the lead melody as green notes on a grid beside a piano keyboard, with a velocity lane underneath, beside the channel rack and the mixer" src="docs/images/piano-roll.png"></td>
    <td width="50%"><img alt="The Triple Osc instrument editor, a grid of knobs for three oscillators, an envelope and a filter, floating over the playlist beside the channel rack and the mixer" src="docs/images/instrument-and-mixer.png"></td>
  </tr>
  <tr>
    <td><sub><b>Piano roll.</b> The lead line of the demo song. Notes are shaded by velocity; drag the stems in the lane below to change it.</sub></td>
    <td><sub><b>Instruments and mixer.</b> Every instrument and effect opens as a panel of knobs. Double-click a knob to reset it; hold Shift for fine control.</sub></td>
  </tr>
</table>

<p align="center">
  <img alt="LoopCraft in its light theme: the same tiled desk on cool light grey panels with dark lettering and a violet accent" src="docs/images/light-theme.png" width="80%">
  <br>
  <sub><b>Three themes.</b> Charcoal by default, Dark for late nights, Light for bright rooms: Options ▸ Theme settings or Options ▸ Next theme. The desk is tiled; a window floats from its title bar, and View ▸ Layout switches to windows that float over the workspace.</sub>
</p>

## Build and run

You need [Rust](https://rustup.rs/) 1.95 or newer. On Linux you also need the ALSA development
package (`libasound2-dev` on Debian and Ubuntu).

```bash
cargo run --release -p loopcraft -- --demo
```

That opens the app with the demo song. Press <kbd>Space</kbd> to play. A few keys worth knowing:
<kbd>F5</kbd> playlist, <kbd>F6</kbd> channel rack, <kbd>F7</kbd> piano roll, <kbd>F9</kbd> mixer,
<kbd>L</kbd> to switch between playing the pattern and playing the song, <kbd>Ctrl</kbd>+<kbd>Z</kbd>
to undo. The bar at the top left tells you what the thing under your pointer does.
The [user manual](docs/manual/README.md) goes through every window, starting with a first beat in ten minutes.

To hear it without opening a window:

```bash
cargo run --release -p loopcraft-cli -- render --demo -o first-light.wav
```

`--demo` opens First Light. There are three more demo songs: `--demo after-hours` (house),
`--demo rainy-window` (a swung lo-fi beat) and `--demo tide-pools` (ambient in 6/8); in the app they
are under **File ▸ Demo songs**.

Names typed in other scripts (Japanese, Chinese, Korean, Arabic, Hebrew, Thai and more) need the
shared [craft-fonts](https://github.com/storytold/craft-fonts), an optional build input that desktop
releases always include. Clone it next to this repository and build with its absolute path:

```bash
CRAFT_FONTS_DIR="$PWD/../craft-fonts" cargo run --release -p loopcraft -- --demo
```

## Made for agents

Everything LoopCraft can do is a command with an id, and every control on screen has a name. That makes
it as usable by an AI agent as by a person, in three ways that share one command set:

- **MCP.** `loopcraft-cli mcp` serves the Model Context Protocol. An agent lists the commands, makes a
  beat, inspects the result as JSON and renders it. Bridged to the running app, it can also find
  controls, click, drag, type and take screenshots.
- **Command line.** `loopcraft-cli run -c 'channel.step {"channel": 0, "step": 4}' --save beat` runs
  commands on a project file; `render` and `info` do what they say, and `convert` turns audio into WAV,
  a MIDI file into a project and a project into a MIDI file.
- **Scripts.** A `.loopscript` file is those commands a line, with variables, the last answer,
  repeats and `stop if`; it runs whole or not at all, as one undo step, from the CLI
  (`run --script`), MCP (`run_script`), **Tools ▸ Scripts** or the prompt of **View ▸ Script
  output**. **Tools ▸ Scripts ▸ Record macro** writes one from what you do
  ([manual](docs/manual/scripts.md)).
- **Control channel.** `loopcraft --control 9878` accepts JSON requests on localhost, including
  synthetic mouse and keyboard input.

There is a test in the repository where an MCP client writes a four-bar beat with a bassline, arranges
it, checks its own work and exports it, using nothing but MCP. The details are in
[docs/agents.md](docs/agents.md).

## Roadmap

The honest version: LoopCraft covers the core loop of making a track and a fair amount around it,
which is still a modest part of what a mature workstation does. Still ahead are many more instruments and effects,
Ogg export, third-party plugin hosting, signed installers and a hosted web app. [ROADMAP.md](ROADMAP.md) has the milestones and our estimate of the distance;
[docs/parity.md](docs/parity.md) is a generated list of which menu actions exist.

If something on that list matters to you, [tell us](https://discord.gg/artcraft). It changes what we
build next.

## Downloads

Get the latest release from the [LoopCraft page](https://getartcraft.com/apps/loopcraft) or
[GitHub releases](https://github.com/storytold/loopcraft/releases/latest): installers for Windows
(x64, ARM64, x86), macOS (Universal), Linux (AppImage, deb, rpm, Flatpak; x86_64 and ARM64) and
FreeBSD, plus a web build to host yourself. The installers aren't code-signed yet, so Windows and macOS
ask before the first launch.

## The Crafting Apps

LoopCraft is one of the **Crafting Apps**: free, open-source creative tools from the
[ArtCraft](https://getartcraft.com/) team, each written from scratch in Rust and each able to
stand on its own.

| | App | What it's for | Code | Learn more |
|:-:|---|---|---|---|
| <img src="assets/app-icon/hicolor/64x64/apps/ai.storyteller.loopcraft.png" alt="" width="32" height="32"> | **LoopCraft** | **Beats, patterns and songs · you are here** | [GitHub](https://github.com/storytold/loopcraft) | [Website](https://getartcraft.com/apps/loopcraft) |
| <img src="https://raw.githubusercontent.com/storytold/photocraft/main/assets/app-icon/hicolor/64x64/apps/ai.storyteller.photocraft.png" alt="" width="32" height="32"> | **PhotoCraft** | Image editing: layers, masks, type and real PSD files | [GitHub](https://github.com/storytold/photocraft) | [Website](https://getartcraft.com/apps/photocraft) |
| <img src="https://raw.githubusercontent.com/storytold/vectorcraft/main/assets/app-icon/hicolor/64x64/apps/ai.storyteller.vectorcraft.png" alt="" width="32" height="32"> | **VectorCraft** | Vector illustration | [GitHub](https://github.com/storytold/vectorcraft) | [Website](https://getartcraft.com/apps/vectorcraft) |
| <img src="https://raw.githubusercontent.com/storytold/filmcraft/main/assets/app-icon/hicolor/64x64/apps/ai.storyteller.filmcraft.png" alt="" width="32" height="32"> | **FilmCraft** | Video editing, color and sound | [GitHub](https://github.com/storytold/filmcraft) | [Website](https://getartcraft.com/apps/filmcraft) |
| <img src="https://raw.githubusercontent.com/storytold/lightcraft/main/assets/app-icon/hicolor/64x64/apps/ai.storyteller.lightcraft.png" alt="" width="32" height="32"> | **LightCraft** | Photo library and raw development | [GitHub](https://github.com/storytold/lightcraft) | [Website](https://getartcraft.com/apps/lightcraft) |
| <img src="https://raw.githubusercontent.com/storytold/pdfcraft/main/assets/app-icon/hicolor/64x64/apps/ai.storyteller.pdfcraft.png" alt="" width="32" height="32"> | **PdfCraft** | Reading, organizing and protecting PDFs | [GitHub](https://github.com/storytold/pdfcraft) | [Website](https://getartcraft.com/apps/pdfcraft) |
| <img src="https://raw.githubusercontent.com/storytold/effectcraft/main/assets/app-icon/hicolor/64x64/apps/ai.storyteller.effectcraft.png" alt="" width="32" height="32"> | **EffectCraft** | Motion graphics and visual effects | [GitHub](https://github.com/storytold/effectcraft) | [Website](https://getartcraft.com/apps/effectcraft) |
| <img src="https://raw.githubusercontent.com/storytold/designcraft/main/assets/app-icon/hicolor/64x64/apps/ai.storyteller.designcraft.png" alt="" width="32" height="32"> | **DesignCraft** | Page layout and publishing | [GitHub](https://github.com/storytold/designcraft) | [Website](https://getartcraft.com/apps/designcraft) |
| <img src="https://raw.githubusercontent.com/storytold/gridcraft/main/assets/app-icon/hicolor/64x64/apps/ai.storyteller.gridcraft.png" alt="" width="32" height="32"> | **GridCraft** | Spreadsheets and data | [GitHub](https://github.com/storytold/gridcraft) | [Website](https://getartcraft.com/apps/gridcraft) |
| <img src="https://raw.githubusercontent.com/storytold/deckcraft/main/assets/app-icon/hicolor/64x64/apps/ai.storyteller.deckcraft.png" alt="" width="32" height="32"> | **DeckCraft** | Presentations and slide shows | [GitHub](https://github.com/storytold/deckcraft) | [Website](https://getartcraft.com/apps/deckcraft) |
| <img src="https://raw.githubusercontent.com/storytold/cadcraft/main/assets/app-icon/cadcraft-64.png" alt="" width="32" height="32"> | **CADCraft** | Computer-aided design and drafting | [GitHub](https://github.com/storytold/cadcraft) | [Website](https://getartcraft.com/apps/cadcraft) |
| <img src="https://raw.githubusercontent.com/storytold/soundcraft/main/assets/app-icon/hicolor/64x64/apps/ai.storyteller.soundcraft.png" alt="" width="32" height="32"> | **SoundCraft** | Recording, editing and mixing audio | [GitHub](https://github.com/storytold/soundcraft) | [Website](https://getartcraft.com/apps/soundcraft) |
| <img src="https://raw.githubusercontent.com/storytold/wordcraft/main/assets/app-icon/hicolor/64x64/apps/ai.storyteller.wordcraft.png" alt="" width="32" height="32"> | **WordCraft** | Writing and document design | [GitHub](https://github.com/storytold/wordcraft) | [Website](https://getartcraft.com/apps/wordcraft) |
| <img src="https://raw.githubusercontent.com/storytold/figcraft/main/assets/app-icon/hicolor/64x64/apps/ai.storyteller.figcraft.png" alt="" width="32" height="32"> | **FigCraft** | Interface design, components and prototypes | [GitHub](https://github.com/storytold/figcraft) | [Website](https://getartcraft.com/apps/figcraft) |

And [**ArtCraft**](https://getartcraft.com/) itself, our AI image and video studio for artists who want real control.

<br>

<p align="center">
  <a href="https://discord.gg/artcraft"><img alt="Join the ArtCraft community on Discord" src="https://img.shields.io/badge/Join%20us%20on%20Discord-5865F2?style=for-the-badge&logo=discord&logoColor=white" height="40"></a>
</p>

<h3 align="center">Come make things with us</h3>

<p align="center">
  Our Discord is where artists of every kind hang out: people who paint, shoot, draw, cut film,
  set type, make beats, and people still figuring out what they like to make. Share what you're
  working on, ask for help, tell us what's broken, or tell us what you wish these tools could do.
  Whatever your medium and however long you've been at it, you're welcome here.
</p>

<p align="center">
  <a href="https://discord.gg/artcraft"><b>discord.gg/artcraft</b></a> ·
  <a href="https://getartcraft.com/">getartcraft.com</a> ·
  <a href="https://getartcraft.com/apps">The Crafting Apps</a> ·
  <a href="https://getartcraft.com/apps/loopcraft">LoopCraft</a>
</p>

## License and credits

LoopCraft is dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
Copyright (c) 2026 ArtCraft Team and the LoopCraft contributors. Required notices are in [NOTICE](NOTICE).

Bundled fonts, icons, images and other assets keep their own open licenses; each one is listed
with its author, source and license in [ATTRIBUTION.md](ATTRIBUTION.md).

LoopCraft ships no samples: its drum sounds are synthesised, and the demo songs are original
compositions written for it. Audio decoding uses the [Symphonia](https://github.com/pdeljanov/Symphonia)
decoders (MPL-2.0); the interface is built with [egui](https://github.com/emilk/egui) and set in [Roboto Condensed](https://fonts.google.com/specimen/Roboto+Condensed) (SIL OFL 1.1),
with the [craft-fonts](https://github.com/storytold/craft-fonts) faces (SIL OFL 1.1) for other scripts in builds made with them.
Atomic saves, quitting the platform's way and the window frame come from the shared Crafting Apps libraries, [craft-libs](https://github.com/storytold/craft-libs).

The ArtCraft name, wordmark and logos in [`docs/brand/`](docs/brand/) are trademarks of the
ArtCraft Team and are not covered by this license. They may be used only unmodified, and only as
part of this repository and LoopCraft, under [`docs/brand/LICENSE-brand.txt`](docs/brand/LICENSE-brand.txt).
Forks and modified versions must remove them.

<sub>FL Studio and Image-Line are trademarks or registered trademarks of Image-Line NV. LoopCraft is an independent, open-source project and is not affiliated with, sponsored by or endorsed by Image-Line; these names are used only to describe the workflows it is compatible with.</sub>

<p align="center">
  <a href="https://getartcraft.com/"><img alt="ArtCraft" src="docs/brand/artcraft-mark.png" width="28"></a><br>
  <sub>Made by the <a href="https://getartcraft.com/">ArtCraft</a> team and community.</sub>
</p>
