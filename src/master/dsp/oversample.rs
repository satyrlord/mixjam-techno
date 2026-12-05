use super::*;

/// The taps at odd offsets from the centre of a Kaiser-windowed halfband
/// low-pass with `2 TAPS - 1` taps. Its other taps are zero except the
/// centre, which is one half. The taps sum to one half, so DC passes exactly.
pub(crate) fn halfband<const TAPS: usize>(beta: f64) -> [f32; TAPS] {
    let middle = (TAPS - 1) as f64;
    let raw: [f64; TAPS] = std::array::from_fn(|j| {
        let offset = 2.0 * j as f64 - middle;
        0.5 * sinc(offset / 2.0) * kaiser(offset, middle, beta)
    });
    let sum: f64 = raw.iter().sum();
    raw.map(|tap| (tap * 0.5 / sum) as f32)
}

/// The outer stage, between the mix rate and twice it: 127 taps, which
/// pass up to 20 kHz and stop from 24 kHz by about 90 dB.
pub(crate) static OUTER: LazyLock<[f32; 64]> = LazyLock::new(|| {
    #[cfg(test)]
    TABLE_INITIALIZATIONS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    halfband(9.0)
});
/// The inner stage, between twice and four times the mix rate: 23 taps.
pub(crate) static INNER: LazyLock<[f32; 12]> = LazyLock::new(|| {
    #[cfg(test)]
    TABLE_INITIALIZATIONS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    halfband(9.0)
});

/// One channel of one halfband stage, up and down. `TAPS - 1` is odd, so
/// every tap that the polyphase sums use is nonzero.
#[derive(Clone, Copy)]
pub(crate) struct Halfband<const TAPS: usize> {
    input: History<TAPS>,
    even: History<TAPS>,
    odd: History<TAPS>,
}
impl<const TAPS: usize> Halfband<TAPS> {
    pub(crate) const ZERO: Self = Self {
        input: History::ZERO,
        even: History::ZERO,
        odd: History::ZERO,
    };

    /// Two output samples for one input sample.
    #[inline]
    pub(crate) fn up(&mut self, taps: &[f32; TAPS], sample: f32) -> [f32; 2] {
        self.up_filtered::<false, TAPS>(taps, sample, false)
    }

    #[inline]
    fn up_filtered<const GROUPED: bool, const USED: usize>(
        &mut self,
        taps: &[f32; USED],
        sample: f32,
        avx2_fma: bool,
    ) -> [f32; 2] {
        let input = self
            .input
            .push(sample)
            .first_chunk()
            .expect("FIR taps fit the history");
        let even = if GROUPED {
            dot_lanes::<USED>(taps, input, avx2_fma)
        } else {
            dot::<USED>(taps, input)
        };
        [2.0 * even, input[USED / 2 - 1]]
    }
    /// One output sample for two input samples.
    #[inline]
    pub(crate) fn down(&mut self, taps: &[f32; TAPS], [even, odd]: [f32; 2]) -> f32 {
        self.down_filtered::<false, TAPS>(taps, [even, odd], false)
    }

    #[inline]
    fn down_filtered<const GROUPED: bool, const USED: usize>(
        &mut self,
        taps: &[f32; USED],
        [even, odd]: [f32; 2],
        avx2_fma: bool,
    ) -> f32 {
        let even = self
            .even
            .push(even)
            .first_chunk()
            .expect("FIR taps fit the history");
        let odd = self.odd.push(odd);
        let sum = if GROUPED {
            dot_lanes::<USED>(taps, even, avx2_fma)
        } else {
            dot::<USED>(taps, even)
        };
        sum + 0.5 * odd[USED / 2]
    }
}

/// Hoisted live saturation tables and CPU feature flag for block processing.
#[derive(Clone, Copy)]
pub(crate) struct LiveSatTables<'a, const TAPS: usize> {
    pub(crate) outer: &'a [f32; TAPS],
    pub(crate) inner: &'a [f32; 12],
    pub(crate) avx2_fma: bool,
}

/// Runs a curve at four times the mix rate for one channel: two halfband
/// stages up, the curve on each of the four samples, and the same stages
/// down. The output follows the input by a whole number of frames.
#[derive(Clone, Copy)]
pub(crate) struct Oversampler {
    outer: Halfband<64>,
    inner: Halfband<12>,
    /// One sample at twice the rate. It makes the inner stage's delay of
    /// five and a half frames a whole six.
    held: f32,
}
impl Oversampler {
    /// 63 frames for the outer stage and 6 for the inner one.
    pub(crate) const LATENCY: usize = 69;

    pub(crate) const ZERO: Self = Self {
        outer: Halfband::ZERO,
        inner: Halfband::ZERO,
        held: 0.0,
    };

    #[cfg(test)]
    #[inline]
    pub(crate) fn process(&mut self, sample: f32, curve: impl FnMut(f32) -> f32) -> f32 {
        self.process_with_outer::<false, 64>(sample, &OUTER, &INNER, false, curve)
    }

    #[inline]
    pub(crate) fn process_live_with_tables<const TAPS: usize>(
        &mut self,
        sample: f32,
        tables: LiveSatTables<'_, TAPS>,
        nonlinear: bool,
        curve: impl FnMut(f32) -> f32,
    ) -> f32 {
        if nonlinear {
            self.process_with_outer::<true, TAPS>(
                sample,
                tables.outer,
                tables.inner,
                tables.avx2_fma,
                curve,
            )
        } else {
            self.process_with_outer::<false, TAPS>(sample, tables.outer, tables.inner, false, curve)
        }
    }

    #[inline]
    fn process_with_outer<const GROUPED: bool, const TAPS: usize>(
        &mut self,
        sample: f32,
        outer: &[f32; TAPS],
        inner: &[f32; 12],
        avx2_fma: bool,
        mut curve: impl FnMut(f32) -> f32,
    ) -> f32 {
        let [a, b] = self
            .outer
            .up_filtered::<GROUPED, TAPS>(outer, sample, avx2_fma);
        let [p0, p1] = self.inner.up_filtered::<GROUPED, 12>(inner, a, avx2_fma);
        let [p2, p3] = self.inner.up_filtered::<GROUPED, 12>(inner, b, avx2_fma);
        let c = self
            .inner
            .down_filtered::<GROUPED, 12>(inner, [curve(p0), curve(p1)], avx2_fma);
        let d = self
            .inner
            .down_filtered::<GROUPED, 12>(inner, [curve(p2), curve(p3)], avx2_fma);
        let pair = [self.held, c];
        self.held = d;
        self.outer
            .down_filtered::<GROUPED, TAPS>(outer, pair, avx2_fma)
    }
}

// Delays and peaks ---------------------------------------------------------------------

/// A delay of exactly `N` frames for one channel.
#[derive(Clone, Copy)]
pub(crate) struct Delay<const N: usize> {
    buffer: [f32; N],
    position: usize,
}
impl<const N: usize> Delay<N> {
    pub(crate) const ZERO: Self = Self {
        buffer: [0.0; N],
        position: 0,
    };

    /// A delay that has held `value` for as long as it reaches.
    pub(crate) const fn filled(value: f32) -> Self {
        Self {
            buffer: [value; N],
            position: 0,
        }
    }

    #[inline]
    pub(crate) fn push(&mut self, sample: f32) -> f32 {
        let out = self.buffer[self.position];
        self.buffer[self.position] = sample;
        self.position = wrap_inc(self.position, N);
        out
    }

    /// Delay by up to the buffer's capacity, including zero frames.
    #[inline]
    pub(crate) fn push_delayed(&mut self, sample: f32, frames: usize) -> f32 {
        debug_assert!(frames <= N);
        let out = if frames == 0 {
            sample
        } else {
            let read = if self.position >= frames {
                self.position - frames
            } else {
                self.position + N - frames
            };
            self.buffer[read]
        };
        self.buffer[self.position] = sample;
        self.position = wrap_inc(self.position, N);
        out
    }
}

/// The three points between two samples, at quarters, as a 32-tap
/// Kaiser-windowed sinc gives them: within 0.06 dB up to 20 kHz. Each
/// phase has unit gain. Store one tap of each phase together for SIMD.
pub(super) static PHASES: LazyLock<[[f32; 4]; 32]> = LazyLock::new(|| {
    #[cfg(test)]
    TABLE_INITIALIZATIONS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let phases: [[f32; 32]; 3] = std::array::from_fn(|phase| {
        let fraction = (phase + 1) as f64 / 4.0;
        // History entry `i` holds the sample `i` frames ago; the interval
        // runs from entry 16 to entry 15.
        let raw: [f64; 32] = std::array::from_fn(|i| {
            let distance = 16.0 - i as f64 - fraction;
            sinc(distance) * kaiser(distance, 17.0, 5.0)
        });
        let sum: f64 = raw.iter().sum();
        raw.map(|tap| (tap / sum) as f32)
    });
    std::array::from_fn(|tap| [phases[0][tap], phases[1][tap], phases[2][tap], 0.0])
});

/// True-peak estimates for one channel by four-times interpolation, in the
/// manner of ITU-R BS.1770: the peak of each interval between samples.
#[derive(Clone, Copy)]
pub(crate) struct TruePeak {
    history: History<32>,
}
impl TruePeak {
    pub(crate) fn prepare() {
        LazyLock::force(&PHASES);
    }

    pub(crate) fn phases() -> &'static [[f32; 4]; 32] {
        &PHASES
    }

    /// The interval that `push` measures starts this many frames before
    /// the sample it takes.
    pub(crate) const DELAY: usize = 16;
    pub(crate) const ZERO: Self = Self {
        history: History::ZERO,
    };

    /// Advance an unused detector so a later reading has the correct history.
    pub(crate) fn advance_silence(&mut self) {
        self.history.push(0.0);
    }

    /// Take the next sample and return the peak of the interval from the
    /// sample `DELAY` frames ago to the next one, both samples included.
    #[inline]
    pub(crate) fn push(&mut self, sample: f32) -> f32 {
        self.push_with_phases(sample, &PHASES)
    }

    #[inline]
    pub(crate) fn push_with_phases(&mut self, sample: f32, phase_taps: &[[f32; 4]; 32]) -> f32 {
        let history = self.history.push(sample);
        let mut phases = [0.0_f32; 4];
        for (&sample, taps) in history.iter().zip(phase_taps.iter()) {
            for (phase, tap) in phases.iter_mut().zip(taps) {
                *phase += sample * tap;
            }
        }
        phases[..3]
            .iter()
            .fold(history[15].abs().max(history[16].abs()), |peak, phase| {
                peak.max(phase.abs())
            })
    }
}

/// A first-order high-pass with a caller-supplied pole that removes the DC
/// offset an asymmetric curve leaves behind.
#[derive(Clone, Copy)]
pub(crate) struct DcBlocker {
    input: f64,
    output: f64,
}
impl DcBlocker {
    pub(crate) const ZERO: Self = Self {
        input: 0.0,
        output: 0.0,
    };

    #[inline]
    pub(crate) fn process(&mut self, sample: f64, pole: f64) -> f64 {
        self.output = flush(sample - self.input + pole * self.output);
        self.input = sample;
        self.output
    }
}

/// Two `DcBlocker`s side by side, one per lane, with the same arithmetic.
#[derive(Clone, Copy)]
pub(crate) struct StereoDcBlocker {
    input: [f64; 2],
    output: [f64; 2],
}
impl StereoDcBlocker {
    pub(crate) const ZERO: Self = Self {
        input: [0.0; 2],
        output: [0.0; 2],
    };

    #[inline]
    pub(crate) fn process(&mut self, sample: [f64; 2], pole: f64) -> [f64; 2] {
        self.output = [
            flush(sample[0] - self.input[0] + pole * self.output[0]),
            flush(sample[1] - self.input[1] + pole * self.output[1]),
        ];
        self.input = sample;
        self.output
    }
}

/// A seeded stand-in for a mix at -18 dBFS RMS: kick-like thumps, a bass
/// line, bursts of noise like hi-hats, and a tone, a little different on
/// each side.
#[cfg(test)]
pub(crate) fn program(frames: usize) -> Vec<(f32, f32)> {
    let mut seed: u32 = 0x1234_5678;
    let mut noise = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        f64::from(seed) / f64::from(u32::MAX) * 2.0 - 1.0
    };
    let beat = (RATE * 60.0 / 128.0) as usize;
    let mut smooth = 0.0;
    let raw: Vec<(f64, f64)> = (0..frames)
        .map(|i| {
            let t = i as f64 / RATE;
            let since = (i % beat) as f64 / RATE;
            let kick = (2.0 * PI * (50.0 + 90.0 * (-since * 30.0).exp()) * since).sin()
                * (-since * 9.0).exp();
            let offbeat = (i / (beat / 2)) % 2 == 1;
            let bass = 0.5 * (2.0 * PI * 55.0 * t).sin() * if offbeat { 1.0 } else { 0.3 };
            let n = noise();
            smooth += (n - smooth) * 0.3;
            let hat = if i % (beat / 2) < beat / 8 {
                (n - smooth) * 0.6
            } else {
                0.0
            };
            let tone = 0.15 * (2.0 * PI * 440.0 * t).sin() * (PI * t).sin().abs();
            (
                kick + bass + hat + tone,
                0.9 * kick + bass + 0.8 * hat - tone,
            )
        })
        .collect();
    let power = raw.iter().map(|(l, r)| (l * l + r * r) / 2.0).sum::<f64>() / frames as f64;
    let scale = db_to_gain(-18.0) / power.sqrt();
    raw.into_iter()
        .map(|(l, r)| ((l * scale) as f32, (r * scale) as f32))
        .collect()
}
