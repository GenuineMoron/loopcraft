# Roadmap

LoopCraft aims to do what FL Studio does, with the same windows, menus and workflow, written from
scratch in Rust. This is where it stands. It is early: the foundation is in place and makes music,
and most of the breadth is still ahead.

| | Milestone | State |
|---|---|---|
| M0 | Skeleton: crates, document model, command engine with undo, `cargo xtask` gates | Done |
| M1 | Audio engine: voices, mixer, insert effects, real-time output and offline render sharing one code path | Done |
| M2 | The shell: toolbar, browser, channel rack with step sequencer, piano roll, playlist, mixer, plugin editors | Done (first pass; see "What's thin" below) |
| M3 | Built for agents: MCP server, command-line tool, control channel with pointer, keyboard and screenshots | Done |
| M4 | Piano roll depth: selection, copy/paste, tools (paint, slice, mute), quantise, chords, scales, slides, note properties | Not started |
| M5 | Playlist depth: audio clips with waveforms, automation clips, tools, markers, time selection, loop regions, track grouping | Audio clips play; the rest not started |
| M6 | Mixer depth: routing and sends, sidechain, more effects (parametric EQ, chorus, flanger, phaser, multiband, convolution reverb), presets | Not started |
| M7 | Instruments: sampler depth (loop points, time-stretch, slicing), FM, subtractive, wavetable and additive synths, multisample player (SoundFont 2), drum pads | Sampler, Triple Osc, Drum Synth, Pluck, FM Synth, Super Saw |
| M8 | Files: project package with samples, MIDI import/export, FLAC/MP3/Ogg export, stems, templates, backups and crash recovery | WAV and MIDI export; import of MIDI and of WAV, AIFF, FLAC, MP3, Ogg, AAC, ALAC, CAF |
| M9 | Recording: audio and MIDI input, metronome, count-in, loop recording, typing keyboard, controller linking | Metronome, typing keyboard, note recording into the playing pattern; no audio or MIDI-device input yet |
| M10 | Automation: automation clips, LFO and envelope controllers, link any parameter, event editor | Automation clips for channel and mixer volume and pan, effect mix and effect parameters, with point editing in the playlist; no controllers, tempo or instrument-parameter automation yet |
| M11 | Browser depth: file tree, sample preview, drag and drop, search, presets, plugin database | Project and plugin lists only |
| M12 | Third-party plugins: CLAP hosting first (open standard), then VST3 | Not started |
| M13 | The web app (WebAssembly, Web Audio) | Core crates build for wasm32; no web shell yet |
| M14 | Releases: signed installers for Windows, macOS, Linux, FreeBSD and the web build | Not started |
| M15 | Settings, themes, keyboard shortcut editor, localisation, accessibility | Not started |

## How far from full parity

Measured where we can, estimated honestly where we can't.

- **Menu breadth: see [docs/parity.md](docs/parity.md)** (about one in three catalogued menu actions is
  live). `cargo xtask parity` regenerates it; a test keeps it from going down.
- **Overall: roughly 6% (estimate).** FL Studio is one of the largest creative applications there is:
  over a hundred instruments and effects, a deep piano roll, audio recording and editing, automation
  everywhere, time-stretching, third-party plugin hosting, and twenty-five years of workflow detail.
  LoopCraft today is a working core: you can program drums, write melodies, arrange a song, mix it
  with effects and export it, by hand or through an agent. That is the first few percent of the
  surface, and the part everything else stands on.
- **Real use: not yet.** A producer could sketch a beat; they could not finish a record. The first
  blockers are audio recording, automation, sample handling in the browser, and plugin hosting.

### What's thin in what exists

- The channel rack shows one bar of steps; the piano roll has no selection, clipboard or tools yet.
- The real-time engine takes a lock on the audio thread and allocates when notes start; fine on a
  desktop, not yet hard real-time.
- Fidelity against the incumbent is unmeasured: no test compares our output with theirs.
- Only Windows has been run by hand so far.

## Effort estimate

Roughly **450 to 650 wall-clock hours of Claude Opus 5.5 agent work** to reach broad feature parity
(every catalogued menu action live, every instrument and effect family covered, recording,
automation, plugin hosting, all release targets), based on what the sibling Crafting Apps needed
for comparable breadth. Reaching *professional* parity (fidelity measured against the incumbent,
real-user reliability on every platform, a plugin ecosystem) is open-ended beyond that and depends
on people using it and telling us what breaks.

## Where we're going next

In priority order:

1. Piano roll and playlist depth (M4, M5): the editors people live in.
2. Automation and recording (M9, M10): the two things a sketch needs to become a track.
3. Instruments and effects breadth (M6, M7), with presets.
4. Files and interchange (M8): MIDI in and out, compressed export, project packages.
5. Releases on every platform and the web app (M13, M14).
6. Third-party plugin hosting (M12).

Come tell us what matters most to you on [Discord](https://discord.gg/artcraft).
