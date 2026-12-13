//! Bounds and scaling shared by channel, FX, and mastering controls.

/// A knob's range in its unit, its default, and the step it moves in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KnobRange {
    pub low: f32,
    pub high: f32,
    pub default: f32,
    pub step: f32,
    /// The dial spreads the range by ratio rather than by difference.
    pub logarithmic: bool,
}
pub(crate) const fn range(low: f32, high: f32, default: f32, step: f32) -> KnobRange {
    KnobRange {
        low,
        high,
        default,
        step,
        logarithmic: false,
    }
}
pub(crate) const fn ratio_range(low: f32, high: f32, default: f32, step: f32) -> KnobRange {
    KnobRange {
        logarithmic: true,
        ..range(low, high, default, step)
    }
}
impl KnobRange {
    /// A value held to the range. A value that is not a number gives the default.
    pub(crate) fn hold(self, value: f32) -> f32 {
        if value.is_nan() {
            self.default
        } else {
            value.clamp(self.low, self.high)
        }
    }
    /// Whether a value is a finite number in the range.
    pub(crate) fn contains(self, value: f32) -> bool {
        value.is_finite() && (self.low..=self.high).contains(&value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scaling_does_not_change_limits_or_default_handling() {
        for bounds in [range(1.0, 9.0, 3.0, 0.1), ratio_range(1.0, 9.0, 3.0, 0.1)] {
            assert_eq!(bounds.hold(f32::NAN), 3.0);
            assert!(!bounds.contains(f32::NAN));
            assert!(!bounds.contains(f32::INFINITY));
            assert_eq!(bounds.hold(f32::NEG_INFINITY), 1.0);
            assert_eq!(bounds.hold(f32::INFINITY), 9.0);
            for edge in [1.0, 9.0] {
                assert!(bounds.contains(edge));
            }
        }
        let fx: KnobRange = crate::fx::DelayParam::TimeL.range();
        assert_eq!(fx.hold(f32::NAN), fx.default);
    }
}
