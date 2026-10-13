# Audio editor

What you can do here: cut, fade, reverse and level the sample of a Sampler channel without ever
changing your original file.

Open it with **Edit** on the waveform in a [Sampler](instruments.md#sampler) window, or with
**Edit sample…** in an audio clip's menu in the [playlist](playlist.md).

![The audio editor with part of a drum loop selected](images/audio-editor.png)

## Selecting and listening

- Drag over the waveform to select part of it. Click to clear the selection.
- **Play** plays the selection, or the whole sample with nothing selected; **Stop** stops it.
- **−** and **+** zoom out and in and **Fit** shows the whole sample. Scroll to move along;
  <kbd>Ctrl</kbd>+scroll zooms.
- The line above the waveform gives the channel's and the file's name, the sample rate, the channel
  layout, the length and the selection. The ruler is in seconds, with the bars marked under it.

## Edits

Each button acts on the selection, or on the whole sample when nothing is selected. An edit that
needs a selection says so in the hint bar.

| Button | What it does |
|---|---|
| Trim | Keeps the selection and removes the rest |
| Delete | Removes the selection and closes the gap |
| Silence | Replaces the selection with silence |
| Fade in, Fade out | Linear or equal power, as the **Fades** box says |
| Reverse | |
| Normalise | Brings the peak to the level in the **Normalise to** box |
| Gain | Changes the level by the decibels in the **Gain** box |
| Remove DC | Removes a constant offset |
| Loop | Crosses the end over into the start so the stretch loops without a click |
| To mono | Mixes the channels to one |

## Every edit is a new file

An edit never touches the file you loaded. It writes a new WAV, named after the sample with
"edit 1", "edit 2" and so on, into a `recordings` folder beside the project (in the user data folder
for a project never saved), and points the channel at it. Undo points the channel back at the file
before.

## Known limits

- It edits Sampler channels only, one sample at a time.
- No drawing of samples, no markers, no time-stretching here. The Sampler stretches to tempo, and
  an audio clip can be stretched, repitched, chopped at its transients and stripped of silence on
  its own in the [playlist](playlist.md#audio-clips), without changing the sample.
- The files of undone edits stay on disk until you remove them.
- Edits were checked by the files they wrote, not by ear.
