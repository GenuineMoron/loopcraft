//! Convolution with a long impulse response, with no latency. The first [`BLOCK`] taps are applied
//! directly, sample by sample; the rest in the frequency domain, a block at a time: uniformly
//! partitioned overlap-save, the spectra of the past input blocks kept in a delay line and each
//! multiplied by its partition of the response (Stockham, "High-speed convolution and correlation",
//! 1966; Gardner, "Efficient convolution without input-output delay", JAES 43, 1995). What a block
//! of input adds to the tail is only due a block later, which is what leaves the time to work it out.
//!
//! The transform runs once per [`BLOCK`] samples, so the work comes in bursts rather than evenly.
//! shortcut: equal partitions cost in proportion to the response's length (and the direct part to
//! the block's); move to Gardner's growing partitions if long responses at high rates cost too much.

use crate::Fft;

/// Samples per partition, and the taps applied directly.
pub const BLOCK: usize = 512;
/// The bins kept of a block's spectrum: the upper half of a real signal's mirrors the lower.
const BINS: usize = BLOCK + 1;

fn finite(x: f32) -> f32 {
    if x.is_finite() { x } else { 0.0 }
}

/// The sum of the products, in eight lanes so it is worked out eight at a time. Both are whole
/// runs of eight (what is left over is ignored).
fn dot(a: &[f32], b: &[f32]) -> f32 {
    let mut lanes = [0.0f32; 8];
    for (a, b) in a.chunks_exact(8).zip(b.chunks_exact(8)) {
        for ((lane, a), b) in lanes.iter_mut().zip(a).zip(b) {
            *lane += a * b;
        }
    }
    lanes.iter().sum()
}

/// An impulse response made ready to convolve with: slow to make (a transform per [`BLOCK`]
/// taps), so never on the audio thread.
pub struct Impulse {
    /// The first [`BLOCK`] taps.
    head: Vec<f32>,
    /// The spectra of the partitions after them, [`BINS`] each.
    re: Vec<f32>,
    im: Vec<f32>,
}

impl Impulse {
    pub fn new(taps: &[f32]) -> Self {
        let fft = Fft::new(2 * BLOCK);
        let mut head = vec![0.0; BLOCK];
        for (h, tap) in head.iter_mut().zip(taps) {
            *h = finite(*tap);
        }
        let tail = taps.get(BLOCK..).unwrap_or(&[]);
        let (mut re, mut im) = (Vec::with_capacity(tail.len().div_ceil(BLOCK) * BINS), Vec::with_capacity(tail.len().div_ceil(BLOCK) * BINS));
        let (mut a, mut b) = (vec![0.0; 2 * BLOCK], vec![0.0; 2 * BLOCK]);
        for part in tail.chunks(BLOCK) {
            a.fill(0.0);
            b.fill(0.0);
            for (x, tap) in a.iter_mut().zip(part) {
                *x = finite(*tap);
            }
            fft.forward(&mut a, &mut b);
            re.extend(a.iter().take(BINS));
            im.extend(b.iter().take(BINS));
        }
        Impulse { head, re, im }
    }

    /// Its length in taps, rounded up to whole blocks.
    pub fn taps(&self) -> usize {
        BLOCK + self.re.len() / BINS * BLOCK
    }
}

/// One channel's memory of a convolution. It belongs to no response: the one to convolve with is
/// named sample by sample, and may change from one to the next (the tail then steps to the new one).
pub struct Convolver {
    fft: Fft,
    /// The last [`BLOCK`] inputs, newest first from `newest`, each written twice a block apart so
    /// that run never wraps.
    recent: Vec<f32>,
    newest: usize,
    /// The block of input before this one and this one, as far as it has come (`at`).
    window: Vec<f32>,
    at: usize,
    /// What the tail adds to the block now playing.
    due: Vec<f32>,
    /// The spectra of the past input blocks, newest in `slot`, [`BINS`] each.
    past: [Vec<f32>; 2],
    slot: usize,
    slots: usize,
    /// Scratch: a block's transform and the sum of the products.
    work: [Vec<f32>; 2],
    sum: [Vec<f32>; 2],
}

impl Convolver {
    /// With room for responses of up to `max_taps` (a longer one is cut short).
    pub fn new(max_taps: usize) -> Self {
        let slots = max_taps.saturating_sub(BLOCK).div_ceil(BLOCK).max(1);
        let zeros = |n: usize| vec![0.0; n];
        Convolver {
            fft: Fft::new(2 * BLOCK),
            recent: zeros(2 * BLOCK),
            newest: 0,
            window: zeros(2 * BLOCK),
            at: 0,
            due: zeros(BLOCK),
            past: [zeros(slots * BINS), zeros(slots * BINS)],
            slot: 0,
            slots,
            work: [zeros(2 * BLOCK), zeros(2 * BLOCK)],
            sum: [zeros(BINS), zeros(BINS)],
        }
    }

    /// The next sample of `x` convolved with `ir`.
    pub fn process(&mut self, ir: &Impulse, x: f32) -> f32 {
        let x = finite(x);
        self.newest = (self.newest + BLOCK - 1) % BLOCK;
        for at in [self.newest, self.newest + BLOCK] {
            if let Some(s) = self.recent.get_mut(at) {
                *s = x;
            }
        }
        let direct = self.recent.get(self.newest..self.newest + BLOCK).map_or(0.0, |recent| dot(recent, &ir.head));
        let y = direct + self.due.get(self.at).copied().unwrap_or(0.0);
        if let Some(s) = self.window.get_mut(BLOCK + self.at) {
            *s = x;
        }
        self.at += 1;
        if self.at >= BLOCK {
            self.at = 0;
            self.tail(ir);
        }
        y
    }

    /// A block of input is complete: works out what the tail adds to the next one.
    fn tail(&mut self, ir: &Impulse) {
        let Convolver { fft, window, due, past: [past_re, past_im], slot, slots, work: [re, im], sum: [sum_re, sum_im], .. } = self;
        re.clone_from(window);
        im.fill(0.0);
        fft.forward(re, im);
        *slot = (*slot + *slots - 1) % *slots;
        for (past, now) in [(&mut *past_re, &*re), (&mut *past_im, &*im)] {
            for (kept, bin) in past.iter_mut().skip(*slot * BINS).zip(now.iter().take(BINS)) {
                *kept = *bin;
            }
        }
        sum_re.fill(0.0);
        sum_im.fill(0.0);
        // Partition `n` of the response meets the input of `n` blocks ago.
        for (n, (h_re, h_im)) in ir.re.chunks_exact(BINS).zip(ir.im.chunks_exact(BINS)).take(*slots).enumerate() {
            let from = (*slot + n) % *slots * BINS;
            let (Some(x_re), Some(x_im)) = (past_re.get(from..from + BINS), past_im.get(from..from + BINS)) else { break };
            let bins = x_re.iter().zip(x_im).zip(h_re.iter().zip(h_im));
            for ((sum_re, sum_im), ((x_re, x_im), (h_re, h_im))) in sum_re.iter_mut().zip(sum_im.iter_mut()).zip(bins) {
                *sum_re += x_re * h_re - x_im * h_im;
                *sum_im += x_re * h_im + x_im * h_re;
            }
        }
        for (k, (sum_re, sum_im)) in sum_re.iter().zip(sum_im.iter()).enumerate() {
            for (at, sign) in [(k, 1.0), (2 * BLOCK - k, -1.0)] {
                if let (Some(re), Some(im)) = (re.get_mut(at), im.get_mut(at)) {
                    (*re, *im) = (*sum_re, *sum_im * sign);
                }
            }
        }
        fft.inverse(re, im);
        // The second half of the circular result is the part no wrap-around has touched.
        for (due, y) in due.iter_mut().zip(re.iter().skip(BLOCK)) {
            *due = finite(*y);
        }
        window.copy_within(BLOCK.., 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Noise;

    fn noise(seed: u32, len: usize) -> Vec<f32> {
        let mut noise = Noise(seed);
        (0..len).map(|_| noise.next()).collect()
    }

    /// The convolution as its definition has it.
    fn naive(x: &[f32], h: &[f32]) -> Vec<f32> {
        (0..x.len()).map(|n| h.iter().take(n + 1).enumerate().map(|(m, tap)| f64::from(*tap) * f64::from(x[n - m])).sum::<f64>() as f32).collect()
    }

    fn apart(a: &[f32], b: &[f32]) -> f32 {
        assert_eq!(a.len(), b.len());
        a.iter().zip(b).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max)
    }

    #[test]
    fn the_partitioned_convolution_matches_the_direct_one_with_no_latency() {
        let x = noise(7, 4000);
        // Shorter than the direct part, one tap into the tail, part of a partition, several.
        for taps in [1, 100, BLOCK, BLOCK + 1, 1300, 2600] {
            let h: Vec<f32> = noise(taps as u32, taps).iter().map(|tap| tap * 0.1).collect();
            let (ir, mut c) = (Impulse::new(&h), Convolver::new(4000));
            let y: Vec<f32> = x.iter().map(|s| c.process(&ir, *s)).collect();
            assert!(apart(&y, &naive(&x, &h)) < 2e-3, "{taps} taps: {}", apart(&y, &naive(&x, &h)));
            assert!(ir.taps() >= taps && ir.taps() < taps + 2 * BLOCK);
        }
    }

    #[test]
    fn an_impulse_plays_the_response_and_a_response_too_long_or_broken_input_is_safe() {
        let h = noise(3, 3000);
        let (ir, mut c) = (Impulse::new(&h), Convolver::new(3000));
        let y: Vec<f32> = (0..3200).map(|i| c.process(&ir, if i == 0 { 1.0 } else { 0.0 })).collect();
        assert!(apart(&y[..3000], &h) < 1e-4 && y[3000..].iter().all(|s| s.abs() < 1e-4));

        // Room for 1024 taps only: the response is cut there. Input that is not a number counts as silence.
        let mut small = Convolver::new(2 * BLOCK);
        let y: Vec<f32> = (0..3200).map(|i| small.process(&ir, [1.0, f32::NAN, f32::INFINITY].get(i).copied().unwrap_or(0.0))).collect();
        assert!(apart(&y[..2 * BLOCK], &h[..2 * BLOCK]) < 1e-4 && y[2 * BLOCK..].iter().all(|s| s.abs() < 1e-4));
        let broken = Impulse::new(&[f32::NAN, 0.5]);
        assert_eq!((0..3).map(|i| small.process(&broken, if i == 0 { 1.0 } else { 0.0 })).collect::<Vec<_>>()[..2], [0.0, 0.5]);
    }
}
