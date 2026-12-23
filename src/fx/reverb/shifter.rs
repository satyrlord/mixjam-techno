//! The shimmer's pitch shifter: a stereo phase vocoder.
//!
//! One complex transform carries both channels. Each analysis hop finds the
//! spectral peaks and measures their true frequency from their phase advance.
//! The bins around a peak turn together with that peak, so a partial keeps its
//! shape. The overlap-added result is a time-stretched copy of the sound, read
//! back at the pitch ratio. The hop grid depends only on the number of frames
//! that passed, so the block size never changes the sound.
use super::super::RenderQuality;
use crate::fx::parts::{OnePole, cubic_lagrange, sin_cos_rad};
use crate::master::dsp::RATE;
use std::f64::consts::TAU;
use std::sync::OnceLock;

const SIZE: usize = 2048;
const BINS: usize = SIZE / 2 + 1;
const CAP: usize = SIZE * 4;
const MASK: usize = CAP - 1;

/// A vector as a boxed array of exactly `N` items.
fn boxed<T, const N: usize>(items: Vec<T>) -> Box<[T; N]> {
    items
        .into_boxed_slice()
        .try_into()
        .ok()
        .expect("the length of the array")
}

struct Tables {
    window: Box<[f64; SIZE]>,
    reverse: Box<[u16; SIZE]>,
    /// The twiddles of the stage with half-length `h` are at `h..2 * h`.
    cos: Box<[f64; SIZE]>,
    sin_forward: Box<[f64; SIZE]>,
    sin_inverse: Box<[f64; SIZE]>,
}

fn tables() -> &'static Tables {
    static TABLES: OnceLock<Tables> = OnceLock::new();
    TABLES.get_or_init(|| {
        let bits = SIZE.trailing_zeros();
        let mut cos = vec![0.0; SIZE];
        let mut sin_forward = vec![0.0; SIZE];
        let mut sin_inverse = vec![0.0; SIZE];
        let mut half = 1;
        while half < SIZE {
            for k in 0..half {
                let angle = TAU * k as f64 / (2 * half) as f64;
                cos[half + k] = angle.cos();
                sin_inverse[half + k] = angle.sin();
                sin_forward[half + k] = -angle.sin();
            }
            half *= 2;
        }
        Tables {
            window: boxed(
                (0..SIZE)
                    .map(|n| 0.5 - 0.5 * (TAU * n as f64 / SIZE as f64).cos())
                    .collect(),
            ),
            reverse: boxed(
                (0..SIZE)
                    .map(|n| (n.reverse_bits() >> (usize::BITS - bits)) as u16)
                    .collect(),
            ),
            cos: boxed(cos),
            sin_forward: boxed(sin_forward),
            sin_inverse: boxed(sin_inverse),
        }
    })
}

/// Build the transform tables before a processor reaches the audio thread.
pub(super) fn warm() {
    tables();
    crate::master::dsp::has_avx2_fma();
}

/// The synthesis hop and the sum of the squared windows at that hop.
fn hop(quality: RenderQuality) -> (usize, f64) {
    match quality {
        RenderQuality::Live => (SIZE / 4, 1.5),
        RenderQuality::Offline => (SIZE / 8, 3.0),
    }
}

/// The bins below the Nyquist frequency after the shift. The band limit
/// keeps the sound out of the others.
fn active_bins(ratio: f64) -> usize {
    (((SIZE / 2) as f64 / ratio).floor() as usize).clamp(2, BINS)
}

#[inline(always)]
fn wrap(x: f64) -> f64 {
    x - TAU * (x / TAU).round()
}

#[inline(always)]
fn bit_reverse(re: &mut [f64; SIZE], im: &mut [f64; SIZE], reverse: &[u16; SIZE]) {
    for (i, &j) in reverse.iter().enumerate() {
        let j = usize::from(j);
        if j > i {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
}

#[inline]
fn c_mul_add(a_re: f64, a_im: f64, b_re: f64, b_im: f64, c: f64, s: f64) -> (f64, f64, f64, f64) {
    let tr = b_re * c - b_im * s;
    let ti = b_re * s + b_im * c;
    (a_re + tr, a_im + ti, a_re - tr, a_im - ti)
}

/// Fused stages `half = 1` and `half = 2` (4-point DFT with trivial `±1, ±i` twiddles).
#[inline(always)]
fn fft_stage4_first(re: &mut [f64; SIZE], im: &mut [f64; SIZE], inverse: bool) {
    for (r, i) in re
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(im.as_chunks_mut::<4>().0)
    {
        let (ar0, ar1, ai0, ai1) = (r[0] + r[1], r[0] - r[1], i[0] + i[1], i[0] - i[1]);
        let (ar2, ar3, ai2, ai3) = (r[2] + r[3], r[2] - r[3], i[2] + i[3], i[2] - i[3]);
        let (tr, ti) = if inverse { (-ai3, ar3) } else { (ai3, -ar3) };
        (r[0], r[2], i[0], i[2]) = (ar0 + ar2, ar0 - ar2, ai0 + ai2, ai0 - ai2);
        (r[1], r[3], i[1], i[3]) = (ar1 + tr, ar1 - tr, ai1 + ti, ai1 - ti);
    }
}

/// The butterflies of one stage on four points at a time: `a` and `b` turned
/// by the twiddle, as real and imaginary parts.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
#[inline]
fn butterfly_avx2(
    [ar, ai]: [std::arch::x86_64::__m256d; 2],
    [br, bi]: [std::arch::x86_64::__m256d; 2],
    [c, s]: [std::arch::x86_64::__m256d; 2],
) -> [[std::arch::x86_64::__m256d; 2]; 2] {
    use std::arch::x86_64::*;
    let tr = _mm256_fmsub_pd(br, c, _mm256_mul_pd(bi, s));
    let ti = _mm256_fmadd_pd(br, s, _mm256_mul_pd(bi, c));
    [
        [_mm256_add_pd(ar, tr), _mm256_add_pd(ai, ti)],
        [_mm256_sub_pd(ar, tr), _mm256_sub_pd(ai, ti)],
    ]
}

/// The stages from `half = 4` to the last in pairs. A pair keeps its points
/// in registers between its two stages, and gives the bits of two passes.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
fn fft_stages_avx2(
    re: &mut [f64; SIZE],
    im: &mut [f64; SIZE],
    cos: &[f64; SIZE],
    sin: &[f64; SIZE],
) {
    use std::arch::x86_64::*;
    // An odd number of stages is left, so the pairs start after `half = 4`.
    const { assert!(SIZE.trailing_zeros() % 2 == 1 && SIZE >= 32) };
    let (re, im) = (re.as_mut_ptr(), im.as_mut_ptr());
    let load = |at: usize| {
        debug_assert!(at + 4 <= SIZE);
        // SAFETY: `at + 4 <= SIZE`, the length of `re` and `im`.
        unsafe { [_mm256_loadu_pd(re.add(at)), _mm256_loadu_pd(im.add(at))] }
    };
    let store = |at: usize, value: [__m256d; 2]| {
        debug_assert!(at + 4 <= SIZE);
        // SAFETY: `at + 4 <= SIZE`, the length of `re` and `im`.
        unsafe {
            _mm256_storeu_pd(re.add(at), value[0]);
            _mm256_storeu_pd(im.add(at), value[1]);
        }
    };
    let twiddle = |at: usize| {
        let (cos, sin) = (&cos[at..at + 4], &sin[at..at + 4]);
        // SAFETY: both slices hold four items.
        unsafe { [_mm256_loadu_pd(cos.as_ptr()), _mm256_loadu_pd(sin.as_ptr())] }
    };
    let first = twiddle(4);
    for block in (0..SIZE).step_by(8) {
        let [low, high] = butterfly_avx2(load(block), load(block + 4), first);
        store(block, low);
        store(block + 4, high);
    }
    let mut half = 8;
    while half < SIZE {
        for k in (0..half).step_by(4) {
            let inner = twiddle(half + k);
            let (even, odd) = (twiddle(2 * half + k), twiddle(3 * half + k));
            for block in (k..SIZE).step_by(4 * half) {
                let at = [block, block + half, block + 2 * half, block + 3 * half];
                let [a, b] = butterfly_avx2(load(at[0]), load(at[1]), inner);
                let [c, d] = butterfly_avx2(load(at[2]), load(at[3]), inner);
                let [a, c] = butterfly_avx2(a, c, even);
                let [b, d] = butterfly_avx2(b, d, odd);
                store(at[0], a);
                store(at[1], b);
                store(at[2], c);
                store(at[3], d);
            }
        }
        half *= 4;
    }
}

fn fft_radix2_stage(
    re: &mut [f64; SIZE],
    im: &mut [f64; SIZE],
    half: usize,
    cos: &[f64; SIZE],
    sin: &[f64; SIZE],
) {
    let (cos, sin) = (&cos[half..2 * half], &sin[half..2 * half]);
    for (r, i) in re
        .chunks_exact_mut(2 * half)
        .zip(im.chunks_exact_mut(2 * half))
    {
        let ((r_low, r_high), (i_low, i_high)) = (r.split_at_mut(half), i.split_at_mut(half));
        for k in 0..half {
            (r_low[k], i_low[k], r_high[k], i_high[k]) =
                c_mul_add(r_low[k], i_low[k], r_high[k], i_high[k], cos[k], sin[k]);
        }
    }
}

/// The stages from `half = 4` to the last.
fn fft_stages(re: &mut [f64; SIZE], im: &mut [f64; SIZE], cos: &[f64; SIZE], sin: &[f64; SIZE]) {
    #[cfg(target_arch = "x86_64")]
    if crate::master::dsp::has_avx2_fma() {
        // SAFETY: AVX2 and FMA support was verified.
        unsafe { fft_stages_avx2(re, im, cos, sin) };
        return;
    }
    let mut half = 4;
    while half < SIZE {
        fft_radix2_stage(re, im, half, cos, sin);
        half *= 2;
    }
}

/// An in-place radix-4/2 transform of `SIZE` points. When `scale_inverse` is
/// set, the inverse transform scales by `1 / SIZE`.
#[inline(always)]
fn fft_core(
    re: &mut [f64; SIZE],
    im: &mut [f64; SIZE],
    inverse: bool,
    t: &Tables,
    bit_rev_already_done: bool,
    scale_inverse: bool,
) {
    if !bit_rev_already_done {
        bit_reverse(re, im, &t.reverse);
    }
    let sin = if inverse {
        &t.sin_inverse
    } else {
        &t.sin_forward
    };
    fft_stage4_first(re, im, inverse);
    fft_stages(re, im, &t.cos, sin);
    if inverse && scale_inverse {
        let scale = 1.0 / SIZE as f64;
        re.iter_mut().chain(im.iter_mut()).for_each(|v| *v *= scale);
    }
}

/// Fast `atan2` approximation accurate to `< 1e-6` rad across all octants.
#[inline(always)]
fn fast_atan2(y: f64, x: f64) -> f64 {
    let (ax, ay) = (x.abs(), y.abs());
    let max = ax.max(ay);
    let z = ax.min(ay) / max;
    let z2 = z * z;
    let poly = z
        * (0.999_999_332_9
            + z2 * (-0.333_298_560_5
                + z2 * (0.199_465_359_9
                    + z2 * (-0.139_085_335_1
                        + z2 * (0.096_420_044_1
                            + z2 * (-0.055_909_886_1
                                + z2 * (0.021_861_228_8 - z2 * 0.004_054_058_0)))))));
    let angle = if ax < ay {
        std::f64::consts::FRAC_PI_2 - poly
    } else {
        poly
    };
    let angle = if x < 0.0 {
        std::f64::consts::PI - angle
    } else {
        angle
    };
    // The origin has no angle: its division above gives no number.
    if max == 0.0 { 0.0 } else { angle.copysign(y) }
}

/// Four-point cubic Lagrange read of a ring at a fractional position.
#[inline(always)]
fn read_cubic(ring: &[f64; CAP], position: f64) -> f64 {
    let whole = position.floor();
    let f = position - whole;
    let n = whole as usize;
    let y = |k: usize| ring[(n + k + MASK) & MASK];
    cubic_lagrange([y(0), y(1), y(2), y(3)], f)
}

/// The peaks of one channel: their bins, the same bins of the last hop, and
/// their turns, which the hop moves on. One array for each value lets the
/// compiler turn several peaks at a time.
struct Peaks {
    centre: [f64; BINS],
    re: [f64; BINS],
    im: [f64; BINS],
    previous_re: [f64; BINS],
    previous_im: [f64; BINS],
    turn: [f64; BINS],
    sin: [f64; BINS],
    cos: [f64; BINS],
}
impl Peaks {
    const ZERO: Self = Self {
        centre: [0.0; BINS],
        re: [0.0; BINS],
        im: [0.0; BINS],
        previous_re: [0.0; BINS],
        previous_im: [0.0; BINS],
        turn: [0.0; BINS],
        sin: [0.0; BINS],
        cos: [0.0; BINS],
    };

    /// How far the phase of each of the first `count` peaks moved in one
    /// hop, and the turn that its bins take so that they keep their place
    /// against the peak.
    #[inline(always)]
    fn turn(&mut self, count: usize, (ha, hs): (f64, f64)) {
        let (centre, turn) = (&self.centre[..count], &mut self.turn[..count]);
        let (re, im) = (&self.re[..count], &self.im[..count]);
        let (pr, pi) = (&self.previous_re[..count], &self.previous_im[..count]);
        let (sin, cos) = (&mut self.sin[..count], &mut self.cos[..count]);
        for j in 0..count {
            let (re, im, pr, pi) = (re[j], im[j], pr[j], pi[j]);
            let fresh = (pr == 0.0) & (pi == 0.0);
            let y = if fresh { im } else { im * pr - re * pi };
            let x = if fresh { re } else { re * pr + im * pi };
            let advance = fast_atan2(y, x);
            let omega = centre[j] + wrap(advance - centre[j] * ha) / ha;
            turn[j] = wrap(turn[j] + omega * hs - advance);
        }
        for j in 0..count {
            (sin[j], cos[j]) = sin_cos_rad(turn[j]);
        }
    }
}

/// The bins that peak `j` of `count` leads: those nearer to it than to
/// another peak.
#[inline(always)]
fn region(peaks: &[usize], j: usize, count: usize, active: usize) -> (usize, usize) {
    let low = if j == 0 {
        0
    } else {
        (peaks[j - 1] + peaks[j]) / 2 + 1
    };
    let high = if j + 1 == count {
        active
    } else {
        (peaks[j] + peaks[j + 1]) / 2 + 1
    };
    (low, high)
}

/// The state of one channel.
struct Channel {
    band: [OnePole; 2],
    input: Box<[f64; CAP]>,
    overlap: Box<[f64; CAP]>,
    previous_re: Box<[f64; BINS]>,
    previous_im: Box<[f64; BINS]>,
    turns: Box<[f64; BINS]>,
}
impl Channel {
    fn new() -> Self {
        let bins = || -> Box<[f64; BINS]> { boxed(vec![0.0; BINS]) };
        Self {
            band: [OnePole::default(); 2],
            input: boxed(vec![0.0; CAP]),
            overlap: boxed(vec![0.0; CAP]),
            previous_re: bins(),
            previous_im: bins(),
            turns: bins(),
        }
    }
    fn clear(&mut self) {
        self.band.iter_mut().for_each(OnePole::clear);
        self.input.fill(0.0);
        self.overlap.fill(0.0);
        self.forget(BINS);
    }
    fn forget(&mut self, active: usize) {
        for buffer in [
            &mut self.previous_re,
            &mut self.previous_im,
            &mut self.turns,
        ] {
            buffer[..active].fill(0.0);
        }
    }
}

/// Work space that the hops reuse, so processing never allocates.
struct Scratch {
    re: Box<[f64; SIZE]>,
    im: Box<[f64; SIZE]>,
    bins_re: [Box<[f64; BINS]>; 2],
    bins_im: [Box<[f64; BINS]>; 2],
    power: Box<[f64; BINS]>,
    peaks: Box<[usize; BINS]>,
    turned: Box<Peaks>,
    /// The turn of each bin with its sine and cosine, and room for the whole
    /// fours that `turn_channel` writes.
    turn: Box<[f64; BINS + 3]>,
    sin: Box<[f64; BINS + 3]>,
    cos: Box<[f64; BINS + 3]>,
}
impl Scratch {
    fn new() -> Self {
        let bins = || -> Box<[f64; BINS]> { boxed(vec![0.0; BINS]) };
        let fours = || -> Box<[f64; BINS + 3]> { boxed(vec![0.0; BINS + 3]) };
        Self {
            re: boxed(vec![0.0; SIZE]),
            im: boxed(vec![0.0; SIZE]),
            bins_re: [bins(), bins()],
            bins_im: [bins(), bins()],
            power: bins(),
            peaks: boxed(vec![0; BINS]),
            turned: Box::new(Peaks::ZERO),
            turn: fours(),
            sin: fours(),
            cos: fours(),
        }
    }

    /// Split the transform of the two channels into one spectrum for each.
    #[inline(always)]
    fn unpack(&mut self, active: usize) {
        for k in 0..active {
            let c = (SIZE - k) & (SIZE - 1);
            let (zr, zi, cr, ci) = (self.re[k], self.im[k], self.re[c], self.im[c]);
            self.bins_re[0][k] = 0.5 * (zr + cr);
            self.bins_im[0][k] = 0.5 * (zi - ci);
            self.bins_re[1][k] = 0.5 * (zi + ci);
            self.bins_im[1][k] = -0.5 * (zr - cr);
        }
    }

    /// Join the two spectra into the transform of one complex signal.
    #[inline(always)]
    fn pack(&mut self, active: usize) {
        if active <= SIZE / 2 {
            self.re[active..=SIZE - active].fill(0.0);
            self.im[active..=SIZE - active].fill(0.0);
        }
        for k in 1..active.min(SIZE / 2) {
            let (lr, li) = (self.bins_re[0][k], self.bins_im[0][k]);
            let (rr, ri) = (self.bins_re[1][k], self.bins_im[1][k]);
            self.re[k] = lr - ri;
            self.im[k] = li + rr;
            self.re[SIZE - k] = lr + ri;
            self.im[SIZE - k] = rr - li;
        }
        for k in [0, SIZE / 2].into_iter().filter(|k| *k < active) {
            self.re[k] = self.bins_re[0][k];
            self.im[k] = self.bins_re[1][k];
        }
    }

    /// The peaks of channel `ch` that rise above 1e-6 of the strongest power,
    /// and that power.
    #[inline(always)]
    fn find_peaks(&mut self, ch: usize, active: usize) -> (usize, f64) {
        let mut strongest = 0.0_f64;
        for k in 0..active {
            let (re, im) = (self.bins_re[ch][k], self.bins_im[ch][k]);
            self.power[k] = re * re + im * im;
            strongest = strongest.max(self.power[k]);
        }
        if strongest == 0.0 {
            return (0, 0.0);
        }
        let floor = strongest * 1e-6;
        let mut count = 0;
        // Which bins are peaks is close to random, so each bin writes its
        // number without a branch, and only a peak keeps the place.
        for (k, near) in self.power[..active].windows(3).enumerate() {
            self.peaks[count] = k + 1;
            let peak = (near[1] > floor) & (near[1] >= near[0]) & (near[1] >= near[2]);
            count += usize::from(peak);
        }
        (count, strongest)
    }

    /// Turn the bins of channel `ch` to their new phases. Each peak moves by
    /// its own frequency and its bins follow it. A silent channel gives
    /// `false`.
    #[inline(always)]
    fn turn_channel(
        &mut self,
        ch: usize,
        chan: &mut Channel,
        active: usize,
        hops: (f64, f64),
    ) -> bool {
        let (mut count, strongest) = self.find_peaks(ch, active);
        if strongest == 0.0 {
            chan.forget(active);
            self.bins_re[ch][..active].fill(0.0);
            self.bins_im[ch][..active].fill(0.0);
            return false;
        }
        if count == 0 {
            let edge = if self.power[0] >= self.power[active - 1] {
                0
            } else {
                active - 1
            };
            self.peaks[0] = edge;
            count = 1;
        }
        let (bins_re, bins_im) = (&mut self.bins_re[ch], &mut self.bins_im[ch]);
        let turned = &mut *self.turned;
        for (j, &p) in self.peaks[..count].iter().enumerate() {
            turned.centre[j] = TAU * p as f64 / SIZE as f64;
            (turned.re[j], turned.im[j]) = (bins_re[p], bins_im[p]);
            turned.previous_re[j] = chan.previous_re[p];
            turned.previous_im[j] = chan.previous_im[p];
            turned.turn[j] = chan.turns[p];
        }
        turned.turn(count, hops);
        // The regions of the peaks cover every active bin, in order. Most are
        // shorter than four bins, so each writes whole fours, and the next
        // region writes over what is too much.
        for j in 0..count {
            let (low, high) = region(&self.peaks[..], j, count, active);
            for k in (low..high).step_by(4) {
                self.turn[k..k + 4].copy_from_slice(&[turned.turn[j]; 4]);
                self.sin[k..k + 4].copy_from_slice(&[turned.sin[j]; 4]);
                self.cos[k..k + 4].copy_from_slice(&[turned.cos[j]; 4]);
            }
        }
        chan.turns[..active].copy_from_slice(&self.turn[..active]);
        chan.previous_re[..active].copy_from_slice(&bins_re[..active]);
        chan.previous_im[..active].copy_from_slice(&bins_im[..active]);
        let (sin, cos) = (&self.sin[..active], &self.cos[..active]);
        for (((re, im), sin), cos) in bins_re[..active]
            .iter_mut()
            .zip(&mut bins_im[..active])
            .zip(sin)
            .zip(cos)
        {
            (*re, *im) = (*re * cos - *im * sin, *re * sin + *im * cos);
        }
        true
    }
}

/// A stereo shifter that moves the sound up by a ratio.
pub(super) struct Shifter {
    chans: [Channel; 2],
    scratch: Scratch,
    write: usize,
    out: usize,
    /// Frames since the last analysis hop.
    acc: f64,
}
impl Shifter {
    pub(super) fn new() -> Self {
        Self {
            chans: [Channel::new(), Channel::new()],
            scratch: Scratch::new(),
            write: 0,
            out: 0,
            acc: 0.0,
        }
    }

    /// Silence the sound. The hop grid keeps its phase, as the reverb's
    /// modulation does, so a bus that slept sounds as one that did not.
    pub(super) fn clear(&mut self) {
        self.chans.iter_mut().for_each(Channel::clear);
    }

    /// Move the hop grid on by `frames` frames that the bus slept through.
    pub(super) fn skip(&mut self, ratio: f64, frames: u64, quality: RenderQuality) {
        let ha = hop(quality).0 as f64 / ratio;
        self.acc = (self.acc + frames as f64).rem_euclid(ha);
    }

    /// Band-limit the input so the shifted copy stays under the Nyquist
    /// frequency and the tone's high cut.
    pub(super) fn tune(&mut self, ratio: f64, high_cut: f64) {
        let corner = (0.45 * RATE / ratio).min(high_cut);
        for chan in &mut self.chans {
            chan.band.iter_mut().for_each(|pole| pole.tune(corner));
        }
    }

    /// The analysis frame that ends `acc` frames before the newest sample,
    /// windowed and bit-reversed, with the left channel real and the right one imaginary.
    #[inline(always)]
    fn load(&mut self, t: &Tables) {
        let whole = self.acc.floor();
        let raw_frac = self.acc - whole;
        let first = self.write + CAP - SIZE - whole as usize - 1;
        let [left, right] = &self.chans;
        if raw_frac == 0.0 {
            let start = first + 1;
            for (i, &rev) in t.reverse.iter().enumerate() {
                let n = usize::from(rev);
                let idx = (start + n) & MASK;
                let w = t.window[n];
                self.scratch.re[i] = left.input[idx] * w;
                self.scratch.im[i] = right.input[idx] * w;
            }
            return;
        }
        let frac = 1.0 - raw_frac;
        let one_minus_frac = 1.0 - frac;
        for (i, &rev) in t.reverse.iter().enumerate() {
            let n = usize::from(rev);
            let (idx0, idx1) = ((first + n) & MASK, (first + n + 1) & MASK);
            let w = t.window[n];
            self.scratch.re[i] = (left.input[idx0] * one_minus_frac + left.input[idx1] * frac) * w;
            self.scratch.im[i] =
                (right.input[idx0] * one_minus_frac + right.input[idx1] * frac) * w;
        }
    }

    /// Clear the room for the next hop and move the output on.
    #[inline(always)]
    fn advance_overlap(&mut self, hs: usize) {
        for n in 0..hs {
            let at = (self.out + SIZE + n) & MASK;
            self.chans
                .iter_mut()
                .for_each(|chan| chan.overlap[at] = 0.0);
        }
        self.out = (self.out + hs) & MASK;
    }

    #[inline(always)]
    fn overlap_add(&mut self, hs: usize, scale: f64, window: &[f64; SIZE]) {
        for (n, &win) in window.iter().enumerate() {
            let at = (self.out + n) & MASK;
            let w = win * scale;
            self.chans[0].overlap[at] += self.scratch.re[n] * w;
            self.chans[1].overlap[at] += self.scratch.im[n] * w;
        }
        self.advance_overlap(hs);
    }

    /// One analysis and synthesis hop.
    fn hop(&mut self, ratio: f64, ha: f64, hs: usize, norm: f64) {
        #[cfg(target_arch = "x86_64")]
        if crate::master::dsp::has_avx2_fma() {
            // SAFETY: AVX2 support was verified.
            unsafe { self.hop_avx2(ratio, ha, hs, norm) };
            return;
        }
        self.hop_steps(ratio, ha, hs, norm);
    }

    /// `hop_steps`, compiled for AVX2 without FMA, which keeps every bit.
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2")]
    unsafe fn hop_avx2(&mut self, ratio: f64, ha: f64, hs: usize, norm: f64) {
        self.hop_steps(ratio, ha, hs, norm);
    }

    #[inline(always)]
    fn hop_steps(&mut self, ratio: f64, ha: f64, hs: usize, norm: f64) {
        let t = tables();
        let active = active_bins(ratio);
        self.load(t);
        fft_core(
            &mut self.scratch.re,
            &mut self.scratch.im,
            false,
            t,
            true,
            false,
        );
        self.scratch.unpack(active);
        let mut sounding = false;
        for (ch, chan) in self.chans.iter_mut().enumerate() {
            sounding |= self.scratch.turn_channel(ch, chan, active, (ha, hs as f64));
        }
        if !sounding {
            self.advance_overlap(hs);
            return;
        }
        self.scratch.pack(active);
        fft_core(
            &mut self.scratch.re,
            &mut self.scratch.im,
            true,
            t,
            false,
            false,
        );
        self.overlap_add(hs, 1.0 / (SIZE as f64 * norm), &t.window);
    }

    /// Take one stereo frame and give the shifted one, which comes about
    /// two synthesis hops later.
    #[inline]
    pub(super) fn process_pair(
        &mut self,
        input: [f64; 2],
        ratio: f64,
        quality: RenderQuality,
    ) -> [f64; 2] {
        for (chan, x) in self.chans.iter_mut().zip(input) {
            let first = chan.band[0].low(x);
            let limited = chan.band[1].low(first);
            chan.input[self.write] = limited;
        }
        self.write = (self.write + 1) & MASK;
        let (hs, norm) = hop(quality);
        let ha = hs as f64 / ratio;
        self.acc += 1.0;
        while self.acc >= ha {
            self.acc -= ha;
            self.hop(ratio, ha, hs, norm);
        }
        let position = ((self.out + CAP - 2 * hs) & MASK) as f64 + self.acc * ratio;
        [
            read_cubic(&self.chans[0].overlap, position),
            read_cubic(&self.chans[1].overlap, position),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fft_matches_reference_dft_and_round_trips() {
        let t = tables();
        let orig_re: [f64; SIZE] = std::array::from_fn(|n| ((n as f64) * 0.13).sin());
        let orig_im: [f64; SIZE] = std::array::from_fn(|n| ((n as f64) * 0.07).cos());
        let mut re = orig_re;
        let mut im = orig_im;
        fft_core(&mut re, &mut im, false, t, false, false);
        for k in [0, 1, 17, 255, 1024, 1500, 2047] {
            let (mut ref_re, mut ref_im) = (0.0, 0.0);
            for n in 0..SIZE {
                let angle = -TAU * (k * n) as f64 / SIZE as f64;
                let (s, c) = angle.sin_cos();
                ref_re += orig_re[n] * c - orig_im[n] * s;
                ref_im += orig_re[n] * s + orig_im[n] * c;
            }
            assert!((re[k] - ref_re).abs() < 1e-10, "bin {k} re");
            assert!((im[k] - ref_im).abs() < 1e-10, "bin {k} im");
        }
        fft_core(&mut re, &mut im, true, t, false, true);
        for n in 0..SIZE {
            assert!((re[n] - orig_re[n]).abs() < 1e-12, "roundtrip {n} re");
            assert!((im[n] - orig_im[n]).abs() < 1e-12, "roundtrip {n} im");
        }
    }

    #[test]
    fn fast_atan2_matches_std_across_all_octants() {
        assert_eq!(fast_atan2(0.0, 0.0), 0.0);
        for step in 0..1024 {
            let angle = -std::f64::consts::PI + TAU * f64::from(step) / 1024.0;
            let (y, x) = angle.sin_cos();
            let diff = wrap(fast_atan2(y, x) - y.atan2(x)).abs();
            assert!(diff < 1e-6, "angle {angle}: diff {diff}");
        }
    }

    /// Two stages at a time give the bits of one after the other, with the
    /// same fused products.
    #[cfg(target_arch = "x86_64")]
    #[test]
    fn paired_fft_stages_match_single_ones_bit_for_bit() {
        if !crate::master::dsp::has_avx2_fma() {
            return;
        }
        let t = tables();
        let (mut re, mut im) = ([0.0; SIZE], [0.0; SIZE]);
        for at in 0..SIZE {
            re[at] = (at as f64 * 0.71).sin();
            im[at] = (at as f64 * 1.37).cos() * 0.3;
        }
        let (mut single_re, mut single_im) = (re, im);
        fft_stages(&mut re, &mut im, &t.cos, &t.sin_forward);
        let mut half = 4;
        while half < SIZE {
            for block in (0..SIZE).step_by(2 * half) {
                for k in 0..half {
                    let (low, high) = (block + k, block + k + half);
                    let (c, s) = (t.cos[half + k], t.sin_forward[half + k]);
                    let (br, bi) = (single_re[high], single_im[high]);
                    let tr = br.mul_add(c, -(bi * s));
                    let ti = br.mul_add(s, bi * c);
                    let (ar, ai) = (single_re[low], single_im[low]);
                    (single_re[low], single_im[low]) = (ar + tr, ai + ti);
                    (single_re[high], single_im[high]) = (ar - tr, ai - ti);
                }
            }
            half *= 2;
        }
        assert_eq!(re.map(f64::to_bits), single_re.map(f64::to_bits));
        assert_eq!(im.map(f64::to_bits), single_im.map(f64::to_bits));
    }
}
