//! The offline render as something that can be put down and picked up again: [`Offline`] makes the
//! same blocks in the same order as one uninterrupted render, so a render done a slice at a time
//! (on a worker, or between the frames of an interface that has no threads) is the same to the bit.

use std::sync::Arc;

use loopcraft_dsp::AudioBuffer;
use loopcraft_project::{Project, Tick};

use crate::{MAX_RENDER_FRAMES, PlayMode, Renderer, SampleBank};

const BLOCK: usize = 1024;

enum Phase {
    /// Whole blocks until the song has stopped itself, what the mix is late by and the tail
    /// ([`crate::render_offline`]).
    Whole {
        held: usize,
        tail: usize,
    },
    /// The span, in blocks that end on its end ([`crate::render_span`]).
    Body,
    /// What the mix is late by, then the tail, of a span.
    Held(usize),
    Tail(usize),
    Done,
}

/// An offline render in progress.
pub struct Offline {
    r: Renderer,
    out: AudioBuffer,
    /// Frames still to cut from the start: the mix is late by what its effects look ahead, so the
    /// song begins where it does without them, and that much more is rendered once it has ended.
    late: usize,
    /// How many frames are the span itself.
    body: usize,
    /// The longest tail, in frames.
    tail: usize,
    phase: Phase,
}

impl Offline {
    fn new(project: Arc<Project>, bank: Arc<SampleBank>, sample_rate: u32, mode: PlayMode, max_tail_secs: f32) -> Self {
        let mut r = Renderer::new(project, bank, sample_rate as f32);
        r.mode = mode;
        r.looping = false;
        let tail = (max_tail_secs.max(0.0) * sample_rate as f32) as usize;
        Offline { late: r.latency(), r, out: AudioBuffer { sample_rate, channels: vec![Vec::new(), Vec::new()] }, body: 0, tail, phase: Phase::Body }
    }

    /// A pattern or the whole song once, plus the effect tail (until silence, at most `max_tail_secs`).
    pub fn whole(project: Arc<Project>, bank: Arc<SampleBank>, sample_rate: u32, mode: PlayMode, max_tail_secs: f32) -> Self {
        let mut o = Self::new(project, bank, sample_rate, mode, max_tail_secs);
        o.r.play();
        o.phase = Phase::Whole { held: o.late, tail: o.tail };
        o
    }

    /// `span` of the song or, with `None`, the pattern or whole song of `mode` once, then the tail.
    pub fn span(project: Arc<Project>, bank: Arc<SampleBank>, sample_rate: u32, mode: PlayMode, span: Option<(Tick, Tick)>, max_tail_secs: f32) -> Self {
        let mut o = Self::new(project, bank, sample_rate, mode, max_tail_secs);
        // The span is the loop region, so notes past its end never start; blocks end on it, so it never wraps.
        o.r.looping = span.is_some();
        o.r.set_loop(span);
        o.r.seek(span.map_or(0.0, |(start, _)| f64::from(start)));
        o.r.play();
        o
    }

    /// Renders `frames` more frames (a block at most); whether they were silent.
    fn more(&mut self, frames: usize) -> bool {
        let mut block = [0.0f32; BLOCK * 2];
        let block = &mut block[..frames.min(BLOCK) * 2];
        self.r.render(block);
        let cut = self.late.min(block.len() / 2);
        self.late -= cut;
        for f in block.chunks_exact(2).skip(cut) {
            for (c, s) in self.out.channels.iter_mut().zip(f) {
                c.push(*s);
            }
        }
        block.iter().all(|s| s.abs() < 1e-4)
    }

    /// The next block, or the step from one phase to the next.
    fn block(&mut self) {
        self.phase = match self.phase {
            // An empty song has no end: render nothing rather than forever.
            Phase::Whole { .. } if self.r.end_tick().is_none() || self.out.frames() >= MAX_RENDER_FRAMES => Phase::Done,
            Phase::Whole { held, tail } => {
                let quiet = self.more(BLOCK);
                match (self.r.playing, held) {
                    (true, _) => Phase::Whole { held, tail },
                    (false, 1..) => Phase::Whole { held: held.saturating_sub(BLOCK), tail },
                    (false, 0) if tail == 0 || (quiet && self.r.voices.is_empty()) => Phase::Done,
                    (false, 0) => Phase::Whole { held, tail: tail.saturating_sub(BLOCK) },
                }
            }
            Phase::Body => {
                // Less a hair, so the rounding of the playhead never adds a frame.
                let left = match self.r.wrap() {
                    (_, Some(end)) if self.body < MAX_RENDER_FRAMES => ((end - self.r.pos) / self.r.ticks_per_sample(self.r.block_tempo()) - 1e-6).ceil(),
                    _ => 0.0,
                };
                if left < 1.0 {
                    self.r.playing = false;
                    // Nothing played (an empty song): nothing rings out either.
                    if self.body == 0 {
                        self.tail = 0;
                    }
                    Phase::Held(if self.body == 0 { 0 } else { self.r.latency() })
                } else {
                    let frames = (left as usize).min(BLOCK);
                    self.more(frames);
                    self.body += frames;
                    Phase::Body
                }
            }
            Phase::Held(0) => Phase::Tail(self.tail),
            Phase::Held(held) => {
                let frames = held.min(BLOCK);
                self.more(frames);
                Phase::Held(held - frames)
            }
            Phase::Tail(0) | Phase::Done => Phase::Done,
            Phase::Tail(tail) => {
                let frames = tail.min(BLOCK);
                if self.more(frames) && self.r.voices.is_empty() { Phase::Done } else { Phase::Tail(tail - frames) }
            }
        };
    }

    /// Renders on for some `frames` (whole blocks: it stops at the first block boundary at or past
    /// them). Whether there is more to render.
    pub fn step(&mut self, frames: usize) -> bool {
        let until = self.rendered().saturating_add(frames);
        while !matches!(self.phase, Phase::Done) && self.rendered() < until {
            self.block();
        }
        !matches!(self.phase, Phase::Done)
    }

    /// Frames made so far: what tells how far along the render is.
    pub fn rendered(&self) -> usize {
        self.out.frames()
    }

    /// The audio, and how many of its frames are the span itself (all of them, where the render
    /// was of the whole).
    pub fn finish(self) -> (AudioBuffer, usize) {
        (self.out, self.body)
    }

    /// The render from here to its end.
    pub fn run(mut self) -> (AudioBuffer, usize) {
        while self.step(usize::MAX) {}
        self.finish()
    }
}
