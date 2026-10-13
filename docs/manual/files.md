# Files

What you can do here: save and reopen projects, keep versions and backups, start from templates,
pack a project with its samples, import MIDI and audio, and export the song as audio, stems or
MIDI.

## Projects

A project is one `.loopproj` file (JSON inside). It holds everything except the audio files it
uses, which it refers to by path.

| File menu | Key | What it does |
|---|---|---|
| New | <kbd>Ctrl</kbd>+<kbd>N</kbd> | An empty project with four drum channels |
| New from template | | A project from one of your templates, or the empty one |
| Open… | <kbd>Ctrl</kbd>+<kbd>O</kbd> | |
| Save | <kbd>Ctrl</kbd>+<kbd>S</kbd> | Asks for a place the first time |
| Save as… | <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd> | |
| Save new version | <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>S</kbd> | Saves beside the project under the next number: `song.loopproj`, then `song_2.loopproj` |
| Revert to saved | | Throws away the changes since the last save |
| Open demo project | | The built-in demo song |
| Save as template… | | Keeps the project as a named template |
| Exit | <kbd>Alt</kbd>+<kbd>F4</kbd> | Asks first if there are unsaved changes |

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

## Templates

**File ▸ Save as template…** asks for a name. The template then appears under **File ▸ New from
template**. Templates live in a `templates` folder in the user data folder.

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
file. **Export…** then asks where to save.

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

Two more ways to make audio from the project:

- **Patterns ▸ Quick render as audio clip** and **Render as audio clip**
  (<kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>C</kbd>) render the selected pattern to a WAV and place it in
  the playlist as an audio clip.
- **Patterns ▸ Render and replace** (<kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>R</kbd>) also swaps the
  pattern's clips in the playlist for the audio.

**Tools ▸ Purge unused audio clips** removes sampler channels that were made for audio clips and no
longer have any.

## Known limits

- No Ogg Vorbis export.
- A MIDI export uses only the range (full song or pattern); the audio options do not apply to it.
- SoundFonts and sliced loops are not yet packed into zipped packages.
- A project refers to samples by path: move the files and the Sampler shows "not found — click to
  replace".
- <kbd>Esc</kbd> does not close the export dialog; use **Cancel**.
- The file pickers and dropping files on the window were not exercised for this manual: saving,
  opening, importing and exporting were run with paths given directly.
