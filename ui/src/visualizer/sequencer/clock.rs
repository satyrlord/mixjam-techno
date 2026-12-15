//! Shader clocks and audio-driven fades shared by live playback and offline export.

use super::*;

impl PartySequencer {
    /// Advance live fade visibility and smoothness-matched shader time.
    pub(in super::super) fn advance_live_motion(
        &mut self,
        now: Instant,
        drive: f32,
        smoothness: f32,
        level: f32,
        beat: &BeatClock,
        playing_mix: bool,
    ) -> f64 {
        let elapsed = self.elapsed_since(now);
        self.step_motion(MotionFrame {
            dt: elapsed.clamp(0.001, 0.1),
            elapsed,
            drive,
            smoothness,
            level,
            beat,
            playing_mix,
        })
    }

    /// Advance offline fade visibility and smoothness-matched shader time.
    pub(in super::super) fn advance_offline_motion(
        &mut self,
        dt: f64,
        drive: f32,
        smoothness: f32,
        level: f32,
        beat: &BeatClock,
        playing_mix: bool,
    ) -> f64 {
        self.step_motion(MotionFrame {
            dt: dt.max(0.001),
            elapsed: dt,
            drive,
            smoothness,
            level,
            beat,
            playing_mix,
        })
    }

    /// Smooth the low-frequency envelope for subtle 2.5D breathing and bokeh.
    pub(in super::super) fn update_bass_breath(&mut self, bass: f32) {
        let dt = self.last_dt as f32;
        let target = bass.clamp(0.0, 1.0);
        let tau = if target > self.smoothed_bass {
            0.85
        } else {
            1.45
        };
        let alpha = 1.0 - (-dt / tau).exp();
        self.smoothed_bass += (target - self.smoothed_bass) * alpha;
    }

    fn elapsed_since(&mut self, now: Instant) -> f64 {
        let elapsed = self
            .last_frame
            .map_or(0.016, |prev| now.duration_since(prev).as_secs_f64())
            .max(0.0);
        self.last_frame = Some(now);
        elapsed
    }

    fn step_motion(&mut self, frame: MotionFrame<'_>) -> f64 {
        self.update_fade(frame.beat, frame.playing_mix, frame.level, frame.dt as f32);
        let fade = f64::from(self.fade_visibility.clamp(0.0, 1.0));
        let drive = f64::from(frame.drive.clamp(0.0, 1.5));
        let target_speed =
            (FADE_MIN_SPEED + (IDLE_SPEED - FADE_MIN_SPEED) * fade + 2.20 * drive * fade.max(0.20))
                .clamp(FADE_MIN_SPEED, 3.2);
        let smooth = f64::from(frame.smoothness.clamp(0.0, 1.0));
        let base_tau = 0.16 + 0.74 * smooth;
        let tau = if self.fade_visibility < 0.95 {
            base_tau.max(0.55)
        } else {
            base_tau
        };
        let alpha = 1.0 - (-frame.dt / tau).exp();
        self.smoothed_speed += (target_speed - self.smoothed_speed) * alpha;
        self.time_sec += frame.dt * self.smoothed_speed;
        self.last_dt = frame.dt;
        self.last_elapsed_dt = frame.elapsed;
        self.last_speed = self.smoothed_speed;
        self.frames = self.frames.wrapping_add(1);
        self.time_sec
    }

    /// Integrate the energy-scaled tunnel travel clock (ambient cruise up to
    /// `MAX_TRAVEL_RATE`) and independent per-band ornamental phases monotonically.
    pub(in super::super) fn update_tunnel_motion(
        &mut self,
        band_energy: [f32; 4],
        balanced_activity: f32,
        smoothness: f32,
        playing_mix: bool,
    ) {
        let dt = self.last_dt;
        let fade = f64::from(self.fade_visibility.clamp(0.0, 1.0));
        let b = band_energy.map(|v| f64::from(v.clamp(0.0, 1.0)));
        let mean_band = 0.22 * b[0] + 0.26 * b[1] + 0.28 * b[2] + 0.24 * b[3];
        let peak_band = b[0].max(b[1]).max(b[2]).max(b[3]);
        let spectral = (mean_band * 0.72 + peak_band * 0.28).clamp(0.0, 1.0);
        let act = f64::from(balanced_activity.clamp(0.0, 1.0));
        let raw_drive = (spectral * (0.16 + 0.84 * act) + act * 0.28).clamp(0.0, 1.0);
        let fade_mul = (0.25 + 0.75 * fade).clamp(0.25, 1.0);
        let target_norm = if !playing_mix {
            TRAVEL_IDLE_NORM
        } else {
            let drive = raw_drive.powf(1.12) * self.direction.speed();
            ((TRAVEL_IDLE_NORM + (1.0 - TRAVEL_IDLE_NORM) * drive) * fade_mul)
                .clamp(TRAVEL_IDLE_NORM, 1.0)
        };
        let smooth = f64::from(smoothness.clamp(0.0, 1.0));
        let tau = if target_norm > self.smoothed_travel_norm {
            0.22 + 0.48 * smooth
        } else {
            0.50 + 0.65 * smooth
        };
        let alpha = 1.0 - (-dt / tau).exp();
        self.smoothed_travel_norm = (self.smoothed_travel_norm
            + (target_norm - self.smoothed_travel_norm) * alpha)
            .clamp(TRAVEL_IDLE_NORM, 1.0);
        self.travel_rate = MAX_TRAVEL_RATE * self.smoothed_travel_norm;
        self.travel_sec += dt * self.travel_rate;

        let motion_scale = 0.35 + 0.65 * act;
        let band_alpha = 1.0 - (-dt / 0.08).exp();
        for (i, &energy) in b.iter().enumerate() {
            let target_rate = if !playing_mix {
                BAND_PHASE_BASE[i] * 0.6
            } else {
                (BAND_PHASE_BASE[i] * 0.70 + BAND_PHASE_GAIN[i] * energy * motion_scale) * fade_mul
            };
            self.band_phase_rate[i] += (target_rate - self.band_phase_rate[i]) * band_alpha;
            self.band_phase[i] += dt * self.band_phase_rate[i];
        }
    }

    fn update_fade(&mut self, beat: &BeatClock, playing_mix: bool, level: f32, dt: f32) {
        let bar = beat.bar_index as f32 + beat.bar_phase.clamp(0.0, 1.0);
        if !playing_mix {
            self.fade_stopped(dt);
            return;
        }
        let started = !self.was_playing;
        let restarted_at_opening = bar < 0.25 && self.last_bar.is_some_and(|last| last >= 0.25);
        self.was_playing = true;
        if started || restarted_at_opening {
            self.sync_fade_start(beat, bar, level);
        }
        self.smooth_fade_level(level, dt);
        self.follow_fade_target(beat, bar, dt);
        if bar >= 0.5 && self.fade_visibility >= 0.96 && beat.opening_fade_bars <= bar {
            self.opening_settled = true;
        }
    }

    fn fade_stopped(&mut self, dt: f32) {
        self.was_playing = false;
        self.opening_settled = false;
        let alpha = 1.0 - (-dt / 0.25).exp();
        self.fade_visibility += (1.0 - self.fade_visibility) * alpha;
        self.smoothed_level = 0.0;
    }

    fn smooth_fade_level(&mut self, level: f32, dt: f32) {
        let tau = if level > self.smoothed_level {
            0.18
        } else {
            0.45
        };
        self.smoothed_level += (level - self.smoothed_level) * (1.0 - (-dt / tau).exp());
    }

    fn follow_fade_target(&mut self, beat: &BeatClock, bar: f32, dt: f32) {
        let target = self.fade_target(beat, bar);
        let fade_tau = if target < self.fade_visibility {
            0.38
        } else {
            0.30
        };
        self.fade_visibility = (self.fade_visibility
            + (target - self.fade_visibility) * (1.0 - (-dt / fade_tau).exp()))
        .clamp(0.0, 1.0);
    }

    fn sync_fade_start(&mut self, beat: &BeatClock, bar: f32, level: f32) {
        let explicit = section_fade_kind(
            beat.section_name.as_deref(),
            beat.section_index,
            beat.next_section_bar.is_none(),
        );
        if bar < 0.5 {
            self.opening_settled = false;
            if beat.opening_fade_bars > 0.0 || explicit == Some(FadeKind::In) || level < 0.08 {
                self.fade_visibility = 0.0;
                self.smoothed_level = level;
                self.smoothed_speed = FADE_MIN_SPEED;
            }
        } else {
            self.opening_settled = true;
            if explicit.is_none() {
                self.fade_visibility = 1.0;
            }
        }
    }

    pub(super) fn fade_target(&mut self, beat: &BeatClock, bar: f32) -> f32 {
        let explicit = section_fade_kind(
            beat.section_name.as_deref(),
            beat.section_index,
            beat.next_section_bar.is_none(),
        );
        if let Some(kind) = explicit {
            return explicit_section_fade(kind, beat, bar, self.smoothed_level);
        }
        let opening = if self.opening_settled {
            1.0
        } else {
            self.opening_fade_target(beat, bar).unwrap_or(1.0)
        };
        opening.min(closing_fade_target(beat, bar, self.smoothed_level).unwrap_or(1.0))
    }

    fn opening_fade_target(&mut self, beat: &BeatClock, bar: f32) -> Option<f32> {
        let audio = smoothstep(0.004, 0.22, self.smoothed_level);
        if beat.opening_fade_bars > 0.0 {
            if bar >= beat.opening_fade_bars {
                self.opening_settled = true;
                return None;
            }
            let ramp = smoothstep(0.0, beat.opening_fade_bars, bar);
            return Some((ramp * 0.72 + audio * 0.28).clamp(0.0, 1.0));
        }
        let window = beat.next_section_bar.map_or(8.0, |n| n.clamp(2.0, 16.0));
        let window = beat.song_end_bar.map_or(window, |end| {
            window.min((end - beat.closing_fade_bars).min(end * 0.5).max(0.0))
        });
        if bar >= window || audio >= 0.98 {
            self.opening_settled = true;
            return None;
        }
        let min_open = smoothstep(0.0, window, bar);
        Some(audio.max(min_open))
    }
}
