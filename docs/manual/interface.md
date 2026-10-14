# The interface

What you can do here: find your way around the toolbar, move and float the windows, change the
theme and settings, and give any command your own keyboard shortcut.

![The toolbar: menus, transport, tempo, song position, metronome, song length, master volume, scope and voice count; below them the hint bar, window buttons, snap, pattern selector and undo](images/toolbar.png)

## Toolbar, left to right

Top row:

- **Menus**: File, Edit, Add, Patterns, View, Options, Tools, Help. A switch that is on is
  highlighted in its menu.
- **PAT / SONG**: what Play plays, the selected pattern or the playlist (<kbd>L</kbd>).
- **Play**, **Stop**, **Record**. <kbd>Space</kbd> plays and stops.
- **Tempo**: drag up or down. Right-click for **Tap tempo**, **Create automation clip** and
  **Link to controller…**.
- **Song position** in bars, steps and ticks.
- **Metronome** (<kbd>Ctrl</kbd>+<kbd>M</kbd>) and **Stop sound** (<kbd>Ctrl</kbd>+<kbd>H</kbd>),
  which silences everything that is ringing.
- **Song length** in bars.
- **Master volume**.
- A scope of the output, the number of voices sounding and the sample rate.

Bottom row:

- **Hint bar**: the project's title and the time; while the pointer is on a control, what that
  control does.

  ![The hint bar explaining the tempo display while the pointer is on it](images/hint-bar.png)

- **Window buttons**: playlist (<kbd>F5</kbd>), piano roll (<kbd>F7</kbd>), channel rack
  (<kbd>F6</kbd>), mixer (<kbd>F9</kbd>), browser (<kbd>Alt</kbd>+<kbd>F8</kbd>). Lit means open.
- **Snap**: what edits align to. Click for the next of Line, Step, Beat, Bar and none.
- **Pattern selector**: the arrows step through the patterns, the name opens the list, **+** makes
  a new pattern (<kbd>F4</kbd>). <kbd>F2</kbd> renames the selected pattern. In the list, drag a
  pattern to another place, or right-click it for its menu: see
  [Managing patterns](channel-rack.md#managing-patterns).
- **Undo** and **Redo** (<kbd>Ctrl</kbd>+<kbd>Z</kbd>, <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>Z</kbd>).
  **View ▸ Undo history** opens the history in the browser, where a click jumps to any step.

**View ▸ Toolbars** lists the eleven toolbar groups; switch off the ones you do not use.

## The welcome window

LoopCraft starts on the Welcome window when it is not given a project to open. **Help ▸ Welcome**
opens it at any time.

| Column | What is in it |
|---|---|
| Start | A new empty project, each starter [template](files.md#templates), and **Open…** |
| Recent | The projects you last opened or saved, newest first. One whose file is gone is dimmed; clicking it takes it off the list |
| Learn | The four [demo songs](files.md#demo-songs), and links to this manual, the Discord and the website |

- Click a line, or move the highlight with the arrow keys and press <kbd>Enter</kbd>.
  <kbd>Esc</kbd> closes the window.
- Anything that replaces the open project asks about unsaved changes first, as the File menu does.
- **Show welcome on start** at the bottom switches it off; **Options ▸ General settings ▸ Welcome
  on start** switches it back on. With **Reopen last project** on, LoopCraft opens that project
  instead and the window stays away.

**Help ▸ About LoopCraft** shows the version, the licence and the project's links. **Copy
diagnostics** puts the version, your system and the state of the audio engine on the clipboard,
for a bug report.

## Windows

The browser sits at the left. The channel rack and mixer share the next column, and the playlist
and piano roll share the rest as tabs. They follow the size of the app window.

- Drag the divider between the columns to resize them.
- The two small buttons in a window's header **float** it and **close** it. A floating window can
  be moved anywhere; the same button docks it again.
- **View ▸ Dock all windows** (<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>H</kbd>) puts the desk back as
  it starts out: every window docked, the tool windows and the piano roll closed
  (<kbd>F7</kbd> opens it again).
- A floating window may hang off the edge of the app window, but its header always stays within
  reach, also after the app window is made smaller. Windows floated one after another open a
  step apart.
- In a narrow app window (it goes down to 900 by 560) the toolbar keeps the transport, the tempo
  and the master volume and leaves out, in this order, the length read-out, the metronome and
  stop-sound buttons and the song position; the hint bar gets narrower. The piano roll's tool
  strip wraps onto a second row.
- **View ▸ Close all windows** is <kbd>F12</kbd>; plugin windows alone close with
  <kbd>Alt</kbd>+<kbd>F12</kbd>.
- **View ▸ Background** sets how the desk behind the windows is painted (shade, solid or grid) and
  its tone.
- <kbd>Esc</kbd> closes the tool window in front: a plugin window, the settings, the export
  dialog, a tool's window. <kbd>Enter</kbd> is its main button where it has one (**Export…**,
  **Apply**, **Accept**). The four workspace windows are not closed that way.
- A prompt for a name opens with the old name selected: type to replace it, <kbd>Enter</kbd> to
  keep what you typed, <kbd>Esc</kbd> to leave it.
- Without a system title bar, double-click the empty part of the toolbar to maximise the window.
- <kbd>Tab</kbd> moves the keyboard focus from control to control in the order they are laid out
  (<kbd>Shift</kbd>+<kbd>Tab</kbd> goes back) and <kbd>Enter</kbd> presses the one it is on: a
  step of the rack, a button of a tool strip. <kbd>Space</kbd> and the other keys stay what they
  are wherever the focus is; only a text field being typed in takes them.

![The mixer floating over the docked channel rack and playlist](images/floating-window.png)

## Themes

**Options ▸ Theme settings** offers Slate (the default), Dark and Light. The choice is remembered.

![LoopCraft in the Light theme with the settings window on its Theme tab](images/theme-light.png)

## Settings

The Options menu opens the settings window on one of five tabs.

| Tab | What is there |
|---|---|
| Audio | Output device, input device, buffer size, sample rate, **Test tone**, **Rescan devices** |
| MIDI | Input ports to listen to, the output port, **Rescan devices** |
| General | Interface scale, how often the recovery copy is written, tempo of new projects, typing keyboard, metronome, reopen the last project on start, show the welcome window on start |
| Keyboard | Every command with its shortcut |
| Theme | Slate, Dark, Light |

**Reset to defaults** at the bottom puts every setting back (the list of recent projects stays). Settings are kept between runs in
`prefs.json` in the user data folder (see [Troubleshooting](troubleshooting.md)).

**Options ▸ File settings** shows the user data and backup folders, how many backups are kept, the
recovery interval and the folders the browser searches. **Options ▸ Manage plugins** hides built-in
plugins you do not use and stars the ones you want listed first.

## Keyboard shortcuts

**Options ▸ Keyboard shortcuts** lists every command with its menu path and key.

![The Keyboard tab of the settings window: a search field and a list of commands with their shortcuts](images/settings-keyboard.png)

1. Type in **Search commands** to narrow the list.
2. Click the key box of a command.
3. Press the new keys. <kbd>Esc</kbd> cancels, <kbd>Delete</kbd> clears the shortcut.

If another command had those keys, it loses them and the hint bar says which one. The small button
beside a changed shortcut gives the command its own key back; **Reset all** does that for every
command. The defaults are in [Shortcuts](shortcuts.md).

## Known limits

- Which windows float, and the snap setting, are not part of the project file.
- The Audio and MIDI tabs depend on the build: one without device access says so there instead of
  listing devices.
- Device changes were not tested on hardware for this manual.
- No localisation: the interface is in English.
