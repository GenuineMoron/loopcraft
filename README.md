<p align="center">
  <a href="https://getartcraft.com/">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="docs/brand/artcraft-logo-white.png">
      <img alt="ArtCraft" src="docs/brand/artcraft-logo.png" width="200">
    </picture>
  </a>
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
  <img alt="LoopCraft with its demo song open: the browser on the left, the channel rack with its step sequencer over the mixer, and the playlist with coloured pattern clips across fourteen bars under its song overview" src="docs/images/loopcraft-hero.png">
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

LoopCraft is young. Here is what you can actually do with it right now, and nothing we hope to do later.

- **Program drums** in the channel rack's step sequencer, up to four bars a row, with swing, per-channel
  mute, solo, volume, pan and mixer routing, step fills, a graph editor for each step's velocity,
  pan, pitch and shift, drag-painting, rotate and randomise, and channels you can rename, clone and drag
  into a new order. Select several channels (Ctrl+click and Shift+click the lights beside the names) to
  mute, colour, route, move, clone, layer or delete them together, file channels into named groups and show
  one group at a time, and set a pattern to 1, 2, 4 or 8 bars or let it follow its notes. A light on each
  row shows the channel playing, and the wheel over the routing box moves it to the next mixer track.
  Every instrument's window opens on its channel's settings: cut groups (a closed hat chokes the open one),
  mono with portamento, a polyphony limit, an arpeggiator, note echoes, swing share, time shift, transpose,
  key range and velocity response; and a channel can layer others, playing them with every note it gets.
- **Start from the welcome window:** a new project, a starter template, a recent project or a demo
  song, one click each. Keep patterns in order from the pattern selector: drag to reorder, and rename,
  colour, clone, merge, split by channel or delete from the right-click menu.
- **Write melodies and chords** in the piano roll: draw, paint, delete, mute, select and slice tools;
  a chord and scale-run stamp for the draw tool, previewed under the pointer; rubber-band selection
  and a time selection on the ruler, with cut, copy, paste and duplicate; a Tools menu with quantise,
  legato, staccato, chords, arpeggios, strum, chop, thin out, glue, flip, transpose, randomise,
  humanise and scale levels, each with its settings; the scale tinted on the keys, to limit notes to
  or to snap to as you draw; slide notes that glide the held note to a new pitch; a properties
  dialog for one note or many; velocity, pan and fine pitch per note in the lane underneath, with an
  LFO to shape them; other channels as ghost notes you can click through to; zoom to the pattern or
  the selection, and key rows of any height.
- **Play it in:** the computer keyboard is a two-octave piano for the selected channel, and MIDI
  keyboards play it too, as does the on-screen Touch controller. Right-click a knob or fader to link it
  to a knob on your MIDI controller. Arm Record and
  what you play lands in the looping pattern, on the grid. A metronome and tap tempo keep time.
- **Record audio:** turn on audio input and Record captures a take from your input device, saved as a
  WAV beside the project and placed in the playlist where it was played: moved earlier by the
  devices' latency, with a round-trip measurement for what they do not report. Arm a track for the
  take, punch in and out, stack a take per loop pass and pick the best, choose input channels, and
  monitor the input through a mixer track. A count-in, start on the first note, loop recording, step
  entry, and a score log that remembers what you just played.
- **Edit audio:** open a sampler's sample in the audio editor (the Edit key on its waveform, or an audio
  clip's menu) to select part of it, scrub and audition it, and cut, copy and paste (also between samples),
  trim, insert silence, fade along five shapes, reverse, normalise to a peak or to LUFS, gate, trim silent
  ends, time-stretch or pitch-shift a selection, run any effect over it, convert the rate, draw samples
  with a pencil or repair a click, and draw a gain envelope. See it as a waveform or a spectrogram, with
  markers, a bars ruler and the level of the selection; find its tempo. The editor keeps its own undo,
  and Apply writes one new WAV beside the project, so your own files are never changed and undo brings
  the old sound back. A folder's files can be processed in one go from the browser. Audio clips have
  their own gain, fades (straight, equal power or S-curve; drag the handles at their top corners), reverse, pitch and
  time-stretch (Shift-drag the end), crossfade into each other, slip under their edges (Ctrl+Alt-drag), and can be
  chopped at their transients or stripped of silence.
- **Arrange a song** in the playlist: place patterns and audio clips (drawn with their waveforms), drag
  them between tracks, resize them from either edge (Alt leaves the grid), Shift-drag a copy, Ctrl-click
  to slice, insert or delete space, and drop named time markers on the ruler (a marker can loop the song back or end it), and change the time signature and the tempo along the song in a lane under the ruler. Draw, paint, delete, mute,
  slice and select tools; select clips to move, duplicate, mute, cut, copy and paste them together;
  Ctrl-drag the ruler to loop a region. Shift-drag the ruler to select a stretch of time, then cut, copy,
  paste or delete it (clips across its edges are cut there and the song closes up or opens), fill it
  with silence or loop it. A track's menu renames, colours, mutes, solos, inserts, deletes and moves
  it, and sets it to one of three heights; scroll bars, zoom to fit and zoom to selection keep a long
  song in hand.
- **Perform it live:** Tools ▸ Macros ▸ Prepare for performance mode turns the playlist into pads: launch
  its clips, switch between them on the next beat or bar, fire a whole column as a scene, stop tracks,
  let a clip loop, play once, retrigger or play only while held, launch from a MIDI controller, and
  record the jam back into the playlist as one undo step.
- **Automate:** right-click a mixer fader, any knob of an instrument or effect, or the tempo for an
  automation clip, or make one for any channel or mixer volume, pan or effect mix, a send or sidechain
  level, an effect's switch, a channel's pitch or one of its note settings (the last tweaked parameter
  always has one in the Add menu). Place it in the playlist, click to add points, drag them, and
  playback follows the curve for as long as the clip lasts (a tempo curve moves the song and its export;
  an instrument knob moves inside a held note on the oscillator synths, from note to note on the others). Drag the handle in the middle of a stretch to bend it, and
  right-click a point for the stretch's shape (single curve, hold, smooth, half sine, stairs, pulse), to
  type its level in the target's own units, or to copy and paste it. Double-click a clip for the
  automation editor: the curve at full size with a pencil, a line tool and a selection that moves as one,
  snap, and keys to simplify, scale, flip, copy and paste. A clip's properties add an LFO on top of the
  drawn curve (sine, triangle, saw, square or random hold, timed by the song or in Hz), heard the same on
  every pass and in the export. With Options ▸ Record automation on, Record armed and the song playing,
  moving a fader or knob writes its curve, thinned to a point a sixteenth, as one step to undo.
- **Mix** on a master and as many insert tracks as the song needs (twenty to start with; add, delete and move
  them): faders with fine steps, pan, mute, solo, meters with a peak-hold readout that stays red after a clip,
  ten effect slots each, sends from any track to any other, sidechain compression keyed from another track, and
  delay compensation that keeps the tracks in time when an effect looks ahead.
  Cables along the foot of the mixer show where the selected track goes. Drag an effect up or down its rack,
  set its dry/wet mix on the slot, replace it, load a preset or copy it to another slot; copy a whole track's
  state to another, or save it to a `.loopmix` file. Strips come compact, wide, or large with tall meters, and
  the master stays in view while the rest scroll.
- **Sixteen instruments** (sampler with regions, crossfaded loops, tempo-synced time-stretch, and an envelope, filter, LFO and pitch envelope per note, three-oscillator synth, drum synth,
  a bass line synth with a resonant ladder filter, accents and slides, an analog-style drum machine with eleven
  pieces across the keys, drum pads that play sixteen of your own samples with a level, pan, tuning, region and
  choke group each, plucked string, FM synth, super saw, wavetable synth, additive synth, SoundFont 2 player,
  a slicer that chops a loop at equal parts or at its hits and lays the slices out as notes, a granular synth that
  plays clouds of grains from a sample, a string ensemble, and a noise and tone generator for testing)
  and **thirty-three effects** (reverb, a convolution reverb with synthesised rooms, halls, plates and springs,
  ping-pong delay, equalizer, five-band parametric EQ with a draggable curve, compressor, three-band multiband
  compressor, noise gate, transient shaper, limiter, filter, distortion with soft, tube and hard curves, chorus,
  flanger, phaser, vibrato, pitch shifter, frequency shifter, bitcrusher, ring modulator, tremolo, tempo-synced
  auto-pan, a stereo imager with width, pan, phase and mono bass, a volume shaper that ducks, gates and pumps in time
  with the song, a stutter with beat repeat, tape stop and reverse, a vocoder, a vowel filter, lo-fi with wow, flutter,
  hiss and crackle, a maximizer with look-ahead, a peak controller that lets one track's level move any knob, a spectrum analyser, a loudness meter (LUFS and true peak) and a tuner), each with
  factory presets.
- **Browse your sounds:** add folders to the browser, click a file to hear it, double-click to load it,
  search everything with Ctrl+F and star your favourites. Drag things out of it: an audio file or a
  SoundFont onto the channel rack (onto a sampler's row to replace its sample, between two rows for a new
  channel), an audio file onto the playlist for a clip where you let go, a pattern onto the playlist, an
  instrument onto the rack and an effect onto a mixer track.
  The sampler reads WAV, AIFF, FLAC, MP3, Ogg Vorbis, AAC/M4A, ALAC and CAF.
- **Files:** save and reopen projects, or pack one with its samples into a single zip. Export WAV,
  FLAC or MP3 (the same code as playback, so the file is what you heard), stems per mixer track or channel, or MIDI, from an export dialog with sample rate, bit depth or bitrate, dither,
  tail and normalise options. Exports and bounces render in the background, with progress and Cancel, while you
  go on working; a cancelled one leaves no file. Consolidate clips of the playlist to one audio clip in place (with a tail for what rings on), or freeze a whole
  track to audio and unfreeze it later; import
  audio, and MIDI files as a new project, as added channels or into a pattern (each track on a synth of its General MIDI family or a SoundFont,
  drums on the Drum Machine, the tempo map, time signature and markers kept, the sustain pedal played out), and write the song back to a MIDI file that
  returns note for note; drop files on the window. Render a pattern to an audio clip, and start new projects
  from six starter templates or your own. Four demo songs show how it is all used.
- **Nothing lost:** undo everything, or jump to any step in the history list; unsaved work is kept in a recovery copy and offered back after a
  crash; closing asks before discarding changes.
- **Find anything:** a plugin picker (F8), a project picker, time signatures, a performance monitor,
  and toolbars you can trim.
- **Settings** for audio devices, buffer size and sample rate, autosave, interface scale, MIDI inputs and your own keyboard shortcuts, remembered
  between runs. **Three themes**, and a tiled desk whose windows also float, or windows that float over the workspace or fill it.
- **Keyboard and screen readers:** Tab, the arrows and Ctrl+F6 reach every control, with a ring on the one that has the keyboard; knobs and
  faders turn from the arrow keys; every control tells a screen reader its role, name, state and value. High contrast and reduce motion in
  the settings. How far it goes: [docs/accessibility.md](docs/accessibility.md).
- **Drive it without touching it:** a command-line tool, an MCP server and a control channel that can
  press any button in the window.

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
  <img alt="LoopCraft in its light theme: the same tiled desk on light grey panels with dark lettering and an olive accent" src="docs/images/light-theme.png" width="80%">
  <br>
  <sub><b>Three themes.</b> Charcoal by default, Dark for late nights, Light for bright rooms: Options ▸ Theme settings or Options ▸ Next theme. The desk is tiled; a window floats from its title bar, and View ▸ Layout ▸ Tiled switches to windows that float over the workspace or fill it.</sub>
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
Ogg export, third-party plugin hosting, and published installers and a hosted web app. [ROADMAP.md](ROADMAP.md) has the milestones and our estimate of the distance;
[docs/parity.md](docs/parity.md) is a generated list of which menu actions exist.

If something on that list matters to you, [tell us](https://discord.gg/artcraft). It changes what we
build next.

## Downloads

There are no installers yet. Until the first release, build from source as above. When releases
start they will be on the [LoopCraft page](https://getartcraft.com/apps/loopcraft) and under
[GitHub releases](https://github.com/storytold/loopcraft/releases), for Windows, macOS, Linux,
FreeBSD and the web.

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
decoders (MPL-2.0); the interface is built with [egui](https://github.com/emilk/egui) and set in [Roboto Condensed](https://fonts.google.com/specimen/Roboto+Condensed) (SIL OFL 1.1).

The ArtCraft name, wordmark and logos in [`docs/brand/`](docs/brand/) are trademarks of the
ArtCraft Team and are not covered by this license. They may be used only unmodified, and only as
part of this repository and LoopCraft, under [`docs/brand/LICENSE-brand.txt`](docs/brand/LICENSE-brand.txt).
Forks and modified versions must remove them.

<sub>FL Studio and Image-Line are trademarks or registered trademarks of Image-Line NV. LoopCraft is an independent, open-source project and is not affiliated with, sponsored by or endorsed by Image-Line; these names are used only to describe the workflows it is compatible with.</sub>

<p align="center">
  <a href="https://getartcraft.com/"><img alt="ArtCraft" src="docs/brand/artcraft-mark.png" width="28"></a><br>
  <sub>Made by the <a href="https://getartcraft.com/">ArtCraft</a> team and community.</sub>
</p>
