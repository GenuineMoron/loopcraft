# Troubleshooting

What you can do here: get sound out, find where LoopCraft keeps its files, and get work back after
a crash. The folder names and behaviour below are taken from the code; the device advice was not
tested on hardware.

## No sound

Work down the list.

1. **Is it playing what you think?** The transport reads **PAT** or **SONG**. In song mode an empty
   playlist plays nothing; press <kbd>L</kbd>.
2. **Is anything muted or soloed?** Check the lights in the channel rack, on the playlist's tracks
   and in the mixer. A solo anywhere silences the rest.
3. **Is the master up?** The slider in the toolbar is the master volume.
4. **Does the channel reach the master?** Select its mixer track: the light at the foot of the
   master strip is its route to the master.
5. **Is a sample missing?** A Sampler whose file has moved shows "not found — click to replace" on
   its waveform bar and is silent.
6. **Is the output open?** **Options ▸ Audio settings** says which device is open, or "No audio" and
   why. Pick another output device, press **Rescan devices** after plugging one in, and try
   **Test tone**: it plays a short note on the selected channel.
7. **Crackle?** Raise the buffer size on the same tab. Smaller is more immediate, larger is safer.
8. The scope and the voice count at the right of the toolbar show whether the engine is producing
   sound at all. If they move and you hear nothing, the problem is after LoopCraft: the device or
   the system's volume.

## MIDI keyboard does nothing

- Switch its port on under **Options ▸ MIDI settings**; **Rescan devices** after plugging it in. A
  port that is switched on but unplugged is shown as "not connected".
- It plays the channel selected in the rack.
- Its knobs do nothing until you [link them](automation.md#midi-controller-links), and
  **Options ▸ Enable MIDI remote control** must be on.

## After a crash

While a project has unsaved changes, LoopCraft keeps a recovery copy and refreshes it every fifteen
seconds (set under **Options ▸ General settings**). If the app did not close cleanly, the next start
asks **Recover your work?** with **Recover** and **Discard**. Recovered work opens as an unsaved
project: save it.

Each save also keeps the version it replaced as a backup. **Options ▸ File settings** lists them,
newest first; click one to open it.

## Where files live

The **user data folder**:

| System | Folder |
|---|---|
| Windows | `%LOCALAPPDATA%\LoopCraft` |
| macOS | `~/Library/Application Support/LoopCraft` |
| Linux, FreeBSD | `$XDG_DATA_HOME/loopcraft`, else `~/.local/share/loopcraft` |

**Options ▸ File settings** shows it and opens it in the file manager. **Help ▸ Diagnostics**
reports it too.

| In it | What it is |
|---|---|
| `prefs.json` | Settings, shortcuts, theme |
| `library.json` | The browser's folders and favourites |
| `autosave.loopproj` | The recovery copy, present only while there is unsaved work |
| `backups` | Earlier saves of each project (the folder can be changed in File settings) |
| `templates` | Your templates |
| `presets` | [Your presets](instruments.md#your-own-presets), a folder per plugin |
| `recordings` | Takes, rendered patterns and audio edits of projects that were never saved |

Beside each saved project file: a `recordings` folder with that project's takes, rendered patterns
and audio edits.

## Something else

- **Options ▸ Debugging log** lists the commands that ran and the errors they gave.
- **Help ▸ Diagnostics** gives the version, system and audio state to quote in a report.
- Tell us on [Discord](https://discord.gg/artcraft) or open an issue on
  [GitHub](https://github.com/storytold/loopcraft).

## Known limits

- Only Windows has been run by hand so far, according to the project's roadmap.
- Recording and MIDI are untested on hardware.
- The FreeBSD build has no MIDI ports: the MIDI library it would use has no FreeBSD backend.
- A project stores sample paths as they were when loaded; moving a project without its samples
  breaks them. A [zipped package](files.md#packages) carries them along.
