use super::run::STAGE_HIGH;
use super::*;

/// The saturation curve at drive `u`: `tanh` on the positive half, and on
/// the negative half `tanh` blended toward the straight line by
/// `character`. Both halves leave zero with slope one, so the curve is
/// smooth for every character.
#[inline]
pub(super) fn curve(u: f64, character: f64) -> f64 {
    let bent = u.tanh();
    if u >= 0.0 {
        bent
    } else {
        bent + character * (u - bent)
    }
}

pub(super) const PI2_24: f64 = std::f64::consts::PI * std::f64::consts::PI / 24.0;
pub(super) const LUT_MAX: f64 = 12.0;
pub(super) const LUT_SEGMENTS: usize = 512;
pub(super) const LUT_H: f64 = LUT_MAX / LUT_SEGMENTS as f64;
pub(super) const LUT_INV_H: f64 = LUT_SEGMENTS as f64 / LUT_MAX;

#[inline]
pub(super) fn horner(x: f64, coeffs: &[f64]) -> f64 {
    let mut acc = 0.0;
    for &c in coeffs.iter().rev() {
        acc = acc * x + c;
    }
    acc
}

/// The second antiderivative of `tanh` (`∫_0^u ln(cosh(t)) dt`, zero at zero).
#[inline]
pub(super) fn f2_tanh(u: f64) -> f64 {
    const TAYLOR_COEFFS: [f64; 7] = [
        1.0 / 6.0,
        -1.0 / 60.0,
        1.0 / 315.0,
        -17.0 / 22_680.0,
        31.0 / 155_925.0,
        -1382.0 / 24_324_300.0,
        21_844.0 / 1_277_025_750.0,
    ];
    // Li_2(-z) = sum_{k>=1} (-1)^k * z^k / k^2; unrolled table avoids loop/div.
    const LI2_COEFFS: [f64; 18] = [
        -1.0,
        1.0 / 4.0,
        -1.0 / 9.0,
        1.0 / 16.0,
        -1.0 / 25.0,
        1.0 / 36.0,
        -1.0 / 49.0,
        1.0 / 64.0,
        -1.0 / 81.0,
        1.0 / 100.0,
        -1.0 / 121.0,
        1.0 / 144.0,
        -1.0 / 169.0,
        1.0 / 196.0,
        -1.0 / 225.0,
        1.0 / 256.0,
        -1.0 / 289.0,
        1.0 / 324.0,
    ];
    let a = u.abs();
    let val = if a < 0.5 {
        let a2 = a * a;
        a * a2 * horner(a2, &TAYLOR_COEFFS)
    } else if a >= 18.5 {
        0.5 * a * a - a * std::f64::consts::LN_2 + PI2_24
    } else {
        let z = (-2.0 * a).exp();
        let terms = if z <= 0.05 { 5 } else { 18 };
        let li2 = z * horner(z, &LI2_COEFFS[..terms]);
        0.5 * a * a - a * std::f64::consts::LN_2 + PI2_24 + 0.5 * li2
    };
    if u >= 0.0 { val } else { -val }
}

pub(super) static F2_TANH_LUT: LazyLock<[[f64; 4]; LUT_SEGMENTS]> = LazyLock::new(|| {
    std::array::from_fn(|i| {
        let x0 = i as f64 * LUT_H;
        let x1 = (i + 1) as f64 * LUT_H;
        let y0 = f2_tanh(x0);
        let y1 = f2_tanh(x1);
        let m0 = log_cosh(x0) * LUT_H;
        let m1 = log_cosh(x1) * LUT_H;
        [
            y0,
            m0,
            3.0 * (y1 - y0) - 2.0 * m0 - m1,
            2.0 * (y0 - y1) + m0 + m1,
        ]
    })
});

/// Force initialization of Drive antiderivative LUT before playback starts.
pub(crate) fn prepare_tables() {
    LazyLock::force(&F2_TANH_LUT);
}

#[inline]
pub(super) fn fast_f2_tanh(u: f64, lut: &[[f64; 4]; LUT_SEGMENTS]) -> f64 {
    let a = u.abs();
    let val = if a >= LUT_MAX {
        0.5 * a * a - a * std::f64::consts::LN_2 + PI2_24
    } else {
        let scaled = a * LUT_INV_H;
        let idx = (scaled as usize).min(LUT_SEGMENTS - 1);
        let t = scaled - idx as f64;
        let [c0, c1, c2, c3] = lut[idx];
        ((c3 * t + c2) * t + c1) * t + c0
    };
    if u >= 0.0 { val } else { -val }
}

#[inline]
pub(super) fn fast_log_cosh(u: f64, lut: &[[f64; 4]; LUT_SEGMENTS]) -> f64 {
    let a = u.abs();
    if a >= LUT_MAX {
        a - std::f64::consts::LN_2
    } else {
        let scaled = a * LUT_INV_H;
        let idx = (scaled as usize).min(LUT_SEGMENTS - 1);
        let t = scaled - idx as f64;
        let [_, c1, c2, c3] = lut[idx];
        ((3.0 * c3 * t + 2.0 * c2) * t + c1) * LUT_INV_H
    }
}

#[inline]
pub(super) fn eval_f1<const FAST: bool>(
    u: f64,
    character: f64,
    lut: &[[f64; 4]; LUT_SEGMENTS],
) -> f64 {
    let bent = if FAST {
        fast_log_cosh(u, lut)
    } else {
        log_cosh(u)
    };
    if u >= 0.0 {
        bent
    } else {
        bent + character * (0.5 * u * u - bent)
    }
}

#[inline]
pub(super) fn eval_f2<const FAST: bool>(
    u: f64,
    character: f64,
    lut: &[[f64; 4]; LUT_SEGMENTS],
) -> f64 {
    let bent = if FAST {
        fast_f2_tanh(u, lut)
    } else {
        f2_tanh(u)
    };
    if u >= 0.0 {
        bent
    } else {
        bent + character * ((u * u * u / 6.0) - bent)
    }
}

pub(super) const ADAA2_EPS: f64 = 1e-4;

#[inline]
pub(super) fn d1_quotient<const FAST: bool>(
    x0: f64,
    x1: f64,
    f2_0: f64,
    f2_1: f64,
    character: f64,
    lut: &[[f64; 4]; LUT_SEGMENTS],
) -> f64 {
    let dx = x0 - x1;
    if dx.abs() < ADAA2_EPS {
        eval_f1::<FAST>(0.5 * (x0 + x1), character, lut)
    } else {
        (f2_0 - f2_1) / dx
    }
}

/// The output of one ADAA2 step from the inputs `[x0, x1, x2]` (newest
/// first), the second antiderivative at `x1`, and the first divided
/// differences `[d1(x0, x1), d1(x1, x2)]`.
#[inline]
pub(super) fn d2_quotient<const FAST: bool>(
    [x0, x1, x2]: [f64; 3],
    f2_1: f64,
    [d1_cur, d1_prev]: [f64; 2],
    character: f64,
    lut: &[[f64; 4]; LUT_SEGMENTS],
) -> f64 {
    let dx2 = x0 - x2;
    if dx2.abs() < ADAA2_EPS {
        let m = 0.5 * (x0 + x2);
        let dm = m - x1;
        if dm.abs() < ADAA2_EPS {
            curve(0.5 * (m + x1), character)
        } else {
            2.0 * (eval_f1::<FAST>(m, character, lut)
                - (eval_f2::<FAST>(m, character, lut) - f2_1) / dm)
                / dm
        }
    } else {
        2.0 * (d1_cur - d1_prev) / dx2
    }
}

/// Second-order antiderivative anti-aliasing evaluator in `f64`.
#[derive(Clone, Copy, Default)]
pub(super) struct Adaa2 {
    x1: f64,
    x2: f64,
    f2_1: f64,
    d1_prev: f64,
}

impl Adaa2 {
    #[inline]
    pub(super) fn step<const FAST: bool>(
        &mut self,
        x0: f64,
        character: f64,
        lut: &[[f64; 4]; LUT_SEGMENTS],
    ) -> f64 {
        let f2_0 = eval_f2::<FAST>(x0, character, lut);
        let d1_cur = d1_quotient::<FAST>(x0, self.x1, f2_0, self.f2_1, character, lut);
        let y = d2_quotient::<FAST>(
            [x0, self.x1, self.x2],
            self.f2_1,
            [d1_cur, self.d1_prev],
            character,
            lut,
        );
        self.x2 = self.x1;
        self.x1 = x0;
        self.f2_1 = f2_0;
        self.d1_prev = d1_cur;
        y
    }
}

/// `Adaa2` for both channels, one per lane. Each lane gives the same bits as
/// `Adaa2::step` on its own channel.
#[derive(Clone, Copy, Default)]
pub(super) struct StereoAdaa2 {
    x1: [f64; 2],
    x2: [f64; 2],
    f2_1: [f64; 2],
    d1_prev: [f64; 2],
}

impl StereoAdaa2 {
    /// One channel through the scalar `Adaa2`.
    #[inline]
    pub(super) fn step_lane<const FAST: bool>(
        &mut self,
        ch: usize,
        x0: f64,
        character: f64,
        lut: &[[f64; 4]; LUT_SEGMENTS],
    ) -> f64 {
        let mut lane = Adaa2 {
            x1: self.x1[ch],
            x2: self.x2[ch],
            f2_1: self.f2_1[ch],
            d1_prev: self.d1_prev[ch],
        };
        let y = lane.step::<FAST>(x0, character, lut);
        self.x1[ch] = lane.x1;
        self.x2[ch] = lane.x2;
        self.f2_1[ch] = lane.f2_1;
        self.d1_prev[ch] = lane.d1_prev;
        y
    }

    /// Run `xs`, both channels in time order, through the fast table in
    /// place: at most `STAGE_HIGH` samples. It makes three passes: the
    /// second antiderivatives, the first divided differences, and the
    /// second ones. No pass waits on a long chain from the sample before, so
    /// the processor overlaps the samples. Each output and the final state
    /// have the same bits as `Adaa2::step::<true>` sample by sample.
    pub(super) fn run_fast(
        &mut self,
        xs: &mut [[f64; 2]],
        character: f64,
        lut: &[[f64; 4]; LUT_SEGMENTS],
    ) {
        let m = xs.len();
        if m == 0 {
            return;
        }
        // `x[k + 2]` is sample `k`; `x[0]` and `x[1]` are the two before it.
        let mut x = [[0.0_f64; 2]; STAGE_HIGH + 2];
        x[0] = self.x2;
        x[1] = self.x1;
        x[2..m + 2].copy_from_slice(xs);
        // `f2[k + 1]` and `d1[k + 1]` belong to sample `k`; index 0 to the
        // one before it.
        let mut f2 = [[0.0_f64; 2]; STAGE_HIGH + 1];
        f2[0] = self.f2_1;
        for (f, x0) in f2[1..=m].iter_mut().zip(&x[2..m + 2]) {
            *f = [
                eval_f2::<true>(x0[0], character, lut),
                eval_f2::<true>(x0[1], character, lut),
            ];
        }
        let mut d1 = [[0.0_f64; 2]; STAGE_HIGH + 1];
        d1[0] = self.d1_prev;
        for k in 0..m {
            d1[k + 1] = fast_d1_pair(x[k + 2], x[k + 1], f2[k + 1], f2[k], character, lut);
        }
        for (k, y) in xs.iter_mut().enumerate() {
            *y = fast_d2_pair(
                [x[k + 2], x[k + 1], x[k]],
                f2[k],
                [d1[k + 1], d1[k]],
                character,
                lut,
            );
        }
        self.x2 = x[m];
        self.x1 = x[m + 1];
        self.f2_1 = f2[m];
        self.d1_prev = d1[m];
    }
}

#[inline]
fn fast_d1_pair(
    x0: [f64; 2],
    x1: [f64; 2],
    f2_0: [f64; 2],
    f2_1: [f64; 2],
    character: f64,
    lut: &[[f64; 4]; LUT_SEGMENTS],
) -> [f64; 2] {
    let dx = [x0[0] - x1[0], x0[1] - x1[1]];
    // `>=` is false for NaN, which takes the scalar path, as `Adaa2::step` does.
    if dx[0].abs() >= ADAA2_EPS && dx[1].abs() >= ADAA2_EPS {
        [(f2_0[0] - f2_1[0]) / dx[0], (f2_0[1] - f2_1[1]) / dx[1]]
    } else {
        [
            d1_quotient::<true>(x0[0], x1[0], f2_0[0], f2_1[0], character, lut),
            d1_quotient::<true>(x0[1], x1[1], f2_0[1], f2_1[1], character, lut),
        ]
    }
}

#[inline]
fn fast_d2_pair(
    xs: [[f64; 2]; 3],
    f2_prev: [f64; 2],
    d1_pair: [[f64; 2]; 2],
    character: f64,
    lut: &[[f64; 4]; LUT_SEGMENTS],
) -> [f64; 2] {
    let [x0, x1, x2] = xs;
    let [d1_0, d1_1] = d1_pair;
    let dx2 = [x0[0] - x2[0], x0[1] - x2[1]];
    if dx2[0].abs() >= ADAA2_EPS && dx2[1].abs() >= ADAA2_EPS {
        [
            2.0 * (d1_0[0] - d1_1[0]) / dx2[0],
            2.0 * (d1_0[1] - d1_1[1]) / dx2[1],
        ]
    } else {
        [
            d2_quotient::<true>(
                [x0[0], x1[0], x2[0]],
                f2_prev[0],
                [d1_0[0], d1_1[0]],
                character,
                lut,
            ),
            d2_quotient::<true>(
                [x0[1], x1[1], x2[1]],
                f2_prev[1],
                [d1_0[1], d1_1[1]],
                character,
                lut,
            ),
        ]
    }
}

/// `LinearAdaa2` for both channels, one per lane.
#[derive(Clone, Copy, Default)]
pub(super) struct StereoLinearAdaa2 {
    x1: [f64; 2],
    x2: [f64; 2],
}

impl StereoLinearAdaa2 {
    #[inline]
    pub(super) fn step(&mut self, x0: [f64; 2]) -> [f64; 2] {
        let y = [
            (x0[0] + self.x1[0] + self.x2[0]) / 3.0,
            (x0[1] + self.x1[1] + self.x2[1]) / 3.0,
        ];
        self.x2 = self.x1;
        self.x1 = x0;
        y
    }

    /// Run `xs`, both channels in time order, through `step` in place.
    pub(super) fn run(&mut self, xs: &mut [[f64; 2]]) {
        for x in xs {
            *x = self.step(*x);
        }
    }

    #[inline]
    pub(super) fn step_lane(&mut self, ch: usize, x0: f64) -> f64 {
        let mut lane = LinearAdaa2 {
            x1: self.x1[ch],
            x2: self.x2[ch],
        };
        let y = lane.step(x0);
        self.x1[ch] = lane.x1;
        self.x2[ch] = lane.x2;
        y
    }
}

/// Exact ADAA2 straight-line reference (`f(x) = x`), sharing the 1-sample
/// high-rate group delay of `Adaa2` (`(x0 + x1 + x2) / 3`).
#[derive(Clone, Copy, Default)]
pub(super) struct LinearAdaa2 {
    x1: f64,
    x2: f64,
}

impl LinearAdaa2 {
    #[inline]
    pub(super) fn step(&mut self, x0: f64) -> f64 {
        let y = (x0 + self.x1 + self.x2) / 3.0;
        self.x2 = self.x1;
        self.x1 = x0;
        y
    }
}

/// The time constant of each of the two stages of the detectors that match
/// the copy to the clean track, in seconds.
pub(super) const MATCH_TIME: f64 = 0.015;
/// The same for the detectors that hold the result at the clean track's power.
pub(super) const LEVEL_TIME: f64 = 0.15;
/// Soft power-match gate corner (`-55 dBFS` RMS^2 = `10^-5.5`), preventing
/// gain-matching multipliers from lifting quiet tails or noise floors.
pub(super) const MATCH_GATE_POWER: f64 = 3.162_277_660_168_379_5e-6;
/// The corner of the blockers that take the offset out of the copy.
pub(super) const BLOCKER_HZ: f64 = 5.0;
/// The quality factors of the two sections of a fourth-order Butterworth
/// high-pass.
pub(super) const FOCUS_Q: [f64; 2] = [0.541_196_100_146_197, 1.306_562_964_876_376_5];
/// How far the matching gains may go, in dB: the copy's below and above the
/// drive, and the output's either way.
pub(super) const MATCH_BELOW_DB: f64 = 6.0;
pub(super) const MATCH_ABOVE_DB: f64 = 12.0;
pub(super) const OUTPUT_MATCH_DB: f64 = 12.0;
