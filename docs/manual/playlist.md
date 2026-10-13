# Playlist

What you can do here: arrange patterns, audio clips and automation clips along tracks to make a
song; cut, copy and move whole stretches of time; loop a region; and mark sections.

Open it with <kbd>F5</kbd>. The transport must read **SONG** (<kbd>L</kbd>) for Play to play it.

![The playlist: tools, the pattern list, track names, the ruler with two markers, a loop region and a time selection, and the demo song's clips with an audio clip on track 6](images/playlist.png)

## Layout

- **Tools** at the top left, then **Follow the playhead**, **FIT** (zoom to fit the song,
  <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>F</kbd>) and **SEL** (zoom to the selected clips or time,
  <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>E</kbd>).
- **The list at the left**: the project's patterns, and under them its automation clips. Click one
  to select it; the draw and paint tools then place it.
- **Track names**, each with a mute light.
- **The ruler** with bar numbers, then the grid. Scroll bars run along the bottom and the right.

Any kind of clip can go on any track.

## Tools

| Tool | What it does |
|---|---|
| Draw | Click to place the selected pattern. Drag a clip to move it, drag either edge to resize it |
| Paint | Drag to lay copies of the selected pattern end to end along a track |
| Delete | Click or drag over clips to remove them |
| Mute | Click a clip to mute or unmute it |
| Slice | Click a clip to cut it in two at the grid |
| Select | Drag a box around clips, click one to pick it, drag the selection to move it |

With any tool:

- Right-click a clip to delete it.
- <kbd>Shift</kbd>+click adds a clip to the selection; <kbd>Shift</kbd>+drag drags a copy.
- <kbd>Ctrl</kbd>+click slices a clip; <kbd>Ctrl</kbd>+drag on empty space selects.
- <kbd>Alt</kbd> while dragging leaves the grid.
- <kbd>Ctrl</kbd>+<kbd>X</kbd>, <kbd>C</kbd>, <kbd>V</kbd> cut, copy and paste the selected clips;
  <kbd>Ctrl</kbd>+<kbd>B</kbd> duplicates them to the right; <kbd>Delete</kbd> removes them.

## The clip menu

Click the small triangle at a clip's top right corner, or <kbd>Alt</kbd>+right-click the clip.

| Item | What it does |
|---|---|
| Mute, Duplicate | |
| Slice at the playhead | Cuts the clip where the playhead is, when it is inside the clip |
| Make unique | Gives a pattern clip its own copy of the pattern, so editing it leaves the others alone |
| Group, Ungroup | With two or more clips selected: they then move, mute and delete as one while **Options ▸ Enable groups** is on |
| Consolidate selected clips to audio | Bounces the clip, or the selected clips, in place: see below |
| Select all of this source | Selects every clip of the same pattern or sound |

### Consolidating clips to audio

**Consolidate selected clips to audio** renders the pattern and audio clips you selected, from the
start of the first to the end of the last, into one WAV in the project's `recordings` folder
(`Consolidated 1.wav`, `Consolidated 2.wav`…) and puts one audio clip in their place, on the
topmost of their tracks. The sound goes through the channels and their mixer tracks, effects
included, but not through the master's effects and level: the new clip plays through the master
like everything else. It stops at the end of the last clip, so a reverb or a delay does not ring on
past it.

It renders in the background (the strip in the corner shows it; see
[Files](files.md#renders-in-the-background)) and the clips are swapped, as one undo step, when it is
done. If you move, change or delete one of them in the meantime, the playlist is left as it is and
the audio is kept in the folder: the notice says so. Undo brings the clips back; the WAV stays on
disk.

The command `playlist.consolidate` also takes a `track` with a `start` and an `end` instead of
clips, and `"effects": false`, which leaves the mixer tracks' effects and levels out of the audio
and routes the new clip to the mixer track the clips played through (when they shared one), so the
effects still apply and can still be changed.

## Audio clips

An audio clip is drawn with its waveform. Make one by dragging a sound from the
[browser](browser.md) onto the grid, by **File ▸ Import ▸ Audio file…**, by recording (see
[Recording](recording.md)) or by rendering a pattern (**Patterns ▸ Quick render as audio clip**).
Each one plays a sampler channel that is added to the rack.

![The menu of an audio clip](images/playlist-audio-clip-menu.png)

Its menu adds:

- **Edit sample…**: opens the [audio editor](audio-editor.md).
- **Reverse** / **Play forwards**.
- **Gain**: the clip's own level.
- **Remove fades**.

Drag the handles at the clip's top corners along the clip to set a fade in and a fade out.

## Tracks

Double-click a track's name to rename it. Right-click it for its menu.

| Item | What it does |
|---|---|
| Rename…, Color… | |
| Mute, Solo | Solo mutes every other track; again brings them back. The light beside the name does the same: click to mute, right-click to solo |
| Lock to content | The track then takes only clips of what it already holds; a padlock shows on it |
| Insert track above, Delete track, Move up, Move down | Clips move with their track |
| Height | Small, normal or large |

## The ruler

- Click or drag to move the song position.
- <kbd>Ctrl</kbd>+drag sets the **loop region**: in song mode, playback loops over it.
  <kbd>Ctrl</kbd>+click clears it.
- <kbd>Shift</kbd>+drag makes a **time selection**. <kbd>Shift</kbd>+click clears it.
- Right-click outside a time selection adds a **time marker** there. <kbd>Alt</kbd>+<kbd>T</kbd> adds
  one at the playhead. Click a marker to jump to it, double-click it to rename it, right-click it
  for its menu. <kbd>Alt</kbd>+<kbd>Right</kbd> and <kbd>Alt</kbd>+<kbd>Left</kbd> jump to the
  next and the previous marker.

### Loop and end markers

Right-click a marker to choose what it does in song mode, or to delete it.

![The right-click menu of a time marker](images/marker-menu.png)

| Kind | Colour | What it does |
|---|---|---|
| Marker | Accent | Names a place |
| Loop back from here | Green | Playback that reaches it goes back to the marker before it, or to the start of the song |
| End the song here | Red | The song ends here: playback wraps or stops, and an export is this long |

- A loop region you set on the ruler wins over loop markers.
- With several loop markers, the next one after the playhead counts. Move the playhead past a loop
  marker to play what follows it.

## Time selection

Right-click the selected stretch of the ruler.

![The menu of a time selection](images/playlist-time-menu.png)

| Item | What it does |
|---|---|
| Cut, Copy | Takes everything in the stretch, on every track. Cut closes the gap. Clips across its edges are cut there |
| Paste | Inserts what was copied at the start of the selection; what follows moves later |
| Delete | Removes the stretch and closes the gap |
| Insert silence | Opens a gap as long as the selection; clips across its start are cut there |
| Loop | Makes the selection the loop region |
| Select clips | Selects the clips inside it |
| Zoom | Zooms to it |
| Deselect | |

## Known limits

- No track grouping, and no folding of tracks.
- No freezing of a track: consolidating its clips is the nearest thing, and undo is the only way
  back to the clips.
- Automation clips are not consolidated; the automation that plays over the stretch is in the audio.
- Automation clips are covered in [Automation](automation.md).
- A new marker is named "Marker 1", "Marker 2" and so on.
- If the song wraps round by itself past its last loop marker, the first loop marker takes effect
  again only after the next edit or transport command.
