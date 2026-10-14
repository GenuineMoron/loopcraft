# Browser

What you can do here: see what the project holds, find instruments and effects, browse your own
folders of sounds, hear a file before you use it, and drag things into the rack, the playlist and
the mixer.

Show or hide it with <kbd>Alt</kbd>+<kbd>F8</kbd>.

## Tabs

| Tab | What it lists |
|---|---|
| ALL | Everything below, in one tree |
| PROJECT | The project's patterns, its undo history and its channels |
| PLUGINS | The built-in instruments (Generators) and effects, and their presets: the factory ones, then [your own](instruments.md#your-own-presets) |
| FILES | Your favourites and the folders you added |

Click a folder to open or close it.

- A **pattern**: click to select it.
- A **history** entry: click to go back (or forward) to that step.
- A **channel**: click to select it.

## Your folders

On the FILES tab, **Add a folder…** adds a folder of sounds; **Options ▸ File settings** lists the
folders and removes them. The browser shows audio files, SoundFonts and MIDI files in them.

![The Files tab with one folder open and the right-click menu of a sound](images/browser-files.png)

- Click a sound to hear it.
- Right-click it for **Preview**, **Load into selected channel**, **Add as new channel**,
  **Add to favourites** and **Show in file manager**.
- Right-click a folder to **Rescan** it, or to **Process…** its audio files: trim, mix to mono,
  convert or normalise every one into another folder ([audio editor](audio-editor.md#processing-a-folder)).

Favourites are listed in their own folder at the top of the tab.

## Search

Click the search field or press <kbd>Ctrl</kbd>+<kbd>F</kbd> and type. The tree narrows to what
matches in the project, the plugins and your folders. <kbd>Esc</kbd> or the cross clears the search.

![The browser narrowed to the two files whose names contain "loop"](images/browser-search.png)

## Drag and drop

| Drag | Onto | Result |
|---|---|---|
| A sound | A Sampler's row in the rack | Replaces that channel's sample |
| A sound | Another row, or **+** under the rows | A new Sampler channel |
| A sound | The playlist grid | A new Sampler channel and an audio clip where you let go |
| A pattern (PROJECT tab) | The playlist grid | A clip of that pattern |
| A sound or a pattern | A playlist track's name | The same, on that track at the playhead (in pattern mode, at the start of the song) |
| An instrument | The rack | A new channel |
| An effect | A mixer strip | The effect in that track's next free slot |
| A MIDI file | The rack or the playlist grid | A channel for each of its tracks, with their patterns and clips (the project keeps its tempo) |
| A MIDI file | The piano roll's grid | Its notes for the channel shown, in the pattern shown; a file of several tracks asks which |

## Known limits

- Only a MIDI file can be dropped onto the piano roll.
- Automation clips are not listed in the browser.
- Favourites, folders and the plugin list are kept per user, not per project.
- Loading a SoundFont from the browser was not tried for this manual.
