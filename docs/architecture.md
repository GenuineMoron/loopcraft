# Architecture

Engine first, thin UI. Nothing below the UI crate depends on a UI toolkit, a window, a file dialog
or an audio device, so the frontend can be swapped and everything can run headless.

## Layers

`cargo xtask layers` enforces that a crate depends only on lower layers.

| Layer | Crate | What it is |
|---|---|---|
| 0 | `loopcraft-dsp` | Oscillators, envelopes, filters, delay, reverb, dynamics, `AudioBuffer`. No dependencies |
| 1 | `loopcraft-project` | The document as serde data, and the plugin parameter tables |
| 2 | `loopcraft-audio` | Voices, instruments, insert effects, the mixer, the renderer (real-time and offline) |
| 2 | `loopcraft-audiofile` | Decoding (WAV, AIFF, FLAC, MP3, Ogg, AAC, ALAC, CAF) and WAV, FLAC and MP3 encoding, on bytes |
| 3 | `loopcraft-engine` | `Session`: project, undo history, command registry, parity catalog, demo song |
| 4 | `loopcraft-automation` | The MCP server; headless or bridged to the running app |
| 5 | `loopcraft-ui-egui` | The egui frontend and the control channel |
| apps | `loopcraft`, `loopcraft-cli` | Desktop app (window, audio device, dialogs, control server) and the headless CLI |

## The document

`Project` holds channels (an instrument `Plugin` plus volume, pan, pitch and mixer routing),
patterns (notes per channel id), playlist tracks and clips, and the mixer (inserts with effect
slots; insert 0 is the master). Time is in ticks, 96 per quarter note. A step-sequencer step is just
a note at a sixteenth position on the root key, so the rack and the piano roll edit the same data.

Instruments and effects are `Plugin { kind, params }`. Each kind has a static table of parameter
descriptors (id, name, range, default, choices). The generic editor window, the commands, the CLI
and MCP all address parameters through that table, so adding a parameter is one line.

A saved project carries the `version` of the format it was written in (`loopcraft_project::VERSION`;
a file from a later one loads with a warning). Every project that enters a session, from a file, a
package, a template or the recovery copy, passes `Project::sanitise`: numbers are brought into
their ranges (one that is no number becomes the default), lists into their limits, and what names a
channel, pattern, track, mixer track, effect or automation clip that is not there is dropped. It
returns what it repaired, which the load commands hand on as warnings. The same pass defines what
every command must leave behind: `crates/engine/tests/fuzz` runs random sequences of every command
with hostile parameters, and damaged files of every format, and after each step holds the session to
it (and to saving and loading as itself, undo and redo meeting, and a render that is finite, inside
full scale and repeatable). `cargo test -p loopcraft-engine --test fuzz -- --ignored` is the long run.

## Commands and undo

Every user-visible action is a `Command` in `crates/engine/src/commands.rs`. `Session::execute`:

1. keeps the current `Arc<Project>`;
2. runs the command, which edits through `Arc::make_mut` (copy-on-write);
3. on error, restores the kept project, so a failed command changes nothing;
4. on success, if the project changed, pushes the kept project as an undo step. Passing
   `"drag": "<key>"` merges a continuous gesture into one step;
5. hands the new project to the renderer.

## Audio

One `Renderer` serves the audio callback and offline export, so what you hear is what you export.
Per block it advances the playhead in ticks, starts a voice for every note whose start falls in the
block (sample-accurately, wrapping at the loop point), renders voices into their insert's buffer,
runs each insert's effect chain, and sums into the master. Meters are per-insert block peaks.
An effect that keeps time with the song (the volume shaper, the stutter) is told where the playhead
is as the block starts and how fast it moves, and has no clock of its own: a bar is the same on every
pass and in every render. Inserts report no delay, so nothing looks ahead.

The callback and the interface share the renderer behind one lock, and `crates/audio/src/realtime.rs`
keeps that from being heard. The callback never waits: when the renderer is held it plays a fade to
silence and counts the block. So nothing slow happens under the lock: a project or sample-rate change
is staged first (`Renderer::basis`, `Basis::stage`, `Renderer::install`: effect chains, scratch
buffers and the copy automation writes to are made outside, swapped inside, freed outside), and the
interface reads transport, meters and scope with one `Renderer::snapshot` a frame. A warm renderer
allocates nothing per block; what still allocates on the render path is counted, and the performance
monitor shows both counts.

Automation is read once where a block starts: every automation clip playing there gives its value
(`AutomationClip::value_at`: the drawn curve, shaped stretch by stretch, with the clip's LFO on it; a
function of the position inside the clip and nothing else, so a bounce and the live output agree and
the random LFO is the same on every pass) and `Project::apply_automation` writes it onto its target in
that kept copy, after what the block before wrote has been put back. A new target is one more arm
there, in `Project::automation_scale` (how 0..1 maps onto it) and in `Live::restore`.

## UI and automation

The UI reads the session and dispatches commands; it owns only view state (zoom, scroll, the drag in
progress). Every control is painted and hit-tested through `widgets::hit`, which registers an
automation id and rectangle each frame. The control channel exposes commands, state, that id list,
and synthetic pointer and keyboard input, so an agent can do anything a person can, and verify it
with `engine.inspect` or a screenshot. See [agents.md](agents.md).
