# Instruments

What you can do here: add any of the twelve built-in instruments to the channel rack, shape its
sound with its knobs, load a factory preset, and automate any knob.

Add one with **+** in the [channel rack](channel-rack.md), from the **Add** menu, from the plugin
picker (<kbd>F8</kbd>) or by dragging it from the [browser](browser.md) onto the rack. Its window
opens as it is added; click a channel's name to open it again. <kbd>Esc</kbd> closes it.

![The Triple Osc window: a presets bar, three rows of oscillator controls, an envelope and a filter, and the CHANNEL bar](images/instrument-triple-osc.png)

## The instrument window

- **PRESETS** bar: click it for the factory presets of this instrument.
- **Knobs**: drag up or down; double-click for the default. The value is shown underneath.
- **Boxes** (a wave shape, a switch): click for the next choice, right-click for the previous one.
- **Right-click a knob** for **Create automation clip** and **Link to controller…**
  (see [Automation](automation.md)).
- **CHANNEL** bar: the note settings every channel has (see
  [Channel rack](channel-rack.md#channel-settings)).

Every change is an undo step.

The exact parameters, ranges and defaults of each instrument are in the generated
[instrument parameter tables](_generated/instruments.md).

## Sampler

Plays an audio file across the keys. The bar under the presets shows the sample's waveform; click it
to load a file, and click **Edit** on it to open the [audio editor](audio-editor.md).

![The Sampler window with a drum loop loaded](images/instrument-sampler.png)

It has a volume envelope, a root key, start and end points, a loop (forward or ping-pong) with its
own start and end, reverse, gain, tuning, a declick fade, and **Stretch: To tempo**, which
time-stretches the sample so that a loop recorded at **Tempo** follows the project's tempo.
**Pitch** then shifts it without changing its length. It reads WAV, AIFF, FLAC, MP3, Ogg Vorbis,
AAC/M4A, ALAC and CAF. [Parameters](_generated/instruments.md#sampler).

## Triple Osc

Three oscillators (sine, triangle, saw, square or noise), each with coarse and fine tuning and a
level, through one envelope and a low-pass filter. [Parameters](_generated/instruments.md#triple-osc).

## Drum Synth

One synthesised drum per channel: kick, snare, clap, closed hat, open hat, tom, rimshot, cowbell or
cymbal, with tune, decay and tone. The drum channels of a new project are Drum Synths.
[Parameters](_generated/instruments.md#drum-synth).

## Pluck

A plucked string with decay and damping. [Parameters](_generated/instruments.md#pluck).

## FM Synth

Two-operator FM: a ratio, an FM amount and an envelope. [Parameters](_generated/instruments.md#fm-synth).

## Super Saw

A stack of detuned saws through a filter and an envelope.
[Parameters](_generated/instruments.md#super-saw).

## Additive

Builds a tone from up to 32 harmonics: how many, how bright, the balance of odd and even ones, a
formant, a stretch of the harmonic series and an envelope on the brightness.
[Parameters](_generated/instruments.md#additive).

## SoundFont Player

Plays a preset of a SoundFont 2 (`.sf2`) file. Click the bar under the presets to load one; the
**Preset** knob picks the preset inside it, and **Envelope** chooses between the file's envelope and
your own. [Parameters](_generated/instruments.md#soundfont-player).

## Slicer

Cuts a loop into slices, at equal parts or at its hits, and puts one slice on each key. Its window
shows the loop like the Sampler's. The command *Slices to pattern* (`slicer.toPattern`) writes the
slices into the selected pattern as notes, in order, so the pattern plays the loop and you can
rearrange it. [Parameters](_generated/instruments.md#slicer).

## Wavetable

Scans through one of four wavetables, with an LFO on the position, up to seven unison voices, a
filter and an envelope. [Parameters](_generated/instruments.md#wavetable).

## Bass Line

A one-oscillator bass synth with a resonant filter, an envelope on the filter, accent and drive.
[Parameters](_generated/instruments.md#bass-line).

## Drum Machine

A whole synthesised drum kit on one channel, its pieces laid out across the keys.
[Parameters](_generated/instruments.md#drum-machine).

## Known limits

- No third-party plugins.
- The Sampler has no presets.
- A knob's value is shown as a plain number, in the unit its name gives.
- The SoundFont Player was not tried with a file for this manual; it has no modulators or filters.
- Instrument knobs under automation move from note to note, not inside a held note.
- The instruments were checked by setting and reading their parameters, not by ear.
