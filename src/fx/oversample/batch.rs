//! The 8x path of `FirOversampler` for several channels and a run of frames
//! at a time. The filters of an oversampler have no feedback, so each stage
//! can finish the whole run before the next one starts, and the channels go
//! side by side in one vector. Each sum adds the same products in the same
//! order as `FirOversampler`, so the result is the same bit for bit.
use super::{FirOversampler, INNER, OUTER, OUTER_MID};

/// The most frames that one call takes.
pub(crate) const BATCH: usize = 32;
/// The samples of a full batch at eight times the rate.
pub(crate) const BATCH_8X: usize = 8 * BATCH;
/// After this many frames of silence the filters hold only silence: more
/// than the up and the down path together remember.
pub(crate) const MEMORY: usize = 256;

const _: () = assert!(MEMORY > 2 * FirOversampler::LATENCY_8X + 8);

/// The input of one filter in time order: the `TAPS - 1` samples before the
/// run, then the run. `LEN` holds both.
#[derive(Clone, Copy)]
struct Line<const TAPS: usize, const LANES: usize, const LEN: usize> {
    samples: [[f32; LANES]; LEN],
    /// The length of the last run.
    run: usize,
}

impl<const TAPS: usize, const LANES: usize, const LEN: usize> Line<TAPS, LANES, LEN> {
    const ZERO: Self = Self {
        samples: [[0.0; LANES]; LEN],
        run: 0,
    };

    /// Move the last run into the past and take the next one.
    #[inline]
    fn take(&mut self, run: impl ExactSizeIterator<Item = [f32; LANES]>) {
        self.samples.copy_within(self.run..self.run + TAPS - 1, 0);
        self.run = run.len();
        for (slot, sample) in self.samples[TAPS - 1..].iter_mut().zip(run) {
            *slot = sample;
        }
    }

    /// The samples up to number `at` of the run, oldest first.
    #[inline]
    fn window(&self, at: usize) -> &[[f32; LANES]] {
        &self.samples[at..at + TAPS]
    }

    /// The taps over the samples up to number `at`, from the newest one.
    #[inline]
    fn dot(&self, taps: &[f32; TAPS], at: usize) -> [f32; LANES] {
        let mut sum = [-0.0_f32; LANES];
        for (tap, sample) in taps.iter().zip(self.window(at).iter().rev()) {
            for (sum, sample) in sum.iter_mut().zip(sample) {
                *sum += tap * sample;
            }
        }
        sum
    }
}

/// One stage up: two samples for each sample.
#[derive(Clone, Copy)]
struct Up<const TAPS: usize, const LANES: usize, const LEN: usize>(Line<TAPS, LANES, LEN>);

impl<const TAPS: usize, const LANES: usize, const LEN: usize> Up<TAPS, LANES, LEN> {
    const ZERO: Self = Self(Line::ZERO);

    #[inline]
    fn run(&mut self, taps: &[f32; TAPS], input: &[[f32; LANES]], out: &mut [[f32; LANES]]) {
        self.0.take(input.iter().copied());
        for (at, pair) in out.as_chunks_mut::<2>().0.iter_mut().enumerate() {
            let even = self.0.dot(taps, at);
            pair[0] = even.map(|sum| 2.0 * sum);
            pair[1] = self.0.window(at)[TAPS / 2];
        }
    }
}

/// One stage down: one sample for each two.
#[derive(Clone, Copy)]
struct Down<const TAPS: usize, const LANES: usize, const LEN: usize> {
    even: Line<TAPS, LANES, LEN>,
    odd: Line<TAPS, LANES, LEN>,
}

impl<const TAPS: usize, const LANES: usize, const LEN: usize> Down<TAPS, LANES, LEN> {
    const ZERO: Self = Self {
        even: Line::ZERO,
        odd: Line::ZERO,
    };

    #[inline]
    fn run(&mut self, taps: &[f32; TAPS], input: &[[f32; LANES]], out: &mut [[f32; LANES]]) {
        let pairs = input.as_chunks::<2>().0;
        self.even.take(pairs.iter().map(|pair| pair[0]));
        self.odd.take(pairs.iter().map(|pair| pair[1]));
        for (at, out) in out.iter_mut().enumerate() {
            let sum = self.even.dot(taps, at);
            let middle = self.odd.window(at)[TAPS / 2 - 1];
            *out = std::array::from_fn(|lane| sum[lane] + 0.5 * middle[lane]);
        }
    }
}

/// The three stages up for `LANES` channels.
#[derive(Clone, Copy)]
pub(crate) struct BatchUp8x<const LANES: usize> {
    s1: Up<64, LANES, 95>,
    s2: Up<12, LANES, 75>,
    s4: Up<8, LANES, 135>,
}

impl<const LANES: usize> BatchUp8x<LANES> {
    pub(crate) const ZERO: Self = Self {
        s1: Up::ZERO,
        s2: Up::ZERO,
        s4: Up::ZERO,
    };

    /// Eight samples in `out` for each of up to `BATCH` frames of `input`.
    pub(crate) fn run(&mut self, input: &[[f32; LANES]], out: &mut [[f32; LANES]]) {
        let n = input.len();
        let mut twice = [[0.0; LANES]; 2 * BATCH];
        let mut four = [[0.0; LANES]; 4 * BATCH];
        let (twice, four) = (&mut twice[..2 * n], &mut four[..4 * n]);
        self.s1.run(&OUTER, input, twice);
        self.s2.run(&INNER, twice, four);
        self.s4.run(&OUTER_MID, four, out);
    }
}

/// The three stages down for `LANES` channels.
#[derive(Clone, Copy)]
pub(crate) struct BatchDown8x<const LANES: usize> {
    s4: Down<8, LANES, 135>,
    s2: Down<12, LANES, 75>,
    s1: Down<64, LANES, 95>,
    /// One sample at four times and one at twice the rate, which make the
    /// delay a whole number of frames.
    held4: [f32; LANES],
    held2: [f32; LANES],
}

impl<const LANES: usize> BatchDown8x<LANES> {
    pub(crate) const ZERO: Self = Self {
        s4: Down::ZERO,
        s2: Down::ZERO,
        s1: Down::ZERO,
        held4: [0.0; LANES],
        held2: [0.0; LANES],
    };

    /// One frame in `out` for each eight samples of `input`.
    pub(crate) fn run(&mut self, input: &[[f32; LANES]], out: &mut [[f32; LANES]]) {
        let n = out.len();
        if n == 0 {
            return;
        }
        // Each stage's output starts with the sample held from the last run.
        let mut four = [[0.0; LANES]; 4 * BATCH + 1];
        let mut twice = [[0.0; LANES]; 2 * BATCH + 1];
        four[0] = self.held4;
        self.s4.run(&OUTER_MID, input, &mut four[1..=4 * n]);
        self.held4 = four[4 * n];
        twice[0] = self.held2;
        self.s2.run(&INNER, &four[..4 * n], &mut twice[1..=2 * n]);
        self.held2 = twice[2 * n];
        self.s1.run(&OUTER, &twice[..2 * n], out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_batch_gives_the_bits_of_the_oversampler_in_any_run_length() {
        let curve = |u: f64| (3.0 * u).tanh() + 0.1 * u * u;
        let mut seed = 0x2545_f491_u32;
        let mut noise = || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed as f32 / u32::MAX as f32 - 0.5
        };
        let input: Vec<[f32; 2]> = (0..2000)
            .map(|at| {
                if (600..1200).contains(&at) {
                    [0.0; 2]
                } else {
                    [noise(), 1e-3 * noise()]
                }
            })
            .collect();
        let mut single = [FirOversampler::new(false); 2];
        let (mut up, mut down) = (BatchUp8x::ZERO, BatchDown8x::ZERO);
        let mut done = 0;
        for run in [1, 32, 7, 13, 32, 3].into_iter().cycle() {
            let run = &input[done..input.len().min(done + run)];
            if run.is_empty() {
                break;
            }
            let mut high = [[0.0_f32; 2]; BATCH_8X];
            let high = &mut high[..8 * run.len()];
            up.run(run, high);
            for sample in high.iter_mut().flatten() {
                *sample = curve(f64::from(*sample)) as f32;
            }
            let mut out = [[0.0_f32; 2]; BATCH];
            let out = &mut out[..run.len()];
            down.run(high, out);
            for (frame, out) in run.iter().zip(out) {
                for lane in 0..2 {
                    let expected = single[lane].process(f64::from(frame[lane]), curve) as f32;
                    assert_eq!(out[lane].to_bits(), expected.to_bits(), "frame {done}");
                }
                done += 1;
            }
        }
        assert_eq!(done, input.len());
    }

    #[test]
    fn the_filters_forget_everything_within_their_memory() {
        let (mut up, mut down) = (BatchUp8x::ZERO, BatchDown8x::ZERO);
        let mut last = 0;
        for frame in 0..2 * MEMORY {
            let mut high = [[0.0_f32; 1]; 8];
            up.run(&[[if frame == 0 { 1.0 } else { 0.0 }]], &mut high);
            let mut out = [[0.0_f32; 1]];
            down.run(&high, &mut out);
            if out[0][0] != 0.0 {
                last = frame;
            }
        }
        assert!((FirOversampler::LATENCY_8X..MEMORY).contains(&last));
    }
}
