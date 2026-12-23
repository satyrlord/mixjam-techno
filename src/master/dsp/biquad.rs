use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Coefficients {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}
impl Coefficients {
    pub(crate) const FLAT: Self = Self {
        b0: 1.0,
        b1: 0.0,
        b2: 0.0,
        a1: 0.0,
        a2: 0.0,
    };

    fn new([b0, b1, b2]: [f64; 3], [a0, a1, a2]: [f64; 3]) -> Self {
        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
        }
    }
    /// The sine and cosine of a frequency's angle at the mix rate.
    fn angle(hz: f64) -> (f64, f64) {
        (2.0 * PI * hz / RATE).sin_cos()
    }
    pub(crate) fn low_pass(hz: f64, q: f64) -> Self {
        Self::low_pass_at(hz, q, RATE)
    }
    /// A low-pass at any sample rate, for a sound that is not at the mix rate.
    pub(crate) fn low_pass_at(hz: f64, q: f64, rate: f64) -> Self {
        let (sin, cos) = (2.0 * PI * hz / rate).sin_cos();
        let alpha = sin / (2.0 * q);
        let side = (1.0 - cos) / 2.0;
        Self::new(
            [side, 1.0 - cos, side],
            [1.0 + alpha, -2.0 * cos, 1.0 - alpha],
        )
    }
    pub(crate) fn high_pass(hz: f64, q: f64) -> Self {
        let (sin, cos) = Self::angle(hz);
        let alpha = sin / (2.0 * q);
        let side = (1.0 + cos) / 2.0;
        Self::new(
            [side, -(1.0 + cos), side],
            [1.0 + alpha, -2.0 * cos, 1.0 - alpha],
        )
    }
    pub(crate) fn all_pass(hz: f64, q: f64) -> Self {
        let (sin, cos) = Self::angle(hz);
        let alpha = sin / (2.0 * q);
        Self::new(
            [1.0 - alpha, -2.0 * cos, 1.0 + alpha],
            [1.0 + alpha, -2.0 * cos, 1.0 - alpha],
        )
    }
    pub(crate) fn peaking(hz: f64, q: f64, db: f64) -> Self {
        let (sin, cos) = Self::angle(hz);
        let alpha = sin / (2.0 * q);
        let a = 10f64.powf(db / 40.0);
        Self::new(
            [1.0 + alpha * a, -2.0 * cos, 1.0 - alpha * a],
            [1.0 + alpha / a, -2.0 * cos, 1.0 - alpha / a],
        )
    }
    /// A shelf's `alpha` term and `A` for a slope and gain. The slope is held
    /// to at most 1: above it, a high gain makes the square root negative.
    fn shelf(sin: f64, slope: f64, db: f64) -> (f64, f64) {
        let slope = slope.clamp(f64::EPSILON, 1.0);
        let a = 10f64.powf(db / 40.0);
        let alpha = sin / 2.0 * ((a + 1.0 / a) * (1.0 / slope - 1.0) + 2.0).sqrt();
        (a, 2.0 * a.sqrt() * alpha)
    }
    pub(crate) fn low_shelf(hz: f64, slope: f64, db: f64) -> Self {
        Self::shelf_biquad(hz, slope, db, false)
    }
    pub(crate) fn high_shelf(hz: f64, slope: f64, db: f64) -> Self {
        Self::shelf_biquad(hz, slope, db, true)
    }
    fn shelf_biquad(hz: f64, slope: f64, db: f64, high: bool) -> Self {
        let (sin, cos) = Self::angle(hz);
        let (a, root) = Self::shelf(sin, slope, db);
        let sum = a + 1.0;
        let diff = a - 1.0;
        let (num_term, den_term, num_mid, den_mid) = if high {
            (
                sum + diff * cos,
                sum - diff * cos,
                -2.0 * a * (diff + sum * cos),
                2.0 * (diff - sum * cos),
            )
        } else {
            (
                sum - diff * cos,
                sum + diff * cos,
                2.0 * a * (diff - sum * cos),
                -2.0 * (diff + sum * cos),
            )
        };
        Self::new(
            [a * (num_term + root), num_mid, a * (num_term - root)],
            [den_term + root, den_mid, den_term - root],
        )
    }
    /// Poles mapped from continuous-time `s^2 + 2*zeta*w0*s + w0^2` via `z = exp(s*T)`.
    fn matched_poles(w0: f64, zeta: f64) -> (f64, f64) {
        if zeta <= 1.0 {
            let r = (-zeta * w0).exp();
            let a1 = -2.0 * r * (w0 * (1.0 - zeta * zeta).max(0.0).sqrt()).cos();
            (a1, r * r)
        } else {
            let s = (zeta * zeta - 1.0).sqrt();
            let r1 = (-w0 * (zeta + s)).exp();
            let r2 = (-w0 * (zeta - s)).exp();
            (-(r1 + r2), r1 * r2)
        }
    }
    /// Solve symmetric real biquad numerator `[b0, b1, b2]` matching DC, Nyquist,
    /// and crossover frequency `f0` squared magnitudes against analog prototype.
    fn solve_matched_numerator(
        a1: f64,
        a2: f64,
        f0: f64,
        g0_sq: f64,
        g_nyq_sq: f64,
        g_f0_sq: f64,
    ) -> [f64; 3] {
        let a0_sq = (1.0 + a1 + a2).powi(2);
        let a1_sq = (1.0 - a1 + a2).powi(2);
        let phi0 = (PI * f0 / RATE).sin().powi(2);
        let a_f0 = a0_sq * (1.0 - phi0) + a1_sq * phi0 - 16.0 * a2 * phi0 * (1.0 - phi0);
        let b0_sq = g0_sq * a0_sq;
        let b1_sq = g_nyq_sq * a1_sq;
        let b_f0 = g_f0_sq * a_f0;
        let four_b0b2 = -(b_f0 - b0_sq * (1.0 - phi0) - b1_sq * phi0) / (4.0 * phi0 * (1.0 - phi0));
        let sb0 = b0_sq.max(0.0).sqrt();
        let sb1 = b1_sq.max(0.0).sqrt();
        let w = 0.5 * (sb0 + sb1);
        let b1 = 0.5 * (sb0 - sb1);
        let disc = (w * w - four_b0b2).max(0.0).sqrt();
        [0.5 * (w + disc), b1, 0.5 * (w - disc)]
    }
    /// Continuous-time analog RBJ high-shelf squared magnitude at frequency `hz`.
    pub(crate) fn analog_high_shelf_mag2(hz: f64, fc: f64, slope: f64, db: f64) -> f64 {
        let slope = slope.clamp(f64::EPSILON, 1.0);
        let a = 10f64.powf(db / 40.0);
        let inv_q = ((a + 1.0 / a) * (1.0 / slope - 1.0) + 2.0).sqrt();
        let k = a.sqrt() * inv_q;
        let u = hz / fc;
        let uu = u * u;
        (a * a) * ((1.0 - a * uu).powi(2) + (k * u).powi(2)) / ((a - uu).powi(2) + (k * u).powi(2))
    }
    /// Nyquist-decramped high-shelf filter matching the continuous-time analog prototype.
    pub(crate) fn high_shelf_matched(hz: f64, slope: f64, db: f64) -> Self {
        if db.abs() < 1e-9 {
            return Self::FLAT;
        }
        if db < 0.0 {
            let boost = Self::high_shelf_matched(hz, slope, -db);
            return Self::new([1.0, boost.a1, boost.a2], [boost.b0, boost.b1, boost.b2]);
        }
        let slope = slope.clamp(f64::EPSILON, 1.0);
        let a = 10f64.powf(db / 40.0);
        let inv_q = ((a + 1.0 / a) * (1.0 / slope - 1.0) + 2.0).sqrt();
        let w_p = 2.0 * PI * hz * a.sqrt() / RATE;
        let (a1, a2) = Self::matched_poles(w_p, 0.5 * inv_q);
        let g_nyq_sq = Self::analog_high_shelf_mag2(0.5 * RATE, hz, slope, db);
        let b = Self::solve_matched_numerator(a1, a2, hz, 1.0, g_nyq_sq, a * a);
        Self::new(b, [1.0, a1, a2])
    }
    /// Nyquist-decramped peaking EQ filter matching the continuous-time analog prototype.
    pub(crate) fn peaking_matched(hz: f64, q: f64, db: f64) -> Self {
        if db.abs() < 1e-9 {
            return Self::FLAT;
        }
        let a = 10f64.powf(db / 40.0);
        let w0 = 2.0 * PI * hz / RATE;
        let (a1, a2) = Self::matched_poles(w0, 1.0 / (2.0 * q * a));
        let u = 0.5 * RATE / hz;
        let uu = 1.0 - u * u;
        let g_nyq_sq = (uu * uu + (u * a / q).powi(2)) / (uu * uu + (u / (q * a)).powi(2));
        let b = Self::solve_matched_numerator(a1, a2, hz, 1.0, g_nyq_sq, a.powi(4));
        Self::new(b, [1.0, a1, a2])
    }
    /// Coefficients given directly, for filters designed elsewhere.
    pub(crate) fn raw(b: [f64; 3], a: [f64; 3]) -> Self {
        Self::new(b, a)
    }
    /// `[b0, b1, b2, a1, a2]`, for a filter that runs its own loop.
    pub(crate) fn values(&self) -> [f64; 5] {
        [self.b0, self.b1, self.b2, self.a1, self.a2]
    }
    /// The magnitude response at a frequency.
    pub(crate) fn magnitude(&self, hz: f64) -> f64 {
        let w = 2.0 * PI * hz / RATE;
        let part = |c0: f64, c1: f64, c2: f64| {
            let re = c0 + c1 * w.cos() + c2 * (2.0 * w).cos();
            let im = -(c1 * w.sin() + c2 * (2.0 * w).sin());
            re.hypot(im)
        };
        part(self.b0, self.b1, self.b2) / part(1.0, self.a1, self.a2)
    }
}

/// A biquad in transposed direct form 2, in double precision, with state
/// for two channels. Its coefficients may change between samples.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Biquad {
    coefficients: Coefficients,
    state: [[f64; 2]; 2],
}
impl Biquad {
    pub(crate) const FLAT: Self = Self::new(Coefficients::FLAT);

    pub(crate) const fn new(coefficients: Coefficients) -> Self {
        Self {
            coefficients,
            state: [[0.0; 2]; 2],
        }
    }
    pub(crate) fn set(&mut self, coefficients: Coefficients) {
        self.coefficients = coefficients;
    }
    pub(crate) fn clear(&mut self) {
        self.state = [[0.0; 2]; 2];
    }
    /// Whether the filter holds only silence.
    pub(crate) fn is_at_rest(&self) -> bool {
        self.state == [[0.0; 2]; 2]
    }
    pub(crate) fn history(&self) -> [[f64; 2]; 2] {
        self.state
    }
    pub(crate) fn set_history(&mut self, history: [[f64; 2]; 2]) {
        self.state = history;
    }
    #[inline]
    pub(crate) fn process(&mut self, channel: usize, input: f64) -> f64 {
        let c = &self.coefficients;
        let [s1, s2] = &mut self.state[channel];
        let output = c.b0 * input + *s1;
        *s1 = flush(c.b1 * input - c.a1 * output + *s2);
        *s2 = flush(c.b2 * input - c.a2 * output);
        output
    }

    #[inline]
    pub(crate) fn process_unflushed(&mut self, channel: usize, input: f64) -> f64 {
        let c = &self.coefficients;
        let [s1, s2] = &mut self.state[channel];
        let output = c.b0 * input + *s1;
        *s1 = c.b1 * input - c.a1 * output + *s2;
        *s2 = c.b2 * input - c.a2 * output;
        output
    }

    pub(crate) fn flush_state(&mut self) {
        for ch in &mut self.state {
            if ch[0].abs() < 1e-46 {
                ch[0] = 0.0;
            }
            if ch[1].abs() < 1e-46 {
                ch[1] = 0.0;
            }
        }
    }
}

/// A `Biquad` that holds each state of both channels side by side, so that
/// one frame runs as one pair of lanes. Each lane does the same arithmetic as
/// `Biquad::process_unflushed`, so it gives the same bits.
#[derive(Clone, Copy, Debug)]
pub(crate) struct StereoBiquad {
    coefficients: Coefficients,
    s1: [f64; 2],
    s2: [f64; 2],
}
impl StereoBiquad {
    pub(crate) const FLAT: Self = Self::new(Coefficients::FLAT);

    pub(crate) const fn new(coefficients: Coefficients) -> Self {
        Self {
            coefficients,
            s1: [0.0; 2],
            s2: [0.0; 2],
        }
    }

    pub(crate) fn set(&mut self, coefficients: Coefficients) {
        self.coefficients = coefficients;
    }

    #[inline]
    pub(crate) fn process_unflushed(&mut self, input: [f64; 2]) -> [f64; 2] {
        let c = &self.coefficients;
        let output = [c.b0 * input[0] + self.s1[0], c.b0 * input[1] + self.s1[1]];
        self.s1 = [
            c.b1 * input[0] - c.a1 * output[0] + self.s2[0],
            c.b1 * input[1] - c.a1 * output[1] + self.s2[1],
        ];
        self.s2 = [
            c.b2 * input[0] - c.a2 * output[0],
            c.b2 * input[1] - c.a2 * output[1],
        ];
        output
    }

    /// Whether the filter holds only silence.
    pub(crate) fn is_at_rest(&self) -> bool {
        self.s1 == [0.0; 2] && self.s2 == [0.0; 2]
    }

    /// The block-end guard of `Biquad::flush_state`.
    pub(crate) fn flush_state(&mut self) {
        for state in self.s1.iter_mut().chain(&mut self.s2) {
            if state.abs() < 1e-46 {
                *state = 0.0;
            }
        }
    }
}

/// One channel's sample through biquads in a row.
#[inline]
pub(crate) fn cascade(filters: &mut [Biquad], channel: usize, sample: f64) -> f64 {
    filters
        .iter_mut()
        .fold(sample, |sample, filter| filter.process(channel, sample))
}

// Saturation helpers ------------------------------------------------------------------

/// A power far below hearing, so that silence divides by nothing.
pub(crate) const POWER_FLOOR: f64 = 1e-12;

/// `ln cosh u`, the antiderivative of `tanh`, without overflow.
#[inline]
pub(crate) fn log_cosh(u: f64) -> f64 {
    let size = u.abs();
    size + (-2.0 * size).exp().ln_1p() - std::f64::consts::LN_2
}

/// A power detector: two one-pole stages in a row, which smooth the ripple
/// of a low note far better than one stage with the same response time.
#[derive(Clone, Copy, Default)]
pub(crate) struct PowerDetector([f64; 2]);

impl PowerDetector {
    #[inline]
    pub(crate) fn follow(&mut self, power: f64, pole: f64) -> f64 {
        let [first, second] = &mut self.0;
        *first = flush(power + (*first - power) * pole);
        *second = flush(*first + (*second - *first) * pole);
        *second
    }
}

// Oversampling -------------------------------------------------------------------
