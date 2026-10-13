# Effects

What you can do here: load any of the twenty-four built-in effects into a slot of a
[mixer](mixer.md) track, set it with its knobs or a factory preset, and automate it.

Click an empty slot of the selected mixer track and pick the effect, or drag one from the
[browser](browser.md) onto a strip. Its window opens as it is added; click the loaded slot to open
it again. The window works like
an [instrument window](instruments.md#the-instrument-window): a presets bar, knobs to drag, boxes to
click, and a right-click on any knob for an automation clip or a controller link.

The exact parameters, ranges and defaults of each effect are in the generated
[effect parameter tables](_generated/effects.md).

## Space and echo

| Effect | What it is |
|---|---|
| [Reverb](_generated/effects.md#reverb) | Room size, damping, wet and dry levels |
| [Convolution Reverb](_generated/effects.md#convolution-reverb) | Synthesised rooms, halls, plates and springs, with size, decay, pre-delay and low and high cuts |
| [Delay](_generated/effects.md#delay) | Echo with feedback, optionally ping-pong between the sides |

## Tone

| Effect | What it is |
|---|---|
| [Equalizer](_generated/effects.md#equalizer) | Three bands: low, a movable mid, high |
| [Parametric EQ](_generated/effects.md#parametric-eq) | Five bands, each with frequency, gain and Q |
| [Filter](_generated/effects.md#filter) | Low pass, high pass or band pass with resonance |

The Parametric EQ draws its curve. Drag a band's dot for frequency and gain; turn the wheel over it
for Q.

![The Parametric EQ window with its curve and five band dots](images/effect-parametric-eq.png)

## Dynamics

| Effect | What it is |
|---|---|
| [Compressor](_generated/effects.md#compressor) | Threshold, ratio, attack, release, make-up gain. **Detector: Sidechain** makes it listen to a [sidechain send](mixer.md#routing-sends-and-sidechain) |
| [Multiband Compressor](_generated/effects.md#multiband-compressor) | Three bands with their own threshold, ratio and gain, and two movable crossovers |
| [Noise Gate](_generated/effects.md#noise-gate) | Closes below a threshold; can also be keyed from a sidechain |
| [Transient Shaper](_generated/effects.md#transient-shaper) | More or less attack and sustain |
| [Limiter](_generated/effects.md#limiter) | Gain into a ceiling |

## Colour

| Effect | What it is |
|---|---|
| [Distortion](_generated/effects.md#distortion) | Soft, tube or hard curves with drive, tone and mix |
| [Bitcrusher](_generated/effects.md#bitcrusher) | Fewer bits and a lower sample rate |
| [Ring Modulator](_generated/effects.md#ring-modulator) | Multiplies the signal by a tone |

## Movement

| Effect | What it is |
|---|---|
| [Chorus](_generated/effects.md#chorus), [Flanger](_generated/effects.md#flanger), [Phaser](_generated/effects.md#phaser) | Rate, depth and mix; the flanger and phaser add feedback |
| [Vibrato](_generated/effects.md#vibrato) | Pitch wobble |
| [Tremolo](_generated/effects.md#tremolo) | Level wobble, or auto-pan |
| [Auto-Pan](_generated/effects.md#auto-pan) | Moves the sound from side to side, free or in time with the tempo |

## Pitch

| Effect | What it is |
|---|---|
| [Pitch Shifter](_generated/effects.md#pitch-shifter) | Semitones and cents, with a mix for harmonies |
| [Frequency Shifter](_generated/effects.md#frequency-shifter) | Moves every frequency by the same number of hertz |

## Stereo and metering

| Effect | What it is |
|---|---|
| [Stereo Imager](_generated/effects.md#stereo-imager) | Width, pan, phase inversion per side, mono below a frequency, swap sides |
| [Spectrum Analyser](_generated/effects.md#spectrum-analyser) | Shows the spectrum of what passes through |

## Known limits

- No third-party effects.
- The Convolution Reverb does not load impulse responses from files.
- The effects were checked by loading them and setting their parameters, not by ear.
