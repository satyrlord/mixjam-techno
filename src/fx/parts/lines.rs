use super::*;

/// The cubic Lagrange value between the second and third of four samples,
/// `f` of the way from the second.
#[inline]
pub(in crate::fx) fn cubic_lagrange([a, b, c, d]: [f64; 4], f: f64) -> f64 {
    let k3 = (d - a) * (1.0 / 6.0) + (b - c) * 0.5;
    let k2 = (a + c) * 0.5 - b;
    let k1 = c - b - k2 - k3;
    b + f * (k1 + f * (k2 + f * k3))
}

/// Pure-AVX2 (no FMA) 4-wide cubic Lagrange over 16 lanes, bit-identical to `cubic_lagrange`.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn cubic_lagrange_16_avx2(
    a_ptr: *const f64,
    b_ptr: *const f64,
    c_ptr: *const f64,
    d_ptr: *const f64,
    f_ptr: *const f64,
    out_ptr: *mut f64,
) {
    use std::arch::x86_64::*;
    let inv6 = _mm256_set1_pd(1.0 / 6.0);
    let half = _mm256_set1_pd(0.5);
    for chunk in (0..16).step_by(4) {
        // SAFETY: Caller guarantees each pointer addresses at least 16 `f64` elements,
        // `out_ptr` does not alias the inputs, and `chunk + 4 <= 16`.
        unsafe {
            let a = _mm256_loadu_pd(a_ptr.add(chunk));
            let b = _mm256_loadu_pd(b_ptr.add(chunk));
            let c = _mm256_loadu_pd(c_ptr.add(chunk));
            let d = _mm256_loadu_pd(d_ptr.add(chunk));
            let f = _mm256_loadu_pd(f_ptr.add(chunk));
            let k3 = _mm256_add_pd(
                _mm256_mul_pd(_mm256_sub_pd(d, a), inv6),
                _mm256_mul_pd(_mm256_sub_pd(b, c), half),
            );
            let k2 = _mm256_sub_pd(_mm256_mul_pd(_mm256_add_pd(a, c), half), b);
            let k1 = _mm256_sub_pd(_mm256_sub_pd(_mm256_sub_pd(c, b), k2), k3);
            let p1 = _mm256_add_pd(k2, _mm256_mul_pd(f, k3));
            let p2 = _mm256_add_pd(k1, _mm256_mul_pd(f, p1));
            let res = _mm256_add_pd(b, _mm256_mul_pd(f, p2));
            _mm256_storeu_pd(out_ptr.add(chunk), res);
        }
    }
}

/// `read_sinc_ring` for the rings whose bit in `outside` says that the sinc
/// does not reach their delay. The first four rings have the highest bits.
#[cfg(target_arch = "x86_64")]
#[cold]
fn read_outside<const CAP: usize>(
    lines: &[RingLine<CAP>; 16],
    write: usize,
    delays: &[f64; 16],
    outside: i32,
    out: &mut [f64; 16],
) {
    for (i, (out, &delay)) in out.iter_mut().zip(delays).enumerate() {
        if outside & (1 << (12 - (i & !3) + (i & 3))) != 0 {
            *out = read_sinc_ring(&lines[i].data, write, delay);
        }
    }
}

/// Pure-AVX2 (no FMA) `read_sinc_ring` over 16 rings of `CAP` frames that
/// share one write position, bit-identical to it. Each vector lane is one
/// ring, so every sum adds its taps in the scalar order.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
fn read_sinc_16_avx2<const CAP: usize>(
    lines: &[RingLine<CAP>; 16],
    write: usize,
    delays: &[f64; 16],
) -> [f64; 16] {
    use std::arch::x86_64::*;
    const { assert!(CAP.is_power_of_two() && CAP >= 32 && CAP <= 1 << 30) };
    let table = sinc_table();
    let mut out = [0.0_f64; 16];
    // The rings whose delay is out of the reach of the sinc.
    let mut outside = 0;
    for ((group, delays), out) in lines
        .as_chunks::<4>()
        .0
        .iter()
        .zip(delays.as_chunks::<4>().0)
        .zip(out.as_chunks_mut::<4>().0)
    {
        outside <<= 4;
        let (mut phases, mut wholes) = ([0_i32; 4], [0_i32; 4]);
        // SAFETY: each load and store covers one array of four items.
        let (alphas, on_frame) = unsafe {
            let delay = _mm256_loadu_pd(delays.as_ptr());
            let low = _mm256_set1_pd(8.0);
            let high = _mm256_set1_pd((CAP - 9) as f64);
            let held = _mm256_min_pd(_mm256_max_pd(delay, low), high);
            let whole = _mm256_floor_pd(held);
            let f = _mm256_sub_pd(held, whole);
            outside |= _mm256_movemask_pd(_mm256_cmp_pd(held, delay, _CMP_NEQ_UQ));
            let on_frame = _mm256_cmp_pd(f, _mm256_set1_pd(1e-9), _CMP_LT_OQ);
            let position = _mm256_mul_pd(f, _mm256_set1_pd(SINC_PHASES as f64));
            let phase = _mm_min_epi32(
                _mm256_cvttpd_epi32(position),
                _mm_set1_epi32(SINC_PHASES as i32 - 1),
            );
            _mm_storeu_si128(phases.as_mut_ptr().cast(), phase);
            _mm_storeu_si128(wholes.as_mut_ptr().cast(), _mm256_cvttpd_epi32(whole));
            let alphas = _mm256_sub_pd(position, _mm256_cvtepi32_pd(phase));
            (alphas, on_frame)
        };
        let alphas = [
            _mm256_permute4x64_pd(alphas, 0b00_00_00_00),
            _mm256_permute4x64_pd(alphas, 0b01_01_01_01),
            _mm256_permute4x64_pd(alphas, 0b10_10_10_10),
            _mm256_permute4x64_pd(alphas, 0b11_11_11_11),
        ];
        let rows: [&[SincRow; 2]; 4] =
            std::array::from_fn(|lane| row_pair(table, phases[lane] as usize));
        // The sixteen samples of each ring from the oldest.
        let samples: [[f32; 16]; 4] = std::array::from_fn(|lane| {
            sinc_window(&group[lane].data, write, wholes[lane] as usize)
        });
        // A delay of whole frames gives its sample, with no sum.
        let exact = _mm256_set_pd(
            f64::from(samples[3][8]),
            f64::from(samples[2][8]),
            f64::from(samples[1][8]),
            f64::from(samples[0][8]),
        );
        if _mm256_movemask_pd(on_frame) == 0b1111 {
            // SAFETY: `out` holds four items.
            unsafe { _mm256_storeu_pd(out.as_mut_ptr(), exact) };
            continue;
        }
        // The sums start at the newest sample, which the first tap takes.
        let mut sum = _mm256_setzero_pd();
        for at in [12, 8, 4, 0] {
            let taps = |lane: usize| {
                let [low, high] = rows[lane];
                // SAFETY: `at + 4 <= 16`, the length of the rows and of the
                // samples.
                unsafe {
                    let low = _mm256_loadu_pd(low.0.as_ptr().add(at));
                    let high = _mm256_loadu_pd(high.0.as_ptr().add(at));
                    let gap = _mm256_mul_pd(_mm256_sub_pd(high, low), alphas[lane]);
                    let sounds = _mm256_cvtps_pd(_mm_loadu_ps(samples[lane].as_ptr().add(at)));
                    _mm256_mul_pd(_mm256_add_pd(low, gap), sounds)
                }
            };
            let (a, b, c, d) = (taps(0), taps(1), taps(2), taps(3));
            let (ab_low, ab_high) = (_mm256_unpacklo_pd(a, b), _mm256_unpackhi_pd(a, b));
            let (cd_low, cd_high) = (_mm256_unpacklo_pd(c, d), _mm256_unpackhi_pd(c, d));
            sum = _mm256_add_pd(sum, _mm256_permute2f128_pd(ab_high, cd_high, 0x31));
            sum = _mm256_add_pd(sum, _mm256_permute2f128_pd(ab_low, cd_low, 0x31));
            sum = _mm256_add_pd(sum, _mm256_permute2f128_pd(ab_high, cd_high, 0x20));
            sum = _mm256_add_pd(sum, _mm256_permute2f128_pd(ab_low, cd_low, 0x20));
        }
        // SAFETY: `out` holds four items.
        unsafe { _mm256_storeu_pd(out.as_mut_ptr(), _mm256_blendv_pd(sum, exact, on_frame)) };
    }
    if outside != 0 {
        read_outside(lines, write, delays, outside, &mut out);
    }
    out
}

/// A delay line of one channel, read at fractional positions with cubic
/// Lagrange interpolation.
pub(crate) struct Line {
    pub(super) buffer: Box<[f32]>,
    /// Where the next sample goes.
    write: usize,
}
impl Line {
    /// A line that reaches at least `frames` back, with 16-tap sinc margin.
    pub(crate) fn new(frames: usize) -> Self {
        let size = (frames + 16).next_power_of_two();
        Self {
            buffer: vec![0.0; size].into_boxed_slice(),
            write: 0,
        }
    }
    pub(crate) fn clear(&mut self) {
        self.buffer.fill(0.0);
        self.write = 0;
    }
    /// The longest delay that `read` reaches.
    pub(in crate::fx) fn reach(&self) -> f64 {
        (self.buffer.len() - 3) as f64
    }
    #[inline]
    pub(crate) fn push(&mut self, sample: f32) {
        let mask = self.buffer.len().wrapping_sub(1);
        self.buffer[self.write & mask] = sample;
        self.write = self.write.wrapping_add(1) & mask;
    }
    /// The sample pushed `delay` pushes ago; 1 is the last one.
    #[inline]
    pub(crate) fn at(&self, delay: usize) -> f32 {
        let mask = self.buffer.len().wrapping_sub(1);
        self.buffer[self.write.wrapping_sub(delay) & mask]
    }
    /// The signal `delay` frames back, between pushed samples. The delay is
    /// held between 2 frames and the line's reach.
    #[inline]
    pub(crate) fn read(&self, delay: f64) -> f64 {
        read_cubic_ring(&self.buffer, self.write, delay)
    }
    /// The sum of the samples at `delays`, each times its gain.
    #[inline]
    pub(in crate::fx) fn read_taps(&self, delays: &[usize], gains: &[f64]) -> f64 {
        let (write, mask) = (self.write, self.buffer.len().wrapping_sub(1));
        delays
            .iter()
            .zip(gains)
            .map(|(&d, &g)| f64::from(self.buffer[write.wrapping_sub(d) & mask]) * g)
            .sum()
    }
    /// 16-tap Blackman-windowed sinc interpolation for transparent offline
    /// high-frequency reads, from a 128-phase table.
    #[inline]
    pub(crate) fn read_sinc(&self, delay: f64) -> f64 {
        read_sinc_ring(&self.buffer, self.write, delay)
    }
}

/// The cubic read of a power-of-two ring, held between 2 frames and its
/// reach.
#[inline]
fn read_cubic_ring(buffer: &[f32], write: usize, delay: f64) -> f64 {
    let delay = delay.clamp(2.0, (buffer.len() - 3) as f64);
    let whole = delay.floor();
    let f = delay - whole;
    let mask = buffer.len().wrapping_sub(1);
    let base = write.wrapping_sub(whole as usize);
    let y = |k: usize| f64::from(buffer[base.wrapping_add(k) & mask]);
    cubic_lagrange([y(1), y(0), y(usize::MAX), y(usize::MAX - 1)], f)
}

/// The sixteen samples around a delay of `whole` frames in a power-of-two
/// ring, from the oldest. The sample at that delay is number 8.
#[inline(always)]
fn sinc_window(ring: &[f32], write: usize, whole: usize) -> [f32; 16] {
    let mask = ring.len().wrapping_sub(1);
    let oldest = write.wrapping_sub(whole + 8) & mask;
    match ring[oldest..].first_chunk() {
        Some(samples) => *samples,
        None => std::array::from_fn(|k| ring[(oldest + k) & mask]),
    }
}

/// The windowed sinc read of a power-of-two ring.
#[inline]
fn read_sinc_ring(buffer: &[f32], write: usize, delay: f64) -> f64 {
    if delay < 8.0 || delay > (buffer.len() - 9) as f64 {
        return read_cubic_ring(buffer, write, delay);
    }
    let whole = delay.floor();
    let f = delay - whole;
    let n = whole as usize;
    let mask = buffer.len().wrapping_sub(1);
    let at = |d: usize| f64::from(buffer[write.wrapping_sub(d) & mask]);
    if f < 1e-9 {
        return at(n);
    }
    let table = sinc_table();
    let position = f * SINC_PHASES as f64;
    let phase = (position as usize).min(SINC_PHASES - 1);
    let alpha = position - phase as f64;
    let [SincRow(low), SincRow(high)] = row_pair(table, phase);
    // The products have no order, but the sum starts at the newest sample.
    let samples = sinc_window(buffer, write, n);
    let taps: [f64; 16] =
        std::array::from_fn(|k| (low[k] + (high[k] - low[k]) * alpha) * f64::from(samples[k]));
    taps.iter().rev().fold(0.0, |sum, tap| sum + tap)
}

#[derive(Clone, Copy)]
#[repr(C)]
struct RingLine<const CAP: usize> {
    data: [f32; CAP],
    // Offset adjacent lines away from 4 KB / 32 KB cache-set aliasing.
    _pad: [f32; 16],
}

/// `LINES` delay lines of `CAP` frames that push and read together, in one
/// allocation with one write position.
pub(in crate::fx) struct RingBank<const LINES: usize, const CAP: usize> {
    buffer: Box<[RingLine<CAP>; LINES]>,
    write: usize,
}
impl<const LINES: usize, const CAP: usize> RingBank<LINES, CAP> {
    pub(in crate::fx) fn new() -> Self {
        const { assert!(CAP.is_power_of_two() && CAP >= 16) };
        let line = RingLine {
            data: [0.0; CAP],
            _pad: [0.0; 16],
        };
        let buffer: Box<[RingLine<CAP>; LINES]> = vec![line; LINES]
            .into_boxed_slice()
            .try_into()
            .ok()
            .expect("one ring for each line");
        Self { buffer, write: 0 }
    }
    pub(in crate::fx) fn clear(&mut self) {
        for line in self.buffer.iter_mut() {
            line.data.fill(0.0);
        }
    }
    /// The longest delay that a read reaches.
    #[cfg(test)]
    pub(in crate::fx) const fn reach(&self) -> f64 {
        (CAP - 3) as f64
    }
    /// The signal `delay` frames back on line `i`, by cubic interpolation.
    #[inline]
    pub(in crate::fx) fn read_cubic(&self, i: usize, delay: f64) -> f64 {
        read_cubic_ring(&self.buffer[i].data, self.write, delay)
    }
    /// Read each line's 4 adjacent taps together in one pass over the bank.
    #[inline]
    pub(in crate::fx) fn read_cubic_all(&self, delays: [f64; LINES]) -> [f64; LINES] {
        const { assert!(CAP <= i32::MAX as usize) };
        let mask = CAP - 1;
        let max_delay = (CAP - 3) as f64;
        let mut frac = [0.0_f64; LINES];
        let mut p0 = [0.0_f64; LINES];
        let mut p1 = [0.0_f64; LINES];
        let mut p2 = [0.0_f64; LINES];
        let mut p3 = [0.0_f64; LINES];
        for i in 0..LINES {
            let delay = delays[i].clamp(2.0, max_delay);
            let whole = delay as i32;
            frac[i] = delay - f64::from(whole);
            let base = self.write.wrapping_sub(whole as usize);
            let data = &self.buffer[i].data;
            p0[i] = f64::from(data[base.wrapping_add(1) & mask]);
            p1[i] = f64::from(data[base & mask]);
            p2[i] = f64::from(data[base.wrapping_sub(1) & mask]);
            p3[i] = f64::from(data[base.wrapping_sub(2) & mask]);
        }
        #[cfg(target_arch = "x86_64")]
        if LINES == 16 && crate::master::dsp::has_avx2_fma() {
            let mut out = [0.0_f64; LINES];
            // SAFETY: `LINES == 16`, lengths match, and AVX2 support was verified.
            unsafe {
                cubic_lagrange_16_avx2(
                    p0.as_ptr(),
                    p1.as_ptr(),
                    p2.as_ptr(),
                    p3.as_ptr(),
                    frac.as_ptr(),
                    out.as_mut_ptr(),
                );
            }
            return out;
        }
        std::array::from_fn(|i| cubic_lagrange([p0[i], p1[i], p2[i], p3[i]], frac[i]))
    }
    /// The windowed sinc read of line `i`, the reference for all of them.
    #[cfg(test)]
    pub(in crate::fx) fn read_sinc(&self, i: usize, delay: f64) -> f64 {
        read_sinc_ring(&self.buffer[i].data, self.write, delay)
    }

    /// The windowed sinc read of each line at its delay.
    #[inline]
    pub(in crate::fx) fn read_sinc_all(&self, delays: &[f64; LINES]) -> [f64; LINES] {
        #[cfg(target_arch = "x86_64")]
        if crate::master::dsp::has_avx2_fma()
            && let (Some(lines), Some(delays)) =
                (self.buffer.first_chunk::<16>(), delays.first_chunk::<16>())
            && LINES == 16
        {
            // SAFETY: AVX2 support was verified.
            let read = unsafe { read_sinc_16_avx2(lines, self.write, delays) };
            return std::array::from_fn(|i| read[i]);
        }
        std::array::from_fn(|i| read_sinc_ring(&self.buffer[i].data, self.write, delays[i]))
    }
    #[inline]
    pub(in crate::fx) fn push(&mut self, samples: [f32; LINES]) {
        let at = self.write & (CAP - 1);
        for (line, sample) in self.buffer.iter_mut().zip(samples) {
            line.data[at] = sample;
        }
        self.write = self.write.wrapping_add(1) & (CAP - 1);
    }
}

const SINC_PHASES: usize = 128;

/// The sixteen taps of one phase, on a cache line boundary.
#[derive(Clone, Copy)]
#[repr(align(64))]
struct SincRow([f64; 16]);

/// The rows on both sides of a position after `phase`.
#[inline(always)]
fn row_pair(table: &[SincRow; SINC_PHASES + 1], phase: usize) -> &[SincRow; 2] {
    let pair = table[phase..].first_chunk();
    pair.expect("a phase below the last row")
}

/// The taps of each phase, in the order of a ring's samples: the last tap of
/// a row takes the newest sample.
fn sinc_table() -> &'static [SincRow; SINC_PHASES + 1] {
    static TABLE: std::sync::OnceLock<Box<[SincRow; SINC_PHASES + 1]>> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| {
        let rows = vec![SincRow([0.0; 16]); SINC_PHASES + 1].into_boxed_slice();
        let mut table: Box<[SincRow; SINC_PHASES + 1]> =
            rows.try_into().ok().expect("the rows of every phase");
        for (phase, SincRow(row)) in table.iter_mut().enumerate() {
            let f = phase as f64 / SINC_PHASES as f64;
            for (i, tap) in row.iter_mut().enumerate() {
                let x = f - (i as f64 - 7.0);
                let sinc = if x.abs() < 1e-12 {
                    1.0
                } else {
                    (PI * x).sin() / (PI * x)
                };
                let u = x / 8.0;
                *tap = sinc * (0.42 + 0.5 * (PI * u).cos() + 0.08 * (2.0 * PI * u).cos());
            }
            let norm: f64 = row.iter().sum();
            row.iter_mut().for_each(|tap| *tap /= norm);
            row.reverse();
        }
        table
    })
}

/// Build the sinc table before a processor reaches the audio thread.
pub(crate) fn warm_sinc_table() {
    sinc_table();
}
