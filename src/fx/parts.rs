//! Parts that the delay and the reverb share. Delay lines live on the heap
//! and are sized when an effect is built, so processing never allocates.
use super::RenderQuality;
use crate::master::dsp::{LookaheadGain, RATE, TruePeak, db_to_gain, flush, gain_to_db, pole};
use std::f64::consts::{PI, TAU};

mod lines;
pub(crate) use lines::*;

/// The coefficient and gain of a first-order shelf of `db` at `hz`.
fn shelf_params(hz: f64, db: f64, high: bool) -> (f64, f64) {
    let linear = db_to_gain(db);
    let root = linear.sqrt();
    let tan = (PI * hz.clamp(10.0, 0.49 * RATE) / RATE).tan();
    let w = if high { tan * root } else { tan / root };
    (w / (1.0 + w), linear - 1.0)
}

/// Pure-AVX2 (no FMA) 4-wide shelf filter over 16 lanes, bit-identical to `ShelfBank::step`.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn shelf_step_16_avx2(
    samples_ptr: *mut f64,
    state_ptr: *mut f64,
    coeff_ptr: *const f64,
    gain_ptr: *const f64,
    high: bool,
) {
    use std::arch::x86_64::*;
    let sign_bit = _mm256_set1_pd(-0.0);
    let denorm_eps = _mm256_set1_pd(1e-24);
    for chunk in (0..16).step_by(4) {
        // SAFETY: Caller guarantees each pointer addresses at least 16 `f64` elements,
        // `samples_ptr` and `state_ptr` do not alias, and `chunk + 4 <= 16`.
        unsafe {
            let s = _mm256_loadu_pd(samples_ptr.add(chunk));
            let st = _mm256_loadu_pd(state_ptr.add(chunk));
            let c = _mm256_loadu_pd(coeff_ptr.add(chunk));
            let g = _mm256_loadu_pd(gain_ptr.add(chunk));
            let v = _mm256_mul_pd(_mm256_sub_pd(s, st), c);
            let low = _mm256_add_pd(v, st);
            let raw = _mm256_add_pd(low, v);
            let abs = _mm256_andnot_pd(sign_bit, raw);
            let keep = _mm256_cmp_pd(abs, denorm_eps, _CMP_NLT_UQ);
            let flushed = _mm256_and_pd(raw, keep);
            _mm256_storeu_pd(state_ptr.add(chunk), flushed);
            let band = if high { _mm256_sub_pd(s, low) } else { low };
            let out = _mm256_add_pd(s, _mm256_mul_pd(g, band));
            _mm256_storeu_pd(samples_ptr.add(chunk), out);
        }
    }
}

/// `N` first-order shelves that run together, all low or all high.
#[derive(Clone, Copy)]
pub(super) struct ShelfBank<const N: usize> {
    gain: [f64; N],
    coeff: [f64; N],
    state: [f64; N],
}
impl<const N: usize> ShelfBank<N> {
    pub(super) fn new() -> Self {
        Self {
            gain: [0.0; N],
            coeff: [0.0; N],
            state: [0.0; N],
        }
    }
    pub(super) fn clear(&mut self) {
        self.state = [0.0; N];
    }
    pub(super) fn clear_line(&mut self, i: usize) {
        self.state[i] = 0.0;
    }
    pub(super) fn tune_low(&mut self, i: usize, hz: f64, db: f64) {
        (self.coeff[i], self.gain[i]) = shelf_params(hz, db, false);
    }
    pub(super) fn tune_high(&mut self, i: usize, hz: f64, db: f64) {
        (self.coeff[i], self.gain[i]) = shelf_params(hz, db, true);
    }
    #[inline(always)]
    fn step(&mut self, samples: &mut [f64; N], high: bool) {
        #[cfg(target_arch = "x86_64")]
        if N == 16 && crate::master::dsp::has_avx2_fma() {
            // SAFETY: `N == 16`, array pointers cover 16 `f64` elements, and AVX2 is verified.
            unsafe {
                shelf_step_16_avx2(
                    samples.as_mut_ptr(),
                    self.state.as_mut_ptr(),
                    self.coeff.as_ptr(),
                    self.gain.as_ptr(),
                    high,
                );
            }
            return;
        }
        for (sample, (state, (&coeff, &gain))) in samples
            .iter_mut()
            .zip(self.state.iter_mut().zip(self.coeff.iter().zip(&self.gain)))
        {
            let v = (*sample - *state) * coeff;
            let low = v + *state;
            *state = flush(low + v);
            let band = if high { *sample - low } else { low };
            *sample += gain * band;
        }
    }
    #[inline]
    pub(super) fn process_low(&mut self, samples: &mut [f64; N]) {
        self.step(samples, false);
    }
    #[inline]
    pub(super) fn process_high(&mut self, samples: &mut [f64; N]) {
        self.step(samples, true);
    }
}

/// Zero-delay-feedback TPT state-variable filter with soft peak saturation at high resonance.
#[derive(Clone, Copy, Default)]
pub(super) struct Svf {
    g: f64,
    k: f64,
    ic1: f64,
    ic2: f64,
}
impl Svf {
    pub(super) fn tune(&mut self, hz: f64, q: f64) {
        self.g = (PI * hz.clamp(10.0, 0.49 * RATE) / RATE).tan();
        self.k = 1.0 / q.clamp(0.5, 6.0);
    }
    pub(super) fn clear(&mut self) {
        self.ic1 = 0.0;
        self.ic2 = 0.0;
    }
    #[inline]
    fn step(&mut self, x: f64) -> (f64, f64, f64) {
        let a1 = 1.0 / (1.0 + self.g * (self.g + self.k));
        let a2 = self.g * a1;
        let a3 = self.g * a2;
        let v3 = x - self.ic2;
        let raw_v1 = a1 * self.ic1 + a2 * v3;
        let v1 = if self.k < 1.2 {
            2.0 * (0.5 * raw_v1).tanh()
        } else {
            raw_v1
        };
        let v2 = self.ic2 + a2 * self.ic1 + a3 * v3;
        self.ic1 = flush(2.0 * v1 - self.ic1);
        self.ic2 = flush(2.0 * v2 - self.ic2);
        let high = x - self.k * v1 - v2;
        (v2, v1, high)
    }
    #[inline]
    pub(super) fn low(&mut self, x: f64) -> f64 {
        self.step(x).0
    }
    #[inline]
    pub(super) fn high(&mut self, x: f64) -> f64 {
        self.step(x).2
    }
}

/// A one-pole filter in topology-preserving form: stable at any corner and
/// under fast changes.
#[derive(Clone, Copy, Default)]
pub(super) struct OnePole {
    gain: f64,
    state: f64,
}
impl OnePole {
    pub(super) fn tune(&mut self, hz: f64) {
        let warped = (PI * hz.clamp(1.0, 0.49 * RATE) / RATE).tan();
        self.gain = warped / (1.0 + warped);
    }
    pub(super) fn clear(&mut self) {
        self.state = 0.0;
    }
    #[inline]
    pub(super) fn low(&mut self, input: f64) -> f64 {
        let v = (input - self.state) * self.gain;
        let output = v + self.state;
        self.state = flush(output + v);
        output
    }
    #[inline]
    pub(super) fn high(&mut self, input: f64) -> f64 {
        input - self.low(input)
    }
}

/// A high-pass and a low-pass of two poles each: 12 dB per octave on both
/// sides of the band.
#[derive(Clone, Copy, Default)]
pub(super) struct Tone {
    high: [OnePole; 2],
    low: [OnePole; 2],
}
impl Tone {
    pub(super) fn tune(&mut self, low_cut: f64, high_cut: f64) {
        self.high.iter_mut().for_each(|pole| pole.tune(low_cut));
        self.low.iter_mut().for_each(|pole| pole.tune(high_cut));
    }
    pub(super) fn clear(&mut self) {
        self.high
            .iter_mut()
            .chain(&mut self.low)
            .for_each(OnePole::clear);
    }
    #[inline]
    pub(super) fn process_band(&mut self, input: f64, use_high: bool, use_low: bool) -> f64 {
        let mut x = input;
        if use_high {
            x = self.high[0].high(x);
            x = self.high[1].high(x);
        }
        if use_low {
            x = self.low[0].low(x);
            x = self.low[1].low(x);
        }
        x
    }
    #[inline]
    pub(super) fn process(&mut self, input: f64) -> f64 {
        self.process_band(input, true, true)
    }
}

/// A sine oscillator with a phase from 0 to 1.
#[derive(Clone, Copy, Default)]
pub(super) struct Lfo {
    /// The phase in 2^-64 turns. Whole-number steps add without rounding,
    /// so a skip equals the same number of advances exactly.
    phase: u64,
}
const TWO_POW_64: f64 = (1_u128 << 64) as f64;
const INV_TWO_POW_62: f64 = 1.0 / ((1_u64 << 62) as f64);

/// One frame of `hz`, in 2^-64 turns.
pub(super) fn lfo_step(hz: f64) -> u64 {
    ((hz / RATE).rem_euclid(1.0) * TWO_POW_64).round() as u64
}
/// The sine and cosine of a phase in 2^-64 turns, from polynomials on one
/// eighth turn: within 1e-10.
#[inline]
fn sin_cos_u64(phase: u64) -> (f64, f64) {
    let (s0, c0) = quarter_sin_cos((phase & ((1u64 << 62) - 1)) as f64);
    match phase >> 62 {
        0 => (s0, c0),
        1 => (c0, -s0),
        2 => (-s0, -c0),
        _ => (-c0, s0),
    }
}

/// The sine and cosine of `rest` 2^-62 quarter turns, up to one quarter.
#[inline(always)]
fn quarter_sin_cos(rest: f64) -> (f64, f64) {
    let x = (rest * INV_TWO_POW_62 - 0.5) * std::f64::consts::FRAC_PI_2;
    let x2 = x * x;
    let s = x
        * (1.0
            + x2 * (-1.0 / 6.0
                + x2 * (1.0 / 120.0
                    + x2 * (-1.0 / 5040.0
                        + x2 * (1.0 / 362_880.0
                            + x2 * (-1.0 / 39_916_800.0 + x2 / 6_227_020_800.0))))));
    let c = 1.0
        + x2 * (-0.5
            + x2 * (1.0 / 24.0
                + x2 * (-1.0 / 720.0
                    + x2 * (1.0 / 40_320.0 + x2 * (-1.0 / 3_628_800.0 + x2 / 479_001_600.0)))));
    (
        (c + s) * std::f64::consts::FRAC_1_SQRT_2,
        (c - s) * std::f64::consts::FRAC_1_SQRT_2,
    )
}

/// The sine and cosine of an angle in radians: exactly those of its phase
/// in 2^-64 turns by `sin_cos_u64`, but without whole numbers or branches,
/// so that a loop over many angles can run in vectors.
#[inline(always)]
pub(super) fn sin_cos_rad(radians: f64) -> (f64, f64) {
    const TWO_POW_62: f64 = (1_u64 << 62) as f64;
    let turns = radians * (1.0 / TAU);
    let phase = ((turns - turns.floor()) * TWO_POW_64).floor();
    // A phase that rounds up to a whole turn ends the last quarter.
    let quarter = (phase * INV_TWO_POW_62).floor().min(3.0);
    let (s0, c0) = quarter_sin_cos(phase - quarter * TWO_POW_62);
    let odd = (quarter == 1.0) | (quarter == 3.0);
    let (sin, cos) = if odd { (c0, s0) } else { (s0, c0) };
    let sin = if quarter >= 2.0 { -sin } else { sin };
    let cos = if (quarter == 1.0) | (quarter == 2.0) {
        -cos
    } else {
        cos
    };
    if radians == 0.0 {
        (0.0, 1.0)
    } else {
        (sin, cos)
    }
}

impl Lfo {
    /// The sine of the current phase.
    #[inline]
    pub(super) fn sin(&self) -> f64 {
        sin_cos_u64(self.phase).0
    }
    /// The sine and cosine of the current phase.
    #[inline]
    pub(super) fn sin_cos(&self) -> (f64, f64) {
        sin_cos_u64(self.phase)
    }
    /// Advance by one frame of a step from `lfo_step`.
    #[inline]
    pub(super) fn advance_step(&mut self, step: u64) {
        self.phase = self.phase.wrapping_add(step);
    }
    /// Advance by `frames` frames at once.
    pub(super) fn skip(&mut self, hz: f64, frames: u64) {
        self.skip_step(lfo_step(hz), frames);
    }
    pub(super) fn skip_step(&mut self, step: u64, frames: u64) {
        self.phase = self.phase.wrapping_add(step.wrapping_mul(frames));
    }
}

/// Lowers the wet sound while the dry or key input is loud. A stereo-linked
/// peak follower with a 1 ms attack; the gain falls by up to 24 dB along a
/// 30 dB soft knee centered on `threshold_db`.
#[derive(Clone, Copy)]
pub(super) struct Ducker {
    envelope: f64,
    attack: f64,
    release: f64,
}
impl Ducker {
    pub(super) fn new() -> Self {
        Self {
            envelope: 0.0,
            attack: 1.0 - pole(0.001),
            release: 1.0 - pole(0.1),
        }
    }
    pub(super) fn clear(&mut self) {
        self.envelope = 0.0;
    }
    pub(super) fn set_release(&mut self, ms: f64) {
        self.release = 1.0 - pole(ms / 1000.0);
    }
    /// The wet gain and reduction in dB at `amount` (0..1) and `threshold_db` (-48..0).
    #[inline]
    pub(super) fn gain_at(
        &mut self,
        left: f64,
        right: f64,
        amount: f64,
        threshold_db: f64,
    ) -> (f64, f64) {
        let level = left.abs().max(right.abs());
        let rate = if level > self.envelope {
            self.attack
        } else {
            self.release
        };
        self.envelope = flush(self.envelope + (level - self.envelope) * rate);
        if amount <= 0.0 || self.envelope < 1e-5 {
            return (1.0, 0.0);
        }
        let db = self.envelope.ln() * (20.0 / std::f64::consts::LN_10);
        let x = ((db - (threshold_db - 15.0)) / 30.0).clamp(0.0, 1.0);
        let knee = x * x * (3.0 - 2.0 * x);
        let gr_db = 24.0 * amount * knee;
        if gr_db == 0.0 {
            return (1.0, 0.0);
        }
        ((-gr_db * (std::f64::consts::LN_10 / 20.0)).exp(), gr_db)
    }
    #[cfg(test)]
    #[inline]
    pub(super) fn gain(&mut self, left: f64, right: f64, amount: f64) -> f64 {
        self.gain_at(left, right, amount, -27.0).0
    }
}

/// Saturation before an effect: `tanh(x g) / g * (1 + 0.5 drive)` with
/// `g = 1 + 8 drive`, blended with the clean input by the drive,
/// so 0 is an exact bypass.
#[inline]
pub(super) fn drive(input: f64, amount: f64) -> f64 {
    if amount <= 0.0 {
        return input;
    }
    let g = 1.0 + 8.0 * amount;
    let shaped = (input * g).tanh() / g * (1.0 + 0.5 * amount);
    input + (shaped - input) * amount
}

/// Keeps a feedback loop finite: unchanged up to 0.9, then bending toward 1.5.
#[inline]
pub(crate) fn bound(sample: f64) -> f64 {
    let size = sample.abs();
    if size <= 0.9 {
        sample
    } else {
        sample.signum() * (0.9 + 0.6 * ((size - 0.9) / 0.6).tanh())
    }
}

/// Mid/side width: 0 is mono, 1 unchanged, 2 doubles the side.
#[inline]
pub(super) fn widen(left: f64, right: f64, width: f64) -> (f64, f64) {
    let mid = 0.5 * (left + right);
    let side = 0.5 * (left - right) * width;
    (mid + side, mid - side)
}

/// The frames whose gain needs the safety limiter compares: its lookahead
/// and the frame now arriving.
const NEEDS: usize = super::LOOKAHEAD + 1;
const TP_SPREAD: usize = TruePeak::DELAY;
const OFFLINE_NEEDS: usize = super::LOOKAHEAD + 1 + 2 * TP_SPREAD;

/// The safety limiter's ceiling, in dBFS.
pub fn return_limiter_ceiling_dbfs() -> f64 {
    gain_to_db(SafetyLimiter::CEILING)
}

/// A return's safety limiter: stereo-linked, -1 dBFS live / -1.0 dBTP offline
/// ceiling, lookahead detection, and a 100 ms release.
pub(super) struct SafetyLimiter {
    delays: [Line; 2],
    gain: LookaheadGain<f64, { super::LOOKAHEAD }, NEEDS>,
    offline_delays: [Line; 2],
    offline_gain: LookaheadGain<f64, { super::LOOKAHEAD }, OFFLINE_NEEDS>,
    detectors: [TruePeak; 2],
}
impl SafetyLimiter {
    const CEILING: f64 = 0.891_250_938_133_745_5; // -1 dBFS
    const TRUE_PEAK_CEILING: f64 = 0.889_201_055_065_978_5; // -1.02 dBFS margin for <= -1.0 dBTP
    pub(super) const OFFLINE_LATENCY: usize = super::LOOKAHEAD + 2 * TP_SPREAD;

    pub(super) fn new() -> Self {
        let lookahead = super::LOOKAHEAD;
        Self {
            delays: [Line::new(lookahead), Line::new(lookahead)],
            gain: LookaheadGain::new(NEEDS, pole(0.1)),
            offline_delays: [
                Line::new(Self::OFFLINE_LATENCY),
                Line::new(Self::OFFLINE_LATENCY),
            ],
            offline_gain: LookaheadGain::new(OFFLINE_NEEDS, pole(0.1)),
            detectors: [TruePeak::ZERO; 2],
        }
    }
    pub(super) fn clear(&mut self) {
        self.delays.iter_mut().for_each(Line::clear);
        self.gain.clear();
        self.offline_delays.iter_mut().for_each(Line::clear);
        self.offline_gain.clear();
        self.detectors = [TruePeak::ZERO; 2];
    }
    /// Run the lookahead limiter for `quality` and return `(left, right, linear_gain)`.
    #[inline]
    pub(super) fn process_quality(
        &mut self,
        left: f64,
        right: f64,
        on: bool,
        quality: RenderQuality,
    ) -> (f64, f64, f64) {
        match quality {
            RenderQuality::Live => {
                let lookahead = super::LOOKAHEAD;
                self.delays[0].push(left as f32);
                self.delays[1].push(right as f32);
                let delayed = (
                    f64::from(self.delays[0].at(lookahead + 1)),
                    f64::from(self.delays[1].at(lookahead + 1)),
                );
                let level = left.abs().max(right.abs());
                let need = if on && level > Self::CEILING {
                    Self::CEILING / level
                } else {
                    1.0
                };
                let gain = self.gain.push(need);
                (delayed.0 * gain, delayed.1 * gain, gain.min(1.0))
            }
            RenderQuality::Offline => {
                let latency = Self::OFFLINE_LATENCY;
                self.offline_delays[0].push(left as f32);
                self.offline_delays[1].push(right as f32);
                let delayed = (
                    f64::from(self.offline_delays[0].at(latency + 1)),
                    f64::from(self.offline_delays[1].at(latency + 1)),
                );
                let tp_l = f64::from(self.detectors[0].push(left as f32));
                let tp_r = f64::from(self.detectors[1].push(right as f32));
                let peak = tp_l.max(tp_r);
                let need = if on && peak > Self::TRUE_PEAK_CEILING {
                    Self::TRUE_PEAK_CEILING / peak
                } else {
                    1.0
                };
                let gain = self.offline_gain.push(need);
                let (out_l, out_r) = if on {
                    (
                        (delayed.0 * gain).clamp(-Self::CEILING, Self::CEILING),
                        (delayed.1 * gain).clamp(-Self::CEILING, Self::CEILING),
                    )
                } else {
                    delayed
                };
                (out_l, out_r, gain.min(1.0))
            }
        }
    }
    /// The frame `LOOKAHEAD` ago in live mode, limited when `on`.
    #[cfg(test)]
    #[inline]
    pub(super) fn process(&mut self, left: f64, right: f64, on: bool) -> (f64, f64) {
        let (l, r, _) = self.process_quality(left, right, on, RenderQuality::Live);
        (l, r)
    }
}

/// A drive return's safety ceiling, which adds no latency: stereo-linked,
/// unchanged up to -3.5 dBFS, then bending toward -1 dBFS and never past it.
/// Off, it passes the frame unchanged. Returns `(left, right, linear_gain)`.
#[inline]
pub(super) fn ceiling_with_gain(left: f64, right: f64, on: bool) -> (f64, f64, f64) {
    const KNEE: f64 = 0.668_343_917_568_740_6; // -3.5 dBFS
    let peak = left.abs().max(right.abs());
    if !on || peak <= KNEE {
        return (left, right, 1.0);
    }
    // A hair under the ceiling, so rounding cannot pass it.
    let room = SafetyLimiter::CEILING * (1.0 - 1e-9) - KNEE;
    let gain = ((KNEE + room * ((peak - KNEE) / room).tanh()) / peak).min(1.0);
    (left * gain, right * gain, gain)
}

#[cfg(test)]
#[inline]
pub(super) fn ceiling(left: f64, right: f64, on: bool) -> (f64, f64) {
    let (l, r, _) = ceiling_with_gain(left, right, on);
    (l, r)
}

/// `N` fixed all-passes that run together in one allocation.
pub(super) struct FixedAllPassBank<const N: usize> {
    buffer: Box<[f32]>,
    starts: [usize; N],
    ends: [usize; N],
    at: [usize; N],
}
impl<const N: usize> FixedAllPassBank<N> {
    /// All-passes of the given lengths in milliseconds.
    pub(super) fn new(times_ms: [f64; N]) -> Self {
        let lengths = times_ms.map(|ms| (ms / 1000.0 * RATE).round().max(1.0) as usize);
        let mut starts = [0; N];
        let mut ends = [0; N];
        let mut total = 0;
        for i in 0..N {
            starts[i] = total;
            total += lengths[i];
            ends[i] = total;
        }
        Self {
            buffer: vec![0.0; total].into_boxed_slice(),
            starts,
            ends,
            at: starts,
        }
    }
    pub(super) fn clear(&mut self) {
        self.buffer.fill(0.0);
        self.at = self.starts;
    }
    /// Pass each sample through its own all-pass.
    #[inline]
    pub(super) fn process_all(&mut self, samples: &mut [f64; N], gain: f64) {
        let mut delayed = [0.0_f64; N];
        for (d, &position) in delayed.iter_mut().zip(&self.at) {
            *d = f64::from(self.buffer[position]);
        }
        let mut write_vals = [0.0_f32; N];
        for ((sample, &d), dst) in samples.iter_mut().zip(&delayed).zip(&mut write_vals) {
            let v = *sample + gain * d;
            *dst = flush(v) as f32;
            *sample = d - gain * v;
        }
        for (&position, &val) in self.at.iter().zip(&write_vals) {
            self.buffer[position] = val;
        }
        for ((at, &start), &end) in self.at.iter_mut().zip(&self.starts).zip(&self.ends) {
            let next = *at + 1;
            *at = if next < end { next } else { start };
        }
    }
}

/// A Schroeder all-pass whose delay never moves, in a ring of its exact
/// length.
pub(super) struct FixedAllPass {
    buffer: Box<[f32]>,
    at: usize,
}
impl FixedAllPass {
    pub(super) fn new(seconds: f64) -> Self {
        let length = (seconds * RATE).round().max(1.0) as usize;
        Self {
            buffer: vec![0.0; length].into_boxed_slice(),
            at: 0,
        }
    }
    pub(super) fn clear(&mut self) {
        self.buffer.fill(0.0);
        self.at = 0;
    }
    #[inline]
    pub(super) fn process(&mut self, input: f64, gain: f64) -> f64 {
        let slot = &mut self.buffer[self.at];
        let delayed = f64::from(*slot);
        let v = input + gain * delayed;
        *slot = flush(v) as f32;
        self.at = if self.at + 1 < self.buffer.len() {
            self.at + 1
        } else {
            0
        };
        delayed - gain * v
    }
}

/// A modulated Schroeder all-pass: it smears a sound in time without
/// colouring its spectrum while allowing its read delay to move.
pub(super) struct AllPass {
    line: Line,
    length: usize,
}
impl AllPass {
    pub(super) fn with_modulation(seconds: f64, extra_frames: usize) -> Self {
        let length = (seconds * RATE).round().max(1.0) as usize;
        Self {
            line: Line::new(length + extra_frames),
            length,
        }
    }
    pub(super) fn clear(&mut self) {
        self.line.clear();
    }
    /// The delayed sound for the next frame, with the delay moved by `offset`.
    #[inline(always)]
    pub(super) fn read(&self, offset: f64) -> f64 {
        self.line.read(self.length as f64 + offset)
    }
    #[inline]
    pub(super) fn process_modulated(&mut self, input: f64, gain: f64, offset: f64) -> f64 {
        let delayed = self.read(offset);
        self.process_read(input, gain, delayed)
    }
    /// Pass a frame through, with its delayed sound from `read`.
    #[inline(always)]
    pub(super) fn process_read(&mut self, input: f64, gain: f64, delayed: f64) -> f64 {
        let v = input + gain * delayed;
        self.line.push(flush(v) as f32);
        delayed - gain * v
    }
}

#[cfg(test)]
mod tests;
