# Instruments

What you can do here: add any of the fifteen built-in instruments to the channel rack, shape its
sound with its knobs, load a factory preset, and automate any knob.

Add one with **+** in the [channel rack](channel-rack.md), from the **Add** menu, from the plugin
picker (<kbd>F8</kbd>) or by dragging it from the [browser](browser.md) onto the rack. Its window
opens as it is added; click a channel's name to open it again. <kbd>Esc</kbd> closes it.

![The Triple Osc window: a presets bar, three rows of oscillator controls, an envelope and a filter, and the CHANNEL bar](images/instrument-triple-osc.png)

## The instrument window

- **PRESETS** bar: click it for the factory presets of this instrument, and under them
  [your own](#your-own-presets).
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
**Pitch** then shifts it without changing its length. **Stretch quality** says what the stretch
keeps best: **Tonal** uses long grains, for chords and held notes; **Rhythmic** passes every hit
through as it is and stretches what lies between the hits, for drum loops (low held notes may
flutter). An audio clip of a stretched sampler that lies under a tempo automation clip follows the
curve, so its beats stay on the grid; with a loop, with reverse or as a reversed clip it keeps the
project's stored tempo, as notes played from a pattern do. It reads WAV, AIFF, FLAC, MP3, Ogg Vorbis,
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

A one-oscillator bass synth (saw or square) with a resonant filter, an envelope on the filter,
accent and drive. Two things make its lines move. A note struck harder than a velocity of 0.8 is an
accent: louder, with a wider filter sweep, by as much as **Accent** says. A slide note (see
[Piano roll](piano-roll.md)) written over a held note glides it to the slide's pitch. The demo song
After Hours has both in every bar of its bass. [Parameters](_generated/instruments.md#bass-line).

## Drum Machine

A whole synthesised drum kit on one channel. Its eleven pieces lie on the keys from C5 up, in this
order: kick, snare, closed hat, open hat, clap, low tom, mid tom, high tom, rimshot, cowbell,
cymbal; the same again every eleven keys above and below. Write a beat in the
[piano roll](piano-roll.md), one row per piece. A closed hat cuts a ringing open hat off. The knobs
tune the kick, set its decay and that of the hats, shape the snare and add drive.
[Parameters](_generated/instruments.md#drum-machine).

## Granular

Plays a cloud of short grains taken from an audio file. Click the bar under the presets to load the
file. **Position** is where in the file the grains come from and **Pos jitter** how far around it
they scatter; **Size** and **Density** set how long a grain is and how many start each second;
**Spread** pans them apart, **Pitch jitter** detunes them, **Reverse** plays a share of them
backwards, and **Window** is the fade of each grain. Automate **Position** and each new note takes
its grains from another place in the file, at the same pitch. It is silent until a file is loaded.
[Parameters](_generated/instruments.md#granular).

![The Granular window: a presets bar, the bar a sample is loaded into, and three rows of knobs](images/instrument-granular.png)

## String Ensemble

A string machine: two ranks of saw or pulse waves (one at pitch, one an octave up, mixed by
**4' level**) through the resonances of an instrument's body (**Body**) and a chorus that turns
one voice into a section (**Ensemble**), with vibrato and a slow attack and release. Play it in chords and let the notes overlap. The demo song Rainy Window uses it for its
pad. [Parameters](_generated/instruments.md#string-ensemble).

![The String Ensemble window: two rows of four knobs and the CHANNEL bar](images/instrument-string-ensemble.png)

## Noise & Tone

A signal generator: white, pink or brown noise, a sine at the key that is played, or a sine that
sweeps from 20 Hz to 20 kHz in **Sweep** seconds. **Level** is in decibels below full scale. Use it
to check speakers, a room or a chain of effects (put a
[Spectrum Analyser](effects.md#stereo-and-metering) after it), or as the noise in a sound: the demo
song Rainy Window holds a note of pink noise under its beat for the hiss of a record.
[Parameters](_generated/instruments.md#noise--tone).

## Your own presets

**Save preset…** at the bottom of the PRESETS menu asks for a name and keeps the instrument's (or
the effect's) settings under it. A Sampler, Slicer, Granular or SoundFont Player preset keeps the
file it plays too. Your presets are listed under the factory ones; each opens a small menu:

| Item | What it does |
|---|---|
| Load | Sets the plugin to the preset |
| Rename… | Asks for the new name |
| Delete | Removes the preset from disk |

Saving under a name you have already used asks first (**Replace** or **Cancel**). A name cannot be
that of a factory preset of the same plugin. They also show in the [browser](browser.md)'s
**Presets** folder, marked "(yours)", and in the **Presets** menu of a mixer slot.

Each preset is a small file, `presets/<plugin id>/<name>.json` in the
[user data folder](troubleshooting.md), so they can be copied to another machine. One written by
an older or newer LoopCraft still loads: values are brought into range and settings this version
does not know are passed over.

## Known limits

- No third-party plugins.
- The Sampler has no factory presets.
- A preset keeps the path of its sample, not the audio: move the file and the preset loads without it.
- Pluck plays sharp, and more so the higher the note: measured at 48 kHz, 7 cents at C5, 10 to 20
  around the octave above it and nearly half a semitone at C7. The [Tuner](effects.md#loudness-meter-and-tuner)
  shows it. The demo songs written after First Light use other instruments for their melodies.
- The Granular was opened and set for this manual without a file loaded.
- A knob's value is shown as a plain number, in the unit its name gives.
- The SoundFont Player was not tried with a file for this manual; it has no modulators or filters.
- Under automation, or turned by hand, the knobs of the Triple Osc, Bass Line, FM and SuperSaw and the Wavetable's position, LFO and filter move inside a held note (once per audio block), as does the channel pitch for those instruments. The other instruments' knobs, and envelope times everywhere, move from note to note.
- The instruments were checked by setting and reading their parameters, not by ear.
