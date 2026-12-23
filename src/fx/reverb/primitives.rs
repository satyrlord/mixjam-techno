use super::*;

pub(crate) const LINES: usize = 16;
/// The frames of each delay line: the hall's longest line, its deepest
/// modulation, and room to spare.
pub(super) const FDN_CAP: usize = 8192;
/// The number of early reflection taps of each side.
pub(super) const ER_TAPS: usize = 16;
pub(super) const RIGHT_ER_SIGNS: [f64; ER_TAPS] = [
    1.0, 1.0, -1.0, 1.0, -1.0, -1.0, -1.0, 1.0, 1.0, -1.0, 1.0, 1.0, -1.0, 1.0, -1.0, -1.0,
];
/// A retime crossfades over 50 ms.
pub(super) const FADE: usize = 2205;
/// The vintage character's slow drift of every line's read position, in hertz.
pub(super) const WANDER_HZ: f64 = 0.07;
/// The lengths of the first all-passes inside the loop, one per line.
pub(super) const INNER1_MS: [f64; LINES] = [
    7.11, 8.87, 10.69, 12.71, 7.93, 9.71, 11.33, 13.67, 7.51, 9.31, 11.09, 13.11, 8.33, 10.13,
    12.13, 14.29,
];
/// The lengths of the second all-passes inside the loop, one per line.
pub(super) const INNER2_MS: [f64; LINES] = [
    15.71, 18.11, 20.89, 23.93, 16.69, 19.31, 22.31, 25.13, 16.31, 18.71, 21.53, 24.41, 17.33,
    20.11, 23.11, 26.33,
];
/// The share of the decay in which the tail falls by 60 dB at the high cut.
pub(super) const HIGH_CUT_DECAY: f64 = 0.6;
/// The vintage character's darker share.
pub(super) const VINTAGE_HIGH_CUT_DECAY: f64 = 0.4;
pub(super) const BASS_DECAY_CORNER: f64 = 280.0;
pub(super) const TREBLE_DECAY_CORNER: f64 = 4500.0;
/// The mix of the lines: a signed permutation of the Hadamard transform.
pub(crate) const PERM: [usize; LINES] = [3, 10, 5, 14, 1, 12, 7, 0, 11, 2, 15, 6, 9, 4, 13, 8];
pub(crate) const PSIGN: [f64; LINES] = [
    1.0, -1.0, 1.0, 1.0, -1.0, 1.0, -1.0, -1.0, 1.0, 1.0, -1.0, 1.0, -1.0, -1.0, 1.0, -1.0,
];
/// The signs with which each side's input and output reach its lines.
pub(crate) const SIGN_IN: [f64; LINES / 2] = [1.0, -1.0, 1.0, -1.0, 1.0, -1.0, 1.0, -1.0];
pub(crate) const SIGN_OUT: [[f64; LINES / 2]; 2] = [
    [1.0, -1.0, 1.0, 1.0, -1.0, 1.0, -1.0, -1.0],
    [1.0, -1.0, -1.0, 1.0, 1.0, -1.0, 1.0, -1.0],
];
/// The energy-keeping share of the input and output of each line.
pub(crate) const LINE_SHARE: f64 = 0.353_553_390_593_273_8;
pub(super) const RING_C1: f64 = 0.923_879_532_511_286_7;
pub(super) const RING_S1: f64 = 0.382_683_432_365_089_8;
pub(super) const RING_D1: f64 = std::f64::consts::FRAC_1_SQRT_2;
/// The cosines and sines of the sixteen equal steps of a turn.
pub(super) const RING_COS: [f64; LINES] = [
    1.0, RING_C1, RING_D1, RING_S1, 0.0, -RING_S1, -RING_D1, -RING_C1, -1.0, -RING_C1, -RING_D1,
    -RING_S1, 0.0, RING_S1, RING_D1, RING_C1,
];
pub(super) const RING_SIN: [f64; LINES] = [
    0.0, RING_S1, RING_D1, RING_C1, 1.0, RING_C1, RING_D1, RING_S1, 0.0, -RING_S1, -RING_D1,
    -RING_C1, -1.0, -RING_C1, -RING_D1, -RING_S1,
];

/// The sine of a phase, moved on by `slot` sixteenths of a turn.
#[inline]
pub(super) fn shifted_sin((sin_a, cos_a): (f64, f64), slot: usize) -> f64 {
    let i = slot & (LINES - 1);
    sin_a * RING_COS[i] + cos_a * RING_SIN[i]
}

/// How many sixteenths of a turn each modulation oscillator moves on from
/// one line to the next.
pub(super) const PHASE_STEPS: [usize; 3] = [1, 5, 11];

/// `RING_COS` or `RING_SIN` in steps of `step` slots.
const fn ring_steps(ring: &[f64; LINES], step: usize) -> [f64; LINES] {
    let mut steps = [0.0; LINES];
    let mut i = 0;
    while i < LINES {
        steps[i] = ring[(i * step) & (LINES - 1)];
        i += 1;
    }
    steps
}

/// `Core::line_phase` of every line, from tables in line order that the
/// compiler can read in vectors.
#[inline(always)]
pub(super) fn line_phases(waves: &[(f64, f64); 3]) -> [f64; LINES] {
    static COS: [[f64; LINES]; 3] = [
        ring_steps(&RING_COS, PHASE_STEPS[0]),
        ring_steps(&RING_COS, PHASE_STEPS[1]),
        ring_steps(&RING_COS, PHASE_STEPS[2]),
    ];
    static SIN: [[f64; LINES]; 3] = [
        ring_steps(&RING_SIN, PHASE_STEPS[0]),
        ring_steps(&RING_SIN, PHASE_STEPS[1]),
        ring_steps(&RING_SIN, PHASE_STEPS[2]),
    ];
    let [(s0, c0), (s1, c1), (s2, c2)] = *waves;
    std::array::from_fn(|i| {
        0.5 * (s0 * COS[0][i] + c0 * SIN[0][i])
            + 0.3 * (s1 * COS[1][i] + c1 * SIN[1][i])
            + 0.2 * (s2 * COS[2][i] + c2 * SIN[2][i])
    })
}

/// A rational `tanh`, within 3e-5 up to 2.1 and held at 1 beyond 3.5.
#[inline]
pub(super) fn fast_tanh(u: f64) -> f64 {
    if u.abs() >= 3.5 {
        return u.signum();
    }
    let u2 = u * u;
    u * (945.0 + u2 * (105.0 + u2)) / (945.0 + u2 * (420.0 + 15.0 * u2))
}

/// The pole `b` of a line's damping, `y = (1 - b) x + b y'`, unity at 0 Hz.
/// Its gain at the high cut, whose cosine of the angular frequency is
/// `cosine`, adds the loss that makes the line fall 60 dB there in `share`
/// of the decay instead of the whole decay.
pub(super) fn damping(circulation: f64, decay: f64, share: f64, cosine: f64) -> f64 {
    let squared = 10f64.powf(-6.0 * circulation / decay * (1.0 / share - 1.0));
    if squared >= 1.0 - 1e-12 {
        return 0.0;
    }
    let a = (1.0 - squared * cosine) / (1.0 - squared);
    a - (a * a - 1.0).sqrt()
}

pub(super) fn is_prime(n: usize) -> bool {
    n >= 2 && (2..=n.isqrt()).all(|d| !n.is_multiple_of(d))
}

/// The prime number of frames nearest above a length in seconds.
pub(super) fn prime_frames(seconds: f64) -> usize {
    let mut n = (seconds * RATE).round() as usize;
    while !is_prime(n) {
        n += 1;
    }
    n
}

#[inline]
pub(super) fn hadamard_pair(x: &mut [f64; LINES], a: usize, b: usize) {
    let (u, v) = (x[a], x[b]);
    x[a] = u + v;
    x[b] = u - v;
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn hadamard_avx2(x: &mut [f64; LINES]) {
    use std::arch::x86_64::*;
    #[inline]
    #[target_feature(enable = "avx2")]
    unsafe fn stage12(v: __m256d) -> __m256d {
        let even = _mm256_permute_pd(v, 0b0000);
        let odd = _mm256_permute_pd(v, 0b1111);
        let s1 = _mm256_blend_pd(_mm256_add_pd(even, odd), _mm256_sub_pd(even, odd), 0b1010);
        let lo = _mm256_permute2f128_pd(s1, s1, 0x00);
        let hi = _mm256_permute2f128_pd(s1, s1, 0x11);
        _mm256_permute2f128_pd(_mm256_add_pd(lo, hi), _mm256_sub_pd(lo, hi), 0x20)
    }
    let ptr = x.as_mut_ptr();
    // SAFETY: `x` has `LINES == 16` contiguous `f64` elements, so offsets 0, 4, 8, and 12
    // each access 4 in-bounds elements, and AVX2 is enabled on this function.
    unsafe {
        let u0 = stage12(_mm256_loadu_pd(ptr));
        let u1 = stage12(_mm256_loadu_pd(ptr.add(4)));
        let u2 = stage12(_mm256_loadu_pd(ptr.add(8)));
        let u3 = stage12(_mm256_loadu_pd(ptr.add(12)));
        let (w0, w1) = (_mm256_add_pd(u0, u1), _mm256_sub_pd(u0, u1));
        let (w2, w3) = (_mm256_add_pd(u2, u3), _mm256_sub_pd(u2, u3));
        let q = _mm256_set1_pd(0.25);
        _mm256_storeu_pd(ptr, _mm256_mul_pd(_mm256_add_pd(w0, w2), q));
        _mm256_storeu_pd(ptr.add(4), _mm256_mul_pd(_mm256_add_pd(w1, w3), q));
        _mm256_storeu_pd(ptr.add(8), _mm256_mul_pd(_mm256_sub_pd(w0, w2), q));
        _mm256_storeu_pd(ptr.add(12), _mm256_mul_pd(_mm256_sub_pd(w1, w3), q));
    }
}

#[inline]
pub(super) fn hadamard_scalar(x: &mut [f64; LINES]) {
    for a in (0..LINES).step_by(2) {
        hadamard_pair(x, a, a + 1);
    }
    for start in (0..LINES).step_by(4) {
        for j in 0..2 {
            hadamard_pair(x, start + j, start + j + 2);
        }
    }
    for start in (0..LINES).step_by(8) {
        for j in 0..4 {
            hadamard_pair(x, start + j, start + j + 4);
        }
    }
    for j in 0..8 {
        hadamard_pair(x, j, j + 8);
    }
    x.iter_mut().for_each(|v| *v *= 0.25);
}

/// A fast Walsh-Hadamard transform of the lines, unit-gain.
#[inline]
pub(crate) fn hadamard(x: &mut [f64; LINES]) {
    #[cfg(target_arch = "x86_64")]
    if crate::master::dsp::has_avx2_fma() {
        // SAFETY: `x` has 16 `f64` elements and AVX2 support was verified.
        unsafe { hadamard_avx2(x) };
        return;
    }
    hadamard_scalar(x);
}

/// A set of early reflection taps for both sides: delays in frames and gains.
#[derive(Clone, Copy, Default, PartialEq)]
pub(super) struct Taps {
    pub(super) delays: [[usize; ER_TAPS]; 2],
    pub(super) gains: [[f64; ER_TAPS]; 2],
    pub(super) count: usize,
}
impl Taps {
    pub(super) fn new(model: SpaceModel, size: f64, density: f64) -> Self {
        let scale = 0.4 + 0.6 * size_factor(size);
        let count = 4 + (12.0 * density).round() as usize;
        let mut taps = Self {
            count,
            ..Self::default()
        };
        for (side, (delays, gains)) in taps.delays.iter_mut().zip(&mut taps.gains).enumerate() {
            for (k, ms) in reflection_times(model).into_iter().enumerate().take(count) {
                let ms = if side == 0 { ms } else { ms * 1.19 + 3.1 };
                delays[k] = ((ms * scale / 1000.0 * RATE).round() as usize).max(1);
                let sign = if side == 0 {
                    if k % 2 == 1 { -1.0 } else { 1.0 }
                } else {
                    RIGHT_ER_SIGNS[k]
                };
                gains[k] = 0.86f64.powi(k as i32) * sign;
            }
            // The reflections together carry about the input's energy.
            let norm = 1.0 / gains.iter().map(|gain| gain * gain).sum::<f64>().sqrt();
            gains.iter_mut().for_each(|gain| *gain *= norm);
        }
        taps
    }
    #[inline]
    pub(super) fn read(&self, lines: &[Line; 2]) -> [f64; 2] {
        std::array::from_fn(|side| {
            lines[side].read_taps(
                &self.delays[side][..self.count],
                &self.gains[side][..self.count],
            )
        })
    }
}

/// A band of two high-pass and two low-pass poles. A pole pair at a cut
/// that does not touch the audible band stays out, so a wide-open tone is
/// flat to the top.
#[derive(Clone, Copy, Default)]
pub(super) struct BandTone {
    tone: Tone,
    use_high: bool,
    use_low: bool,
}
impl BandTone {
    pub(super) fn tune(&mut self, low_cut: f64, high_cut: f64) {
        self.use_high = low_cut > 20.0;
        self.use_low = high_cut < 19_990.0;
        self.tone.tune(low_cut, high_cut);
    }
    pub(super) fn clear(&mut self) {
        self.tone.clear();
    }
    #[inline]
    pub(super) fn process(&mut self, input: f64) -> f64 {
        self.tone.process_band(input, self.use_high, self.use_low)
    }
}

/// A delay with a crossfade from its old length to a new one.
#[derive(Clone, Copy)]
pub(super) struct Retime {
    pub(super) length: f64,
    pub(super) previous: f64,
}

/// The read position of one modulated delay head.
#[inline]
pub(super) fn modulated_length(
    length: f64,
    depth: f64,
    phase: f64,
    vintage: f64,
    wander: f64,
) -> f64 {
    // A shorter head must be safe before the shared depth finishes gliding.
    // Each head keeps its own bound so the outgoing head remains continuous.
    let depth = depth.min(0.45 * length);
    let wobble = vintage * 0.5 * depth * wander;
    length + (depth * phase + wobble)
}

/// Read `line` at `delay` frames: with a windowed sinc in an offline render.
#[inline]
pub(super) fn read_line(line: &Line, delay: f64, quality: RenderQuality) -> f64 {
    match quality {
        RenderQuality::Live => line.read(delay),
        RenderQuality::Offline => line.read_sinc(delay),
    }
}

/// The pre-delay read. `current` is the frame that arrives now, so a delay
/// below two frames, even none, stays exact.
#[inline]
pub(super) fn read_pre(line: &Line, current: f64, delay: f64, quality: RenderQuality) -> f64 {
    if delay >= 2.0 {
        return read_line(line, delay, quality);
    }
    let at = |k: usize| {
        if k == 0 {
            current
        } else {
            f64::from(line.at(k))
        }
    };
    let whole = delay.floor() as usize;
    let f = delay - whole as f64;
    at(whole) * (1.0 - f) + at(whole + 1) * f
}

/// The highest level in `groups`. Four running peaks let the compiler
/// compare four samples at a time.
#[inline(always)]
pub(super) fn peak(groups: [&[f64]; 4]) -> f64 {
    let mut peaks = [0.0_f64; 4];
    for group in groups {
        for four in group.chunks(4) {
            for (peak, sample) in peaks.iter_mut().zip(four) {
                *peak = peak.max(sample.abs());
            }
        }
    }
    peaks.into_iter().fold(0.0, f64::max)
}

/// The delay positions that a set of settings asks for.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Positions {
    pub(super) lines: [f64; LINES],
    pub(super) pre: f64,
    pub(super) taps: Taps,
}

/// The movement of the line read positions in one frame.
pub(super) struct Swing {
    pub(super) depth: f64,
    pub(super) vintage: f64,
    pub(super) wander: f64,
    pub(super) waves: [(f64, f64); 3],
}

/// The decay of the bands of one setting.
pub(super) struct Bands {
    pub(super) decay: f64,
    pub(super) share: f64,
    pub(super) bass: f64,
    pub(super) treble: f64,
}
