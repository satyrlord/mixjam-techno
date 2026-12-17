//! Parts that the mastering pedals and meters share: smoothing, biquad
//! filters, four-times oversampling, short delays, true-peak
//! interpolation, and the compressor curve that the lane compressor uses
//! too. They work at the mix rate on fixed-size state, so
//! processing never allocates.
use std::{f64::consts::PI, sync::LazyLock};

#[cfg(test)]
static TABLE_INITIALIZATIONS: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(0);

/// Prepare every shared table before a processor reaches the audio thread.
/// Even a bypassed board can later enable a pedal or start its meters.
pub(crate) fn prepare_tables() {
    TruePeak::prepare();
    crate::fx::oversample::prepare_tables();
    crate::drive::prepare_tables();
    has_avx2_fma();
    super::pedals::prepare_live_tables();
}

/// The mix rate, in frames per second.
pub(crate) const RATE: f64 = crate::audio::Mix::SAMPLE_RATE as f64;

pub(crate) fn db_to_gain(db: f64) -> f64 {
    10f64.powf(db / 20.0)
}

pub(crate) fn gain_to_db(gain: f64) -> f64 {
    20.0 * gain.log10()
}

/// Fast audio-rate base-2 logarithm (`x > 0`, normal), `< 2e-6` error (worst
/// near a mantissa of 2).
#[inline]
pub(crate) fn fast_log2(x: f64) -> f64 {
    let bits = x.to_bits();
    let exp = ((bits >> 52) as i64 - 1023) as f64;
    let m = f64::from_bits((bits & 0x000F_FFFF_FFFF_FFFF) | 0x3FF0_0000_0000_0000);
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let ln_m =
        2.0 * t * (1.0 + t2 * (1.0 / 3.0 + t2 * (1.0 / 5.0 + t2 * (1.0 / 7.0 + t2 * (1.0 / 9.0)))));
    exp + ln_m * std::f64::consts::LOG2_E
}

/// Fast audio-rate base-10 logarithm (`x > 0`), `< 5e-7` error.
#[inline]
pub(crate) fn fast_log10(x: f64) -> f64 {
    fast_log2(x) * (1.0 / std::f64::consts::LOG2_10)
}

/// Fast audio-rate base-2 exponential, `< 2e-7` relative error.
#[inline]
pub(crate) fn fast_exp2(x: f64) -> f64 {
    let k = x.round();
    let y = (x - k) * std::f64::consts::LN_2;
    let pow2_f = 1.0
        + y * (1.0
            + y * (0.5
                + y * (1.0 / 6.0 + y * (1.0 / 24.0 + y * (1.0 / 120.0 + y * (1.0 / 720.0))))));
    let pow2_k = f64::from_bits((((k as i64) + 1023).clamp(1, 2046) as u64) << 52);
    pow2_k * pow2_f
}

/// Fast audio-rate dB-to-amplitude conversion (`< 0.00001 dB` error).
#[inline]
pub(crate) fn fast_db_to_gain(db: f64) -> f64 {
    fast_exp2(db * (std::f64::consts::LOG2_10 / 20.0))
}

#[inline]
fn tan_small(u: f64) -> f64 {
    let u2 = u * u;
    u * (945.0 - u2 * (105.0 - u2)) / (945.0 - u2 * (420.0 - 15.0 * u2))
}

/// Fast audio-rate `tan(x)` for `x in (0, 0.48 * PI]`, `< 1e-7` error.
#[inline]
pub(crate) fn fast_tan(x: f64) -> f64 {
    if x <= std::f64::consts::FRAC_PI_4 {
        tan_small(x)
    } else {
        1.0 / tan_small(std::f64::consts::FRAC_PI_2 - x)
    }
}

/// Zero for a value far below hearing, so that recursive states never turn
/// denormal and slow the audio thread down.
#[inline]
pub(crate) fn flush(value: f64) -> f64 {
    if value.abs() < 1e-30 { 0.0 } else { value }
}

/// `flush` for single-precision states.
#[inline]
pub(crate) fn flush32(value: f32) -> f32 {
    if value.abs() < 1e-30 { 0.0 } else { value }
}

#[inline(always)]
fn wrap_inc(index: usize, cap: usize) -> usize {
    let next = index + 1;
    if next == cap { 0 } else { next }
}

#[inline(always)]
fn wrap_add(index: usize, offset: usize, cap: usize) -> usize {
    let sum = index + offset;
    if sum >= cap { sum - cap } else { sum }
}

/// The smallest of the last `span` values pushed, `span` at most `N`: a
/// queue of the values that can still become the smallest. The limiters
/// keep the lowest gain need of their hold with it.
#[derive(Clone, Copy)]
pub(crate) struct MovingMin<const N: usize> {
    values: [f64; N],
    times: [u32; N],
    len: usize,
    head: usize,
    now: u32,
}
impl<const N: usize> MovingMin<N> {
    pub(crate) const EMPTY: Self = Self {
        values: [0.0; N],
        times: [0; N],
        head: 0,
        len: 0,
        now: 0,
    };

    #[inline]
    pub(crate) fn push(&mut self, value: f64, span: usize) -> f64 {
        // Expire before insertion: a full rising queue otherwise overwrites
        // its oldest value before its timestamp can be checked.
        while self.len > 0 && self.now.wrapping_sub(self.times[self.head]) as usize >= span {
            self.head = wrap_inc(self.head, N);
            self.len -= 1;
        }
        while self.len > 0 {
            let back = wrap_add(self.head, self.len - 1, N);
            if self.values[back] < value {
                break;
            }
            self.len -= 1;
        }
        let at = wrap_add(self.head, self.len, N);
        (self.values[at], self.times[at]) = (value, self.now);
        self.len += 1;
        self.now = self.now.wrapping_add(1);
        self.values[self.head]
    }
}

/// The type a lookahead gain keeps its held gain in.
pub(crate) trait Held: Copy + PartialOrd + Into<f64> {
    const ONE: Self;
    /// A need that the moving minimum gives back. It holds the needs as
    /// pushed, so the conversion is exact.
    fn from_need(need: f64) -> Self;
    /// The held gain one frame of release closer to `lowest`.
    fn release(lowest: Self, held: Self, pole: Self) -> Self;
}
impl Held for f64 {
    const ONE: Self = 1.0;
    fn from_need(need: f64) -> Self {
        need
    }
    #[inline]
    fn release(lowest: Self, held: Self, pole: Self) -> Self {
        flush(lowest + (held - lowest) * pole)
    }
}
/// The maximizer's `PeakGuard` gain, which releases without a flush.
impl Held for f32 {
    const ONE: Self = 1.0;
    fn from_need(need: f64) -> Self {
        need as f32
    }
    #[inline]
    fn release(lowest: Self, held: Self, pole: Self) -> Self {
        lowest + (held - lowest) * pole
    }
}

/// The gain of a stereo-linked lookahead limiter. Each frame brings the
/// gain it needs; the gain takes the lowest need of the last `span` frames,
/// recovers after it with a one-pole release, and ramps over the last
/// `LOOKAHEAD` frames, so it is already down when a peak arrives. The
/// limiter delays its sound by `LOOKAHEAD` frames itself.
#[derive(Clone, Copy)]
pub(crate) struct LookaheadGain<T, const LOOKAHEAD: usize, const SPAN: usize> {
    needs: MovingMin<SPAN>,
    span: usize,
    held: T,
    release: T,
    ramp: Ramp<LOOKAHEAD>,
}

/// The mean of the last `N` held gains, at most 1. A lookahead limiter
/// ramps its gain with it, so the gain is already down when a peak arrives.
#[derive(Clone, Copy)]
pub(crate) struct Ramp<const N: usize> {
    held: [f64; N],
    at: usize,
    sum: f64,
}
impl<const N: usize> Ramp<N> {
    pub(crate) const UNITY: Self = Self {
        held: [1.0; N],
        at: 0,
        sum: N as f64,
    };

    #[inline]
    pub(crate) fn push(&mut self, held: f64) -> f64 {
        self.sum += held - self.held[self.at];
        self.held[self.at] = held;
        self.at += 1;
        if self.at == N {
            // Recount now and then, so rounding cannot build up.
            self.at = 0;
            self.sum = self.held.iter().sum();
        }
        (self.sum / N as f64).min(1.0)
    }
}
impl<T: Held, const LOOKAHEAD: usize, const SPAN: usize> LookaheadGain<T, LOOKAHEAD, SPAN> {
    /// `span` is at most `SPAN`, and `release` is the release's pole.
    pub(crate) fn new(span: usize, release: T) -> Self {
        Self {
            needs: MovingMin::EMPTY,
            span,
            held: T::ONE,
            release,
            ramp: Ramp::UNITY,
        }
    }
    /// Forget every need, and keep the span and the release.
    pub(crate) fn clear(&mut self) {
        *self = Self::new(self.span, self.release);
    }
    /// Take a frame's need and return the gain, at most 1, for the frame
    /// `LOOKAHEAD` frames ago.
    #[inline]
    pub(crate) fn push(&mut self, need: T) -> f64 {
        let lowest = T::from_need(self.needs.push(need.into(), self.span));
        self.held = if lowest < self.held {
            lowest
        } else {
            T::release(lowest, self.held, self.release)
        };
        self.ramp.push(self.held.into())
    }
}

/// The feedback coefficient of a one-pole filter with this time constant at `rate`.
pub(crate) fn pole_at(seconds: f64, rate: f64) -> f64 {
    (-1.0 / (seconds * rate).max(1e-6)).exp()
}

/// The feedback coefficient of a one-pole filter with this time constant at [`RATE`].
pub(crate) fn pole(seconds: f64) -> f64 {
    pole_at(seconds, RATE)
}

/// The time constant of the compressors' power detectors.
pub(crate) const DETECTOR: f64 = 0.003;
/// The width of the compressors' soft knee, in dB.
pub(crate) const KNEE_DB: f64 = 6.0;

/// Gain reduction in dB of a soft-knee compressor for a level in dB.
pub(crate) fn reduction(level: f64, threshold: f64, ratio: f64, knee: f64) -> f64 {
    let over = level - threshold;
    let slope = 1.0 - 1.0 / ratio;
    if 2.0 * over <= -knee {
        0.0
    } else if 2.0 * over < knee {
        slope * (over + knee / 2.0).powi(2) / (2.0 * knee)
    } else {
        slope * over
    }
}

pub(crate) fn sinc(x: f64) -> f64 {
    if x == 0.0 {
        1.0
    } else {
        (PI * x).sin() / (PI * x)
    }
}

fn bessel_i0(x: f64) -> f64 {
    let (mut sum, mut term, mut k) = (1.0, 1.0, 1.0);
    loop {
        term *= (x / (2.0 * k)).powi(2);
        sum += term;
        if term < sum * 1e-17 {
            return sum;
        }
        k += 1.0;
    }
}

/// The Kaiser window at `position`, which runs from `-half` to `half`.
pub(crate) fn kaiser(position: f64, half: f64, beta: f64) -> f64 {
    let ratio = position / half;
    bessel_i0(beta * (1.0 - ratio * ratio).max(0.0).sqrt()) / bessel_i0(beta)
}

#[inline]
fn dot<const N: usize>(a: &[f32; N], b: &[f32; N]) -> f32 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}

#[inline]
pub(crate) fn has_avx2_fma() -> bool {
    #[cfg(target_arch = "x86_64")]
    {
        static DETECTED: LazyLock<bool> = LazyLock::new(|| {
            std::is_x86_feature_detected!("avx2") && std::is_x86_feature_detected!("fma")
        });
        *DETECTED
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        false
    }
}

#[inline]
fn dot_symmetric_scalar<const N: usize>(taps: &[f32; N], hist: &[f32; N]) -> f32 {
    let half = N / 2;
    let mut sums = [0.0_f32; 4];
    let (t_chunks, t_tail) = taps[..half].as_chunks::<4>();
    let mut i = 0;
    for t in t_chunks {
        let f = &hist[i..i + 4];
        let r = &hist[N - 4 - i..N - i];
        sums[0] += t[0] * (f[0] + r[3]);
        sums[1] += t[1] * (f[1] + r[2]);
        sums[2] += t[2] * (f[2] + r[1]);
        sums[3] += t[3] * (f[3] + r[0]);
        i += 4;
    }
    let mut tail = 0.0_f32;
    for (k, &t) in t_tail.iter().enumerate() {
        let j = i + k;
        tail += t * (hist[j] + hist[N - 1 - j]);
    }
    (sums[0] + sums[1]) + (sums[2] + sums[3]) + tail
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn dot_symmetric_avx2<const N: usize>(taps: &[f32; N], hist: &[f32; N]) -> f32 {
    use std::arch::x86_64::*;
    let half = N / 2;
    let mut acc = _mm256_setzero_ps();
    let mut i = 0;
    while i + 8 <= half {
        // SAFETY: `i + 8 <= half <= N` guarantees `taps[i..i + 8]`, `hist[i..i + 8]`,
        // and `hist[N - 8 - i..N - i]` are all in bounds under AVX2+FMA.
        unsafe {
            let t = _mm256_loadu_ps(taps.as_ptr().add(i));
            let f = _mm256_loadu_ps(hist.as_ptr().add(i));
            let r_raw = _mm256_loadu_ps(hist.as_ptr().add(N - 8 - i));
            let r_swapped = _mm256_permute2f128_ps(r_raw, r_raw, 0x01);
            let r = _mm256_permute_ps(r_swapped, 0x1B);
            acc = _mm256_fmadd_ps(t, _mm256_add_ps(f, r), acc);
        }
        i += 8;
    }
    let hi = _mm256_extractf128_ps(acc, 1);
    let lo = _mm256_castps256_ps128(acc);
    let sum4 = _mm_add_ps(lo, hi);
    let sum2 = _mm_add_ps(sum4, _mm_movehl_ps(sum4, sum4));
    let sum1 = _mm_add_ss(sum2, _mm_shuffle_ps(sum2, sum2, 1));
    let mut total = _mm_cvtss_f32(sum1);
    while i < half {
        total += taps[i] * (hist[i] + hist[N - 1 - i]);
        i += 1;
    }
    total
}

/// Exploits even symmetry of halfband FIR taps (`taps[j] == taps[N - 1 - j]`)
/// and dispatches to AVX2+FMA when available.
#[inline]
fn dot_lanes<const N: usize>(a: &[f32; N], b: &[f32; N], avx2_fma: bool) -> f32 {
    const { assert!(N.is_multiple_of(2)) };
    #[cfg(target_arch = "x86_64")]
    if avx2_fma {
        // SAFETY: `avx2_fma` was verified by `has_avx2_fma()`.
        return unsafe { dot_symmetric_avx2(a, b) };
    }
    let _ = avx2_fma;
    dot_symmetric_scalar(a, b)
}

/// The last `N` samples of a filter's input, newest first. Each sample is
/// written twice, `N` apart, so the last `N` are always one slice and no
/// sample moves.
#[derive(Clone, Copy)]
struct History<const N: usize> {
    samples: [[f32; N]; 2],
    /// Where the newest sample is.
    at: usize,
}
impl<const N: usize> History<N> {
    const ZERO: Self = Self {
        samples: [[0.0; N]; 2],
        at: 0,
    };

    /// Take a sample and return the last `N`: entry `i` is the sample `i`
    /// pushes ago.
    #[inline]
    fn push(&mut self, sample: f32) -> &[f32; N] {
        self.at = if self.at == 0 { N - 1 } else { self.at - 1 };
        let at = self.at;
        let samples = self.samples.as_flattened_mut();
        samples[at] = sample;
        samples[at + N] = sample;
        samples[at..at + N]
            .first_chunk()
            .expect("the history holds two copies")
    }
}

// Smoothing -------------------------------------------------------------------

/// A setting that glides to its target along a one-pole curve, so a knob
/// turn reaches the sound without zipper noise. The master pedals' settings
/// glide with a 5 ms time constant, so a turn arrives within about 20 ms;
/// the FX settings each have their own.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Smoothed {
    value: f64,
    target: f64,
    /// The share of the gap that each sample closes.
    step: f64,
    /// The value snaps to the target when the gap is this small, relative
    /// to the target.
    snap: f64,
}
impl Smoothed {
    /// `1 - e^(-1 / (5 ms × 44.1 kHz))`.
    const STEP: f64 = 0.004_524_879;

    /// A setting with a 5 ms glide.
    pub(crate) fn new(value: f64) -> Self {
        Self {
            value,
            target: value,
            step: Self::STEP,
            snap: 1e-6,
        }
    }
    /// A setting with its own time constant, which glides closer to the
    /// target before it snaps.
    pub(crate) fn with_time(value: f64, seconds: f64) -> Self {
        Self {
            value,
            target: value,
            step: 1.0 - pole(seconds),
            snap: 1e-9,
        }
    }
    pub(crate) fn set(&mut self, target: f64) {
        self.target = target;
    }
    pub(crate) fn set_time(&mut self, seconds: f64) {
        self.step = 1.0 - pole(seconds);
    }
    /// Move straight to the target.
    pub(crate) fn settle(&mut self) {
        self.value = self.target;
    }
    /// Set the value, keeping the target: the glide goes on from there.
    pub(crate) fn hold(&mut self, value: f64) {
        self.value = value;
    }
    pub(crate) fn settled(&self) -> bool {
        self.value == self.target
    }
    pub(crate) fn value(&self) -> f64 {
        self.value
    }
    pub(crate) fn target(&self) -> f64 {
        self.target
    }
    #[inline]
    pub(crate) fn next(&mut self) -> f64 {
        if self.value != self.target {
            let gap = self.target - self.value;
            self.value = if gap.abs() <= self.snap * (1.0 + self.target.abs()) {
                self.target
            } else {
                self.value + gap * self.step
            };
        }
        self.value
    }
}

// Biquad filters ----------------------------------------------------------------

/// Normalized biquad coefficients, designed with the formulas of Robert
/// Bristow-Johnson's audio EQ cookbook.
mod biquad;
mod oversample;

pub(crate) use biquad::*;
pub(crate) use oversample::*;

#[cfg(test)]
use oversample::PHASES;
#[cfg(test)]
mod tests;
