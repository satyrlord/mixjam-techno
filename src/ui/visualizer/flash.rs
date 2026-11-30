//! What drives the shaders' brightness, and the limit on full-screen flashes.

use mixjam_techno::application::analysis::BandFeatures;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

const MAX_FLASHES: usize = 3;
const FLASH_WINDOW: Duration = Duration::from_secs(1);
/// A rise or a fall of the brightness that counts as one half of a flash.
const SWING: f32 = 0.5;
/// How far a driver rises in a second when no flash is left: too slowly to
/// be one.
const SLOW_RISE_PER_SEC: f32 = 0.15;

/// The audio values that light the whole screen.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Drivers {
    pub(super) fast: [f32; 4],
    pub(super) punch: [f32; 4],
    pub(super) level: f32,
    pub(super) flux: f32,
    pub(super) flash: f32,
}

impl Drivers {
    pub(super) fn of(bands: &BandFeatures) -> Self {
        Self {
            fast: bands.fast,
            punch: bands.punch,
            level: bands.level,
            flux: bands.flux,
            flash: (bands.punch[0] * 0.75 + bands.flux * 0.55 + bands.level * 0.25).clamp(0.0, 1.0),
        }
    }

    /// How fast the shaders' clock runs.
    pub(super) fn energy(&self) -> f32 {
        (self.level * 0.65 + self.fast[0] * 0.35 + self.punch[0] * 0.25).clamp(0.0, 1.3)
    }

    /// Every shader lights the whole screen with these.
    fn brightness(&self) -> f32 {
        self.flash + self.level + self.fast[0]
    }

    /// The same drivers, with none more than `step` above `last`.
    fn rising_at_most(mut self, last: &Self, step: f32) -> Self {
        let mut last = *last;
        for (value, last) in self.values().zip(last.values()) {
            *value = value.min(*last + step);
        }
        self
    }

    fn values(&mut self) -> impl Iterator<Item = &mut f32> {
        self.fast.iter_mut().chain(&mut self.punch).chain([
            &mut self.level,
            &mut self.flux,
            &mut self.flash,
        ])
    }
}

/// Counts the flashes that the screen shows, on the wall clock. When a second
/// holds its three, the drivers fall freely and rise too slowly to flash.
#[derive(Default)]
pub(super) struct FlashLimiter {
    shown: Drivers,
    last_frame: Option<Instant>,
    flashes: VecDeque<Instant>,
    /// The brightness rose by a swing and has not fallen by one since.
    bright: bool,
    /// The brightest point since that rise, or the darkest since the fall.
    turn: f32,
}

impl FlashLimiter {
    pub(super) fn process(&mut self, now: Instant, limited: bool, raw: Drivers) -> Drivers {
        let last = self.last_frame.replace(now).unwrap_or(now);
        let dt = now.duration_since(last).as_secs_f32().min(0.1);
        while self
            .flashes
            .front()
            .is_some_and(|&flash| now.duration_since(flash) >= FLASH_WINDOW)
        {
            self.flashes.pop_front();
        }
        // The flash that is on keeps its height.
        let spent = self.flashes.len() >= MAX_FLASHES && !self.bright;
        self.shown = if limited && spent {
            raw.rising_at_most(&self.shown, SLOW_RISE_PER_SEC * dt)
        } else {
            raw
        };
        self.count_flash(now);
        self.shown
    }

    fn count_flash(&mut self, now: Instant) {
        let brightness = self.shown.brightness();
        if self.bright {
            self.turn = self.turn.max(brightness);
            if brightness <= self.turn - SWING {
                self.bright = false;
                self.turn = brightness;
            }
        } else {
            self.turn = self.turn.min(brightness);
            if brightness >= self.turn + SWING {
                self.bright = true;
                self.turn = brightness;
                self.flashes.push_back(now);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOUD: Drivers = Drivers {
        fast: [1.0; 4],
        punch: [1.0; 4],
        level: 1.0,
        flux: 1.0,
        flash: 1.0,
    };
    const DARK: Drivers = Drivers {
        fast: [0.0; 4],
        punch: [0.0; 4],
        level: 0.0,
        flux: 0.0,
        flash: 0.0,
    };

    /// Play `strobes` dark and loud frames 50 ms apart from `start`, and
    /// return what each loud frame shows.
    fn strobe(
        limiter: &mut FlashLimiter,
        start: Instant,
        strobes: u32,
        limited: bool,
        loud: Drivers,
    ) -> Vec<Drivers> {
        (0..strobes)
            .map(|step| {
                let at = start + Duration::from_millis(u64::from(step) * 100);
                limiter.process(at, limited, DARK);
                limiter.process(at + Duration::from_millis(50), limited, loud)
            })
            .collect()
    }

    #[test]
    fn a_second_shows_three_flashes_and_the_next_second_three_more() {
        let start = Instant::now();
        let mut limiter = FlashLimiter::default();
        let shown = strobe(&mut limiter, start, 10, true, LOUD);
        for (index, drivers) in shown.iter().enumerate() {
            if index < 3 {
                assert_eq!(*drivers, LOUD, "flash {index}");
            } else {
                let mut drivers = *drivers;
                assert!(
                    drivers.values().all(|value| *value < 0.05),
                    "flash {index}: {drivers:?}"
                );
            }
        }
        let next = strobe(
            &mut limiter,
            start + Duration::from_millis(1250),
            1,
            true,
            LOUD,
        );
        assert_eq!(next, [LOUD]);

        let mut limiter = FlashLimiter::default();
        let shown = strobe(&mut limiter, start, 10, false, LOUD);
        assert_eq!(shown, [LOUD; 10], "the limit is off");
    }

    #[test]
    fn each_driver_that_lights_the_screen_counts() {
        for loud in [
            Drivers { level: 1.0, ..DARK },
            Drivers { flash: 1.0, ..DARK },
            Drivers {
                fast: [1.0, 0.0, 0.0, 0.0],
                ..DARK
            },
            Drivers {
                level: 0.6,
                fast: [0.6; 4],
                ..DARK
            },
        ] {
            let mut limiter = FlashLimiter::default();
            let shown = strobe(&mut limiter, Instant::now(), 10, true, loud);
            let full = shown.iter().filter(|drivers| **drivers == loud).count();
            assert_eq!(full, 3, "{loud:?}");
        }
    }

    #[test]
    fn a_sustained_sound_is_one_flash_and_the_limit_lets_it_rise_slowly() {
        let start = Instant::now();
        let mut limiter = FlashLimiter::default();
        strobe(&mut limiter, start, 3, true, LOUD);
        limiter.process(start + Duration::from_millis(300), true, DARK);
        let mut brightness = 0.0;
        for step in 1..=40 {
            let at = start + Duration::from_millis(300 + step * 16);
            let now = limiter.process(at, true, LOUD).brightness();
            assert!(
                now >= brightness && now - brightness < 0.01,
                "from {brightness} to {now} in a frame"
            );
            brightness = now;
        }
        // A flash that is on does not lose its height to the limit.
        let mut limiter = FlashLimiter::default();
        strobe(&mut limiter, start, 2, true, LOUD);
        limiter.process(start + Duration::from_millis(200), true, DARK);
        let half = Drivers { level: 0.6, ..DARK };
        assert_eq!(
            limiter.process(start + Duration::from_millis(216), true, half),
            half
        );
        assert_eq!(
            limiter.process(start + Duration::from_millis(232), true, LOUD),
            LOUD
        );
    }
}
