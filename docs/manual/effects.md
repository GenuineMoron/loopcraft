# Effects

What you can do here: load any of the thirty-two built-in effects into a slot of a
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
| [Convolution Reverb](_generated/effects.md#convolution-reverb) | Synthesised rooms, halls, plates and springs, with size, decay, pre-delay and low and high cuts. A change of space, size or decay fades to the new response in a twentieth of a second; the mix is how much goes in, so turning it down lets the tail ring out |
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
| [Maximizer](_generated/effects.md#maximizer) | Gain into a ceiling with a release time: the last effect on the master, to bring a mix up to its loudness |

## Colour

| Effect | What it is |
|---|---|
| [Distortion](_generated/effects.md#distortion) | Soft, tube or hard curves with drive, tone and mix |
| [Bitcrusher](_generated/effects.md#bitcrusher) | Fewer bits and a lower sample rate |
| [Ring Modulator](_generated/effects.md#ring-modulator) | Multiplies the signal by a tone |
| [Lo-Fi](_generated/effects.md#lo-fi) | The wear of tape and vinyl: wow, flutter, saturation, a narrower band, hiss and crackle |

Lo-Fi's **Wow** and **Flutter** make the pitch wander slowly and quiver; **Bandwidth** is the top of
the band that is passed on; **Hiss** and **Crackle** add the noise of the medium. **Age** is one
knob for wear: it adds to all of them and narrows the band. A little on one track (the keys of the
demo song Rainy Window) does more than a lot on the master.

![The Lo-Fi window: wow, flutter, saturation and bandwidth above hiss, crackle, age and mix](images/effect-lo-fi.png)

## Movement

| Effect | What it is |
|---|---|
| [Chorus](_generated/effects.md#chorus), [Flanger](_generated/effects.md#flanger), [Phaser](_generated/effects.md#phaser) | Rate, depth and mix; the flanger and phaser add feedback |
| [Vibrato](_generated/effects.md#vibrato) | Pitch wobble |
| [Tremolo](_generated/effects.md#tremolo) | Level wobble, or auto-pan |
| [Auto-Pan](_generated/effects.md#auto-pan) | Moves the sound from side to side, free or in time with the tempo |

## Rhythm

| Effect | What it is |
|---|---|
| [Volume Shaper](_generated/effects.md#volume-shaper) | Moves the level along a curve in time with the song: ducks, gates, trance gates, saws and a tremolo |
| [Stutter](_generated/effects.md#stutter) | Repeats the last slice, plays it backwards, or slows the sound to a halt like a tape |

The Volume Shaper follows the song position, not the notes, so it stays in time wherever playback
starts. Pick a **Shape** and the **Length** of one pass of it (a quarter of a bar to four bars);
**Depth** is how far the level drops, **Smooth** takes the click out of a gate, and **Phase** moves
the curve against the bar. **Duck soft** at **1/4 bar** is the pump of a sidechained compressor
without a sidechain: the pad of the demo song After Hours is set like this.

![The Volume Shaper window set to Duck soft, a quarter of a bar long](images/effect-volume-shaper.png)

The Stutter does nothing until **Hold** is on. To switch it in time with the song, click **Hold**
on and off again, choose **Add ▸ Automation for last tweaked parameter**, and draw the clip up
where the stutter should happen (see [Automation](automation.md)).
**Mode** chooses between repeating the slice, a tape stop over **Stop time** seconds and playing
the slice backwards; **Slice** is its length, from a thirty-second note to a bar; **Repeats** is
how often it plays before the sound comes back (0: for as long as Hold is on).

## Voice

| Effect | What it is |
|---|---|
| [Vocoder](_generated/effects.md#vocoder) | Lays the moving spectrum of the track's own sound over a carrier, in 8, 16 or 24 bands |
| [Vowel Filter](_generated/effects.md#vowel-filter) | A filter that says A, E, I, O and U, and everything between them |

Put the Vocoder on the track with the voice or the drums (the modulator). The carrier is what a
[sidechain send](mixer.md#routing-sends-and-sidechain) brings to that track, a pad or a chord for
instance; while nothing arrives there it uses a carrier of its own, a saw at **Saw key** or noise.
**Highs through** passes the consonants on so that words stay clear.

The Vowel Filter's **Vowel** knob goes from A to U; its LFO or the level of the sound
(**Envelope**) can move it for a talking sweep.

## Pitch

| Effect | What it is |
|---|---|
| [Pitch Shifter](_generated/effects.md#pitch-shifter) | Semitones and cents, with a mix for harmonies. Its grains start in step with the sound, so a steady note stays whole and on pitch |
| [Frequency Shifter](_generated/effects.md#frequency-shifter) | Moves every frequency by the same number of hertz |

## Stereo and metering

| Effect | What it is |
|---|---|
| [Stereo Imager](_generated/effects.md#stereo-imager) | Width, pan, phase inversion per side, mono below a frequency, swap sides |
| [Spectrum Analyser](_generated/effects.md#spectrum-analyser) | Shows the spectrum of what passes through |
| [Loudness Meter](_generated/effects.md#loudness-meter) | Momentary, short-term and integrated loudness in LUFS, and the true peak |
| [Tuner](_generated/effects.md#tuner) | The pitch of what passes through: frequency, nearest note and cents off it |

### Loudness Meter and Tuner

Neither changes the sound. Put the Loudness Meter last on the master and play the song from its
start: **Integrated** is the loudness of everything played since, and the line under the readings
says how far that is from **Target** (-14 LUFS unless you change it). **True peak** is the highest
peak between the samples; keep it under 0 dB.

![The Loudness Meter window: four readings and the distance from the target](images/effect-loudness-meter.png)

The Tuner reads one note at a time: put it on the track of a single instrument or a recorded take.
The dot is in the middle when the note is in tune. **A (Hz)** sets the reference pitch, 440 unless
you change it.

![The Tuner window reading D3, in tune](images/effect-tuner.png)

## Known limits

- No third-party effects.
- The Convolution Reverb does not load impulse responses from files.
- The Stutter was given its automation clip for this manual but not played under it, and the
  Vocoder was not tried with a carrier from a sidechain send.
- The effects were checked by loading them and setting their parameters, not by ear.
