//! Step-sequencer commands: the per-step values the channel rack's graph editor paints, and tools
//! for a whole row (rotate, randomize, clear, copy and paste). A step is the note that starts
//! inside a sixteenth cell and is no longer than one; its key and how late it plays within the cell
//! are free, so these commands and the piano roll still edit the same notes.

use std::sync::{Mutex, PoisonError};

use loopcraft_project::{Note, ROOT_KEY, STEP};
use serde_json::{Value, json};

use crate::commands::{Command, cmd, index, missing, need, notes_mut, num, set_f32};
use crate::{Error, Result, Session};

pub const COMMANDS: &[Command] = &[
    cmd(
        "step.set",
        "Set step values",
        "",
        "",
        "channel?, pattern?, step, velocity? (0–1), pan? (-1–1), pitch? (semitones from the root, ±24), shift? (0–1 of a step)",
        set,
    ),
    cmd("step.rotate", "Rotate steps", "", "", "channel?, pattern?, by (steps; negative is left; the first bar wraps)", rotate),
    cmd("step.randomize", "Randomize steps", "", "", "channel?, pattern?, density (0–1), seed? (the same seed gives the same steps)", randomize),
    cmd("step.clear", "Clear steps", "", "", "channel?, pattern? (longer notes are kept)", clear),
    cmd("step.copyRow", "Copy steps", "", "", "channel?, pattern?", copy_row),
    cmd("step.pasteRow", "Paste steps", "", "", "channel?, pattern? (replaces the row's steps)", paste_row),
];

/// The steps taken by `step.copyRow`. It lives as long as the program, like a system clipboard.
static CLIPBOARD: Mutex<Vec<Note>> = Mutex::new(Vec::new());

fn is_step(n: &Note) -> bool {
    n.len <= STEP
}

fn set(s: &mut Session, p: &Value) -> Result<Value> {
    let step = need(p, "step")?;
    if !(0.0..=4096.0).contains(&step) || step.fract() != 0.0 {
        return Err(Error::BadParam(format!("'step' must be a whole number from 0 to 4096, not {step}")));
    }
    let step = step as u32;
    let note = notes_mut(s, p)?.iter_mut().find(|n| n.start / STEP == step).ok_or_else(|| Error::NotFound(format!("step {step} has no note")))?;
    set_f32(p, "velocity", &mut note.vel, 0.0, 1.0);
    set_f32(p, "pan", &mut note.pan, -1.0, 1.0);
    if let Some(pitch) = num(p, "pitch") {
        note.key = (f64::from(ROOT_KEY) + pitch.clamp(-24.0, 24.0).round()).clamp(0.0, 127.0) as u8;
    }
    if let Some(shift) = num(p, "shift") {
        // Never a whole step late: that would be the next step.
        note.start = step * STEP + ((shift.clamp(0.0, 1.0) * f64::from(STEP)).round() as u32).min(STEP - 1);
    }
    Ok(json!({
        "velocity": note.vel,
        "pan": note.pan,
        "pitch": i32::from(note.key) - i32::from(ROOT_KEY),
        "shift": f64::from(note.start % STEP) / f64::from(STEP),
    }))
}

fn rotate(s: &mut Session, p: &Value) -> Result<Value> {
    let bar = s.project.bar_ticks();
    // Float-to-integer casts saturate, and the remainder is taken before anything is multiplied.
    let by = (need(p, "by")? as i64).rem_euclid(i64::from((bar / STEP).max(1))) as u32;
    for note in notes_mut(s, p)?.iter_mut().filter(|n| n.start < bar) {
        note.start = (note.start + by * STEP) % bar;
    }
    Ok(json!({"by": by}))
}

/// SplitMix64 (Steele, Lea and Flood, "Fast splittable pseudorandom number generators", 2014):
/// the next number in 0..1.
fn unit(state: &mut u64) -> f64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
}

/// Replaces the first bar with steps switched on at random; `density` is the chance of each.
fn randomize(s: &mut Session, p: &Value) -> Result<Value> {
    let density = need(p, "density")?.clamp(0.0, 1.0);
    // Without a seed, the revision: a different roll every time, yet repeatable from the same state.
    let seed = index(p, "seed", s.revision as usize)? as u64;
    let steps = s.project.bar_ticks() / STEP;
    let notes = notes_mut(s, p)?;
    notes.retain(|n| n.start >= steps * STEP);
    let (kept, mut state) = (notes.len(), seed);
    for step in 0..steps {
        if unit(&mut state) < density {
            notes.push(Note { start: step * STEP, ..Note::default() });
        }
    }
    Ok(json!({"steps": notes.len() - kept, "seed": seed}))
}

fn clear(s: &mut Session, p: &Value) -> Result<Value> {
    let notes = notes_mut(s, p)?;
    let before = notes.len();
    notes.retain(|n| !is_step(n));
    Ok(json!({"steps": before - notes.len()}))
}

fn copy_row(s: &mut Session, p: &Value) -> Result<Value> {
    let (ch, pat) = (index(p, "channel", s.channel)?, index(p, "pattern", s.pattern)?);
    let id = s.project.channels.get(ch).ok_or_else(|| missing("channel", ch))?.id;
    let pattern = s.project.patterns.get(pat).ok_or_else(|| missing("pattern", pat))?;
    let steps: Vec<Note> = pattern.notes.get(&id).into_iter().flatten().filter(|n| is_step(n)).cloned().collect();
    let count = steps.len();
    *CLIPBOARD.lock().unwrap_or_else(PoisonError::into_inner) = steps;
    Ok(json!({"steps": count}))
}

fn paste_row(s: &mut Session, p: &Value) -> Result<Value> {
    let steps = CLIPBOARD.lock().unwrap_or_else(PoisonError::into_inner).clone();
    if steps.is_empty() {
        return Err(Error::BadParam("no steps have been copied (step.copyRow)".into()));
    }
    let notes = notes_mut(s, p)?;
    notes.retain(|n| !is_step(n));
    notes.extend(steps.iter().cloned());
    Ok(json!({"steps": steps.len()}))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(s: &mut Session, id: &str, p: Value) -> Value {
        s.execute(id, &p).unwrap_or_else(|e| panic!("{id} {p}: {e}"))
    }

    /// The (start, key) of every note of channel `ch` in the first pattern, in time order.
    fn row(s: &Session, ch: usize) -> Vec<(u32, u8)> {
        let id = s.project.channels[ch].id;
        let mut notes: Vec<_> = s.project.patterns[0].notes.get(&id).into_iter().flatten().map(|n| (n.start, n.key)).collect();
        notes.sort_unstable();
        notes
    }

    #[test]
    fn set_edits_the_note_in_the_step_cell() {
        let mut s = Session::default();
        run(&mut s, "channel.step", json!({"channel": 0, "step": 4}));
        let out = run(&mut s, "step.set", json!({"channel": 0, "step": 4, "velocity": 0.25, "pan": -3, "pitch": 7, "shift": 0.5}));
        assert_eq!(out, json!({"velocity": 0.25, "pan": -1.0, "pitch": 7, "shift": 0.5}));
        let note = s.project.patterns[0].notes[&1][0].clone();
        assert_eq!((note.start, note.key, note.vel, note.pan), (4 * STEP + 12, ROOT_KEY + 7, 0.25, -1.0));
        // The shifted step is still step 4: values address it by cell, and are clamped.
        let out = run(&mut s, "step.set", json!({"channel": 0, "step": 4, "pitch": -99, "shift": 1}));
        assert_eq!((out["pitch"].as_i64(), s.project.patterns[0].notes[&1][0].start), (Some(-24), 4 * STEP + STEP - 1));
        assert_eq!(run(&mut s, "step.set", json!({"channel": 0, "step": 4, "shift": 0}))["shift"], 0.0);
        let before = s.project.clone();
        for bad in [
            json!({"channel": 0, "step": 5, "velocity": 1}),
            json!({"channel": 0, "step": -1}),
            json!({"channel": 0, "step": 1e9}),
            json!({"channel": 0, "step": 4.5}),
        ] {
            assert!(s.execute("step.set", &bad).is_err(), "{bad}");
        }
        assert!(s.execute("step.set", &json!({"channel": 0})).is_err() && s.execute("step.set", &json!({"channel": 99, "step": 4})).is_err());
        assert_eq!(*before, *s.project, "a failed command changes nothing");
    }

    #[test]
    fn channel_step_toggles_a_shifted_pitched_step_off() {
        let mut s = Session::default();
        run(&mut s, "channel.step", json!({"channel": 0, "step": 2}));
        run(&mut s, "step.set", json!({"channel": 0, "step": 2, "pitch": 5, "shift": 0.9}));
        assert_eq!(row(&s, 0), [(2 * STEP + 22, ROOT_KEY + 5)]);
        assert_eq!(run(&mut s, "channel.step", json!({"channel": 0, "step": 2, "on": true}))["on"], true);
        assert_eq!(row(&s, 0).len(), 1, "switching a lit step on adds nothing");
        assert_eq!(run(&mut s, "channel.step", json!({"channel": 0, "step": 2}))["on"], false);
        assert!(row(&s, 0).is_empty());
    }

    #[test]
    fn rotate_wraps_the_first_bar() {
        let mut s = Session::default();
        for step in [0, 15] {
            run(&mut s, "channel.step", json!({"channel": 0, "step": step}));
        }
        run(&mut s, "step.set", json!({"channel": 0, "step": 0, "shift": 0.25}));
        run(&mut s, "note.add", json!({"channel": 0, "start": 400, "key": 64}));
        run(&mut s, "step.rotate", json!({"channel": 0, "by": 1}));
        assert_eq!(row(&s, 0), [(0, ROOT_KEY), (STEP + 6, ROOT_KEY), (400, 64)], "the shift travels with the step; later bars stay");
        // 16 steps to the bar: 35 right is 3 right, 17 left is 1 left.
        assert_eq!(run(&mut s, "step.rotate", json!({"channel": 0, "by": 35}))["by"], 3);
        assert_eq!(row(&s, 0), [(3 * STEP, ROOT_KEY), (4 * STEP + 6, ROOT_KEY), (400, 64)]);
        run(&mut s, "step.rotate", json!({"channel": 0, "by": -17}));
        assert_eq!(row(&s, 0), [(2 * STEP, ROOT_KEY), (3 * STEP + 6, ROOT_KEY), (400, 64)]);
        run(&mut s, "step.rotate", json!({"channel": 0, "by": -1e300}));
        assert!(s.execute("step.rotate", &json!({"channel": 0})).is_err() && s.execute("step.rotate", &json!({"channel": 9, "by": 1})).is_err());
    }

    #[test]
    fn row_tools_work_on_a_bar_of_the_time_signature() {
        let mut s = Session::default();
        run(&mut s, "pattern.timeSignature", json!({"numerator": 3, "denominator": 4}));
        // A note in the second bar of 3/4, which would be inside the first bar of 4/4.
        run(&mut s, "note.add", json!({"channel": 0, "start": 13 * STEP, "key": 64}));
        run(&mut s, "channel.step", json!({"channel": 0, "step": 11}));
        run(&mut s, "step.rotate", json!({"channel": 0, "by": 1}));
        assert_eq!(row(&s, 0), [(0, ROOT_KEY), (13 * STEP, 64)], "twelve steps wrap; the next bar stays");
        assert_eq!(run(&mut s, "step.rotate", json!({"channel": 0, "by": -13}))["by"], 11);
        assert_eq!(row(&s, 0), [(11 * STEP, ROOT_KEY), (13 * STEP, 64)]);
        assert_eq!(run(&mut s, "step.randomize", json!({"channel": 0, "density": 1}))["steps"], 12);
        assert_eq!(row(&s, 0).len(), 13);
        assert_eq!(run(&mut s, "channel.fillSteps", json!({"channel": 0, "every": 4}))["steps"], 3);
        assert_eq!(row(&s, 0), [(0, ROOT_KEY), (4 * STEP, ROOT_KEY), (8 * STEP, ROOT_KEY), (13 * STEP, 64)]);
        // 6/8 is twelve steps too; 7/8 is fourteen.
        run(&mut s, "pattern.timeSignature", json!({"numerator": 7, "denominator": 8}));
        assert_eq!(run(&mut s, "channel.fillSteps", json!({"channel": 0, "every": 2}))["steps"], 7);
        assert_eq!(run(&mut s, "step.randomize", json!({"channel": 0, "density": 1}))["steps"], 14);
    }

    #[test]
    fn randomize_is_deterministic_for_a_seed() {
        let mut s = Session::default();
        run(&mut s, "note.add", json!({"channel": 0, "start": 400, "key": 64}));
        let count = run(&mut s, "step.randomize", json!({"channel": 0, "density": 0.5, "seed": 7}))["steps"].as_u64().unwrap();
        let first = row(&s, 0);
        assert!((1..16).contains(&count) && first.len() as u64 == count + 1 && first.contains(&(400, 64)), "{first:?}");
        run(&mut s, "step.randomize", json!({"channel": 0, "density": 0.5, "seed": 8}));
        assert_ne!(row(&s, 0), first);
        run(&mut s, "step.randomize", json!({"channel": 0, "density": 0.5, "seed": 7}));
        assert_eq!(row(&s, 0), first);
        assert_eq!(run(&mut s, "step.randomize", json!({"channel": 0, "density": 9}))["steps"], 16);
        assert_eq!(run(&mut s, "step.randomize", json!({"channel": 0, "density": -1}))["steps"], 0);
        for bad in [json!({"channel": 0}), json!({"channel": 0, "density": 0.5, "seed": -1}), json!({"pattern": 9, "density": 0.5})] {
            assert!(s.execute("step.randomize", &bad).is_err(), "{bad}");
        }
    }

    // The only test that touches the clipboard, which the whole test binary shares.
    #[test]
    fn rows_copy_paste_and_clear() {
        let mut s = Session::default();
        assert!(s.execute("step.pasteRow", &json!({"channel": 1})).is_err(), "nothing copied yet");
        for step in [0, 6] {
            run(&mut s, "channel.step", json!({"channel": 0, "step": step}));
        }
        run(&mut s, "step.set", json!({"channel": 0, "step": 6, "pitch": 3, "shift": 0.5}));
        run(&mut s, "note.add", json!({"channel": 0, "start": 96, "len": 96, "key": 62}));
        let revision = s.revision;
        assert_eq!(run(&mut s, "step.copyRow", json!({"channel": 0}))["steps"], 2);
        assert_eq!(s.revision, revision, "copying edits nothing");
        run(&mut s, "channel.step", json!({"channel": 1, "step": 9}));
        run(&mut s, "note.add", json!({"channel": 1, "start": 192, "len": 48, "key": 70}));
        assert_eq!(run(&mut s, "step.pasteRow", json!({"channel": 1}))["steps"], 2);
        assert_eq!(row(&s, 1), [(0, ROOT_KEY), (6 * STEP + 12, ROOT_KEY + 3), (192, 70)], "steps are replaced, longer notes kept");
        assert_eq!(run(&mut s, "step.clear", json!({"channel": 0}))["steps"], 2);
        assert_eq!(row(&s, 0), [(96, 62)]);
        assert!(s.execute("step.clear", &json!({"channel": 9})).is_err() && s.execute("step.copyRow", &json!({"pattern": 9})).is_err());
        // Copying a row without steps empties the clipboard.
        assert_eq!(run(&mut s, "step.copyRow", json!({"channel": 0}))["steps"], 0);
        assert!(s.execute("step.pasteRow", &json!({"channel": 1})).is_err());
    }
}
