# Files

What you can do here: open the demo songs, save and reopen projects, keep versions and backups, start from templates,
pack a project with its samples, import MIDI and audio, and export the song as audio, stems or
MIDI.

## Projects

A project is one `.loopproj` file (JSON inside). It holds everything except the audio files it
uses, which it refers to by path.

| File menu | Key | What it does |
|---|---|---|
| New | <kbd>Ctrl</kbd>+<kbd>N</kbd> | An empty project with four drum channels |
| New from template ▸ | | An empty project or one of the [starter templates](#templates) |
| Open… | <kbd>Ctrl</kbd>+<kbd>O</kbd> | |
| Recent ▸ | | The ten projects last opened or saved, newest first. One whose file is gone is dimmed: choosing it takes it off the list. **Clear list** empties it |
| Save | <kbd>Ctrl</kbd>+<kbd>S</kbd> | Asks for a place the first time |
| Save as… | <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd> | |
| Save new version | <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>S</kbd> | Saves beside the project under the next number: `song.loopproj`, then `song_2.loopproj` |
| Revert to saved | | Throws away the changes since the last save |
| Demo songs ▸ | | One of the four built-in [demo songs](#demo-songs) |
| Save as template… | | Keeps the project as a named template |
| Exit | <kbd>Alt</kbd>+<kbd>F4</kbd> | Asks first if there are unsaved changes or a render is still running |

New, Open, Recent, Revert, the demo songs and the templates replace the open project. So do a
project file dropped on the window (or opened from the [browser](browser.md)) and a backup opened
from File settings. With unsaved changes each of them asks first: **Save** (and then goes ahead,
unless the save was cancelled), **Don't save** or **Cancel**.

**Options ▸ General settings ▸ Reopen last project** starts LoopCraft on the project you last
opened or saved instead of a new one (off unless you switch it on; a project given on the command
line still wins).

Audio that LoopCraft itself makes for a project (recorded takes, rendered patterns, audio edits)
goes into a `recordings` folder beside the project file. Until the project has been saved once, it
goes into the user data folder instead, so save early.

## Backups and recovery

- **Backups.** Each save keeps the version it replaces, in the backup folder, named with the
  project's name and the time. **Options ▸ File settings** shows the folder, sets how many are kept
  for each project (ten unless you change it) and lists them, newest first; click one to open it as
  a new, unsaved project.
- **Recovery copy.** While a project has unsaved changes, a copy is written to the user data folder
  every fifteen seconds (the interval is in the same window). A save, a clean exit or a new project
  removes it. If it is still there at the next start, LoopCraft offers to recover it.

## Demo songs

**File ▸ Demo songs** opens one of four songs. Each is built by LoopCraft from its own synthesised
instruments (there is not a sample in them), opens in song mode, and is yours to take apart: they
are the quickest way to see how a feature is used.

| Song | What it is | What to look at |
|---|---|---|
| First Light | 16 bars in A minor at 126 BPM | Step-sequenced drums, a bass, chords, a lead and an arpeggio; an effect chain on every mixer track |
| After Hours | House: 24 bars in C minor at 124 BPM | The Drum Machine; the Bass Line with accents and slide notes, ducked by the kick through a sidechained Compressor; a pad pumping through the Volume Shaper; note echoes on the Stab channel; an automation clip that opens the pad's filter |
| Rainy Window | A swung lo-fi beat: 16 bars in C major at 86 BPM | Swing; the Lo-Fi effect on drums and keys; the String Ensemble; pink noise from Noise & Tone as vinyl hiss; a reverb on a send |
| Tide Pools | Ambient in 6/8: 24 bars in E minor at 100 BPM | A time signature other than 4/4; a channel arpeggiator with a second instrument layered under it; the Wavetable and Additive synths; a Convolution Reverb on a send; two automation clips that are LFOs and one that fades the master |

The three newer songs end in a Maximizer or a Limiter on the master with its ceiling at -1 dB, and
their mixes stay under full scale without it.

From the command line, `loopcraft --demo` opens First Light and `loopcraft --demo tide-pools` (or
`after-hours`, `rainy-window`) one of the others; `loopcraft-cli` takes the same. The command is
`file.openDemo` with a `name`; `file.demos` lists them.

## Templates

**File ▸ New from template** starts a project from a layout. Besides **Empty** there are six
starters:

| Template | What you get |
|---|---|
| Drum machine + bass | A Drum Machine and a Bass Line on their own mixer tracks, with one bar of drums and bass to change |
| Four-track beat | Drums, bass, chords and lead: a channel, a pattern, a playlist track and a mixer track for each, and one bar of drums |
| Synth sketch | A pad, keys, a lead and a bass to play, with sends to a reverb and a delay bus |
| Recording session | Playlist and mixer tracks named for vocals, guitar, keys and a room microphone, with a gate and a compressor where they help, a Tuner on the guitar and a reverb to sing to. **Options ▸ Record audio input** is switched on as it opens (see [Recording](recording.md)) |
| Mixing | Eight named and coloured mixer tracks with a Parametric EQ and a Compressor each, sends to a reverb and a delay bus, and a master chain |
| Empty with master chain | Nothing but a Parametric EQ, a Compressor, a Maximizer and a Loudness Meter on the master |

They start at the tempo of a new project. The ones with a master chain end in a Limiter or a
Maximizer with its ceiling at -1 dB.

**File ▸ Save as template…** asks for a name and keeps the open project as a template of your own,
in a `templates` folder in the user data folder. Open it with the command `file.newFromTemplate`
and its name (`file.templates` lists every template); one of yours with the name of a starter is
the one that command opens.

## Packages

**File ▸ Export ▸ Zipped loop package…** writes one `.zip` with the project and the samples it
uses. **File ▸ Open zipped loop package…** unpacks the samples into a folder beside the zip (named
after it, ending `_unpacked`) and opens the project unsaved: save it where you want to keep it.

**File ▸ Export ▸ Project data files…** copies the project's samples into a folder without zipping.

## Import

- **File ▸ Import ▸ MIDI file…** adds a channel for each track of the file and a pattern with its
  notes, and takes its tempo.
- **File ▸ Import ▸ Audio file…** adds a Sampler channel with the file. It reads WAV, AIFF, FLAC,
  MP3, Ogg Vorbis, AAC/M4A, ALAC and CAF.

## Export

**File ▸ Export ▸ WAV file…** (<kbd>Ctrl</kbd>+<kbd>R</kbd>), **FLAC file…**, **MP3 file…**,
**MIDI file…** and **All channels as WAV files…** open the export dialog set up for that kind of
file. **Export…** then asks where to save, closes the dialog and renders in the background: you
can go on working, and playing, while it does (see [Renders in the background](#renders-in-the-background)).
A name typed without an extension gets the format's (`.wav`, `.flac`, `.mp3`, `.mid`).

![The export dialog set to a 24 bit WAV of the full song](images/export-dialog.png)

| Option | Choices | Notes |
|---|---|---|
| Format | WAV, FLAC, MP3, MIDI | WAV and FLAC hold the sound exactly; MP3 is a small copy; MIDI holds the notes |
| Range | Full song, Pattern, Loop region | The loop region must be set in the playlist first |
| Files | One file, Mixer tracks, Channels | With tracks or channels you choose a folder and get one numbered file each: `01 Kick.wav`, `02 Clap.wav`… |
| Sample rate | 44.1, 48, 88.2, 96 kHz | MP3: 44.1 or 48 kHz |
| Bit depth | 16 bit, 24 bit, 32 bit float | FLAC: 16 or 24. MP3 shows **Bitrate** instead: 128, 160, 192, 256 or 320 kbit/s |
| Dither | on, off | A trace of noise that hides the rounding to 16 bits |
| Tail | Cut at the end, Ring out, Wrap to the start | What happens to sound past the last bar. Wrap mixes it into the start for a seamless loop |
| Longest tail | 1, 2, 4, 8, 16 s | A ringing tail ends at silence, or after this long |
| Normalise | Off, 0, -0.3, -1, -3 dB | Brings the peak to that level |
| Master effects | on, off | Off bypasses the effects on the master |

The line at the bottom gives the length and an estimate of the size. Export uses the same code as
playback, so the file is what you heard.

### Renders in the background

An export, a pattern render and a consolidation of clips (see [Playlist](playlist.md#the-clip-menu))
do not hold the window. While one runs, a strip in the lower right corner of the workspace shows it:

| In the strip | What it tells |
|---|---|
| The bar and the line above it | How far the render is, what it is at (**Rendering 42%**, **Encoding MP3**, **Writing**) and how long it has taken |
| **Cancel** | Stops the render. Nothing is written, a file that was there before is as it was, and the project is left alone |
| **… : done** | The render has ended: the folder it wrote to, with **Show in file manager** (not in the web app). It goes away after twenty seconds, or with **Dismiss** |
| **… failed** | Why, until you dismiss it |

A render works on the project as it was when it started: what you change meanwhile is not in the
file. Several can run at once (eight at most). A file appears under its name only when the whole
export is done (until then it is written beside its place under a name ending `.tmp`), so a stems
folder is never half filled.

New, Open and the other items that replace the project, and Exit, ask first while a render runs:
**Wait** (go ahead when it is done), **Cancel job** (stop it and go ahead) or **Keep working**. A
pattern render or a consolidation that is still running when its project is closed is stopped: its
audio has nowhere to go. An export has what it needs and carries on.

Two more ways to make audio from the project:

- **Patterns ▸ Quick render as audio clip** and **Render as audio clip**
  (<kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>C</kbd>) render the selected pattern to a WAV and place it in
  the playlist as an audio clip.
- **Patterns ▸ Render and replace** (<kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>R</kbd>) also swaps the
  pattern's clips in the playlist for the audio.

Both render in the background too: the clip arrives, as one undo step, when the render is done.

**Tools ▸ Purge unused audio clips** removes sampler channels that were made for audio clips and no
longer have any.

## Known limits

- Your own templates are not listed in the **New from template** menu: they open by command.
- The demo songs and the starter templates were checked by rendering them and measuring the result
  (length, level, a hit on every downbeat, every note in key and on the grid), not by ear.
- No Ogg Vorbis export.
- A render that is cancelled while it encodes or writes a file stops when that file is done, not in
  the middle of it. Closing LoopCraft waits that long.
- The strip of background renders was looked at in the headless harness, where a frame is the clock;
  renders on a worker thread are covered by tests, not watched in a window.
- A MIDI export uses only the range (full song or pattern); the audio options do not apply to it.
- SoundFonts and sliced loops are not yet packed into zipped packages.
- A project refers to samples by path: move the files and the Sampler shows "not found — click to
  replace".
- The file pickers were not exercised for this manual: saving, opening, importing and exporting
  were run with paths given directly.
- The list of recent projects is kept by the desktop app only: a headless run (the CLI, the MCP
  server) leaves it alone.
