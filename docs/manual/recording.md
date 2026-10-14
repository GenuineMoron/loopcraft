# Recording

What you can do here: play the selected channel from the computer keyboard, an on-screen keyboard
or a MIDI keyboard; enter notes one step at a time; record what you play into a pattern; record
audio from an input into the playlist; and keep what you just played from the score log.

Read the limits at the end first: the scripted checks behind this manual had no sound card. Note
recording was checked against a scripted clock; what needs a device was not.

## Playing

- **Typing keyboard** (**Options ▸ Typing keyboard to piano**, <kbd>Ctrl</kbd>+<kbd>T</kbd>): the
  computer keyboard plays the channel selected in the rack. The bottom row is one octave from C5
  (<kbd>Z</kbd> <kbd>S</kbd> <kbd>X</kbd> <kbd>D</kbd> <kbd>C</kbd> <kbd>V</kbd> <kbd>G</kbd>
  <kbd>B</kbd> <kbd>H</kbd> <kbd>N</kbd> <kbd>J</kbd> <kbd>M</kbd>), the top row the next
  (<kbd>Q</kbd> <kbd>2</kbd> <kbd>W</kbd> <kbd>3</kbd> <kbd>E</kbd> <kbd>R</kbd> <kbd>5</kbd>
  <kbd>T</kbd> <kbd>6</kbd> <kbd>Y</kbd> <kbd>7</kbd> <kbd>U</kbd> <kbd>I</kbd>). Keys with
  <kbd>Ctrl</kbd>, <kbd>Shift</kbd> or <kbd>Alt</kbd> held stay shortcuts, and typing in a text
  field plays nothing.
- **Touch controller** (**View ▸ Touch controller**): sixteen pads and a two-octave keyboard to
  click. On the keys, lower on the key is harder.

  ![The Touch controller: a four by four grid of pads beside a two-octave piano keyboard](images/touch-controller.png)

- **MIDI keyboards**: switch the port on under **Options ▸ MIDI settings**. Its notes play the
  selected channel.

## Step entry

1. Put the transport in pattern mode (<kbd>L</kbd>) and arm **Record**
   (<kbd>Shift</kbd>+<kbd>R</kbd>).
2. Switch on **Options ▸ Step edit** (<kbd>Ctrl</kbd>+<kbd>E</kbd>).
3. Play a note: it is written at the step cursor, one snap step long, and the cursor moves on.
   <kbd>.</kbd> (full stop) enters a rest.

A click on the piano roll's ruler places the cursor. Nothing has to be playing.

## Recording notes

1. Pattern mode, select the channel, arm **Record** (<kbd>Shift</kbd>+<kbd>R</kbd>), press Play.
2. Play. The notes land in the looping pattern, on the grid.
3. Stop. The take is one undo step. **Tools ▸ Macros ▸ Cancel recording** throws the take away
   instead.

Recording writes into a pattern: in song mode the hint bar asks you to switch.

Options that change how a take is made, all in the Options menu:

| Option | What it does |
|---|---|
| Metronome (<kbd>Ctrl</kbd>+<kbd>M</kbd>) | A click on every beat while playing |
| Recording precount | Recording starts after one bar of count-in |
| Start on input | The song waits; the first note or sound starts it |
| Blend recorded notes | On: new notes join what the pattern holds. Off: the pass replaces what it plays over |
| Loop record | On: the pattern keeps looping and every lap adds notes. Off: writing stops after the first lap |
| Auto scrolling | The windows follow the playhead |

## Recording audio

1. Choose the input under **Options ▸ Audio settings**.
2. Switch on **Options ▸ Record audio input**, put the transport in song mode, arm **Record** and
   press Play. **Tools ▸ One-click audio recording** does all of that at once.
3. Stop. The take is saved as a WAV file in a `recordings` folder beside the project (in the user
   data folder for a project never saved) and placed in the playlist where the song was, on the
   first track with no clips, as an audio clip with its own sampler channel.

Audio is recorded into the playlist: in pattern mode the hint bar asks you to switch.

## The score log

LoopCraft remembers the notes you play even when Record is off. **Tools ▸ Dump score log to selected
pattern** writes them into the selected pattern for the selected channel; **Tools ▸ Clear log**
forgets them.

## MIDI out

**Options ▸ MIDI settings** also picks an output port. **Options ▸ Enable MIDI output** sends the
notes there, and **Options ▸ Enable MIDI master sync** sends clock.

## Known limits

- Checked for this manual: the typing keyboard, the Touch controller, arming Record, step entry
  with rests, the score log, each option switching on and off, and, against a scripted clock
  instead of a sound card, notes recorded from the typing keyboard into a playing pattern, the
  precount, and loop recording with Blend off. **Not** exercised: start on input from the menu,
  audio takes, MIDI ports and MIDI output.
- The project's own roadmap says recording is untested on hardware.
- No latency compensation for recorded audio.
- MIDI input is note on and note off only: no pitch bend or aftertouch from a keyboard. Controller
  knobs are handled by [controller links](automation.md#midi-controller-links).
- MIDI output is timed by the screen frame, not the sample.
