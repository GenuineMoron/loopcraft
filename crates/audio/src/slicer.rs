//! The Slicer's cuts: which frames of its sample a key plays.

use std::sync::Arc;

use loopcraft_dsp::{AudioBuffer, Slicing};
use loopcraft_project::{Plugin, slicer};

use crate::SampleBank;

/// The sample a Slicer plays and how its parameters cut it: slice `n` (see [`Slicing::bounds`])
/// plays on key `ROOT_KEY + n`. `None` while the sample is not in the bank.
pub fn slices<'a>(p: &Plugin, bank: &'a SampleBank) -> Option<(&'a Arc<AudioBuffer>, Slicing<'a>)> {
    let buf = bank.get(&p.sample)?;
    let slicing = if p.get(slicer::MODE) < 0.5 {
        Slicing::Equal(p.get(slicer::SLICES).round() as usize)
    } else {
        // The more sensitive, the weaker the transients that still start a slice.
        Slicing::Onsets(bank.onsets.get(&p.sample).map_or(&[], |found| &found[..]), (1.0 - p.get(slicer::SENSITIVITY)).powi(2))
    };
    Some((buf, slicing))
}
