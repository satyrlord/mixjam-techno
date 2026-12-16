//! Band energy followers, level/punch dynamics, and the 64-bin spectrum strip
//! for the Party and Sample shaders.
//!
//! The four bands are time-domain filters, not FFT bins: a long FFT window
//! makes a kick reach the picture tens of milliseconds after it is heard.
//! The features are made every `BLOCK_FRAMES` frames and stamped with the
//! ring frame that ends their audio, so the Visualizer can show the ones
//! that the device plays when its frame is on screen.

use super::spectrum::{ChannelMode, MIN_HZ, StftBuffers, downmix, smooth_psd_curve, spectral_flux};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

pub const PARTY_BINS: usize = 64;
pub const PLAYER_BINS: usize = PARTY_BINS / 2;
const BASS_RANGE: (f64, f64) = (20.0, 150.0);
const LOW_MID_RANGE: (f64, f64) = (150.0, 600.0);
const HIGH_MID_RANGE: (f64, f64) = (600.0, 3000.0);
const TREBLE_RANGE: (f64, f64) = (3000.0, 16_000.0);
const RANGES: [(f64, f64); 4] = [BASS_RANGE, LOW_MID_RANGE, HIGH_MID_RANGE, TREBLE_RANGE];
/// How long each band's power is averaged, in seconds: long enough to hide
/// the ripple of its lowest tone, short enough to keep its attack.
const BAND_TAU: [f64; 4] = [0.010, 0.005, 0.003, 0.002];
/// How long the overall level's power is averaged.
const LEVEL_TAU: f64 = 0.010;
/// Frames between two sets of features: about 5 ms at 48 kHz.
pub(crate) const BLOCK_FRAMES: usize = 256;
/// The spectrum strip's FFT. It is shorter than the Analyzer's, so the strip
/// follows the sound closely.
const STRIP_FFT_SIZE: usize = 2048;
/// A shorter FFT puts more broadband power in each bin; this keeps the
/// strip's scale where the Analyzer's longer FFT had it.
const STRIP_DB_OFFSET: f32 = -3.0;
/// Q of the four sections of an eighth-order Butterworth filter: steep
/// enough that a tone lights one band, as the FFT bands before them did.
const BUTTERWORTH_Q: [f64; 4] = [
    2.562_915_447_741_505,
    0.899_976_223_136_415_6,
    0.601_344_886_935_045_3,
    0.509_795_579_104_159_2,
];
/// Features that the timeline keeps, in seconds.
const TIMELINE_SECONDS: f64 = 1.0;

/// Normalized band energy `[bass, low_mid, high_mid, treble]`, transient punch,
/// overall RMS level, spectral flux, and a 64-bin log-spaced normalized spectrum (`0.0..1.0`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BandFeatures {
    pub fast: [f32; 4],
    pub slow: [f32; 4],
    #[serde(default)]
    pub punch: [f32; 4],
    #[serde(default)]
    pub level: f32,
    pub flux: f32,
    pub spectrum_64: Vec<f32>,
    /// Live Player LEDs retain quiet levels below the shader threshold.
    #[serde(skip)]
    pub player_levels: [f32; PLAYER_BINS],
}

impl Default for BandFeatures {
    fn default() -> Self {
        Self {
            fast: [0.0; 4],
            slow: [0.0; 4],
            punch: [0.0; 4],
            level: 0.0,
            flux: 0.0,
            spectrum_64: vec![0.0; PARTY_BINS],
            player_levels: [0.0; PLAYER_BINS],
        }
    }
}

/// Recent band features, each with the ring frame that ends its audio.
#[derive(Debug, Default)]
pub struct FeatureTimeline {
    entries: VecDeque<(u64, BandFeatures)>,
}

impl FeatureTimeline {
    /// The features of the audio that ends at `frame`: the newest ones made
    /// at or before it. Past the newest, the newest; before the oldest, the
    /// oldest.
    pub fn at(&self, frame: u64) -> Option<&BandFeatures> {
        let after = self.entries.partition_point(|(end, _)| *end <= frame);
        self.entries
            .get(after.saturating_sub(1))
            .map(|(_, features)| features)
    }

    /// The ring frame of the newest features.
    pub fn newest_frame(&self) -> Option<u64> {
        self.entries.back().map(|(end, _)| *end)
    }

    pub(crate) fn extend(&mut self, stamped: &[(u64, BandFeatures)], sample_rate: u32) {
        // A ring that starts again (a new stream) starts the timeline again.
        if let (Some(newest), Some((first, _))) = (self.newest_frame(), stamped.first())
            && *first < newest
        {
            self.entries.clear();
        }
        self.entries.extend(stamped.iter().cloned());
        let keep = (TIMELINE_SECONDS * f64::from(sample_rate.max(8000))) as u64;
        let newest = self.newest_frame().unwrap_or(0);
        while self
            .entries
            .front()
            .is_some_and(|(end, _)| newest.saturating_sub(*end) > keep)
        {
            self.entries.pop_front();
        }
    }

    pub(crate) fn clear(&mut self) {
        self.entries.clear();
    }
}

/// One biquad section, transposed direct form II.
#[derive(Clone, Copy, Debug, Default)]
struct Biquad {
    b: [f64; 3],
    a: [f64; 2],
    z: [f64; 2],
}

impl Biquad {
    /// A low-pass (`high_pass` false) or high-pass section at `hz` with `q`.
    fn new(sample_rate: f64, hz: f64, q: f64, high_pass: bool) -> Self {
        let w0 = std::f64::consts::TAU * hz / sample_rate;
        let (sin, cos) = w0.sin_cos();
        let alpha = sin / (2.0 * q);
        let a0 = 1.0 + alpha;
        let b = if high_pass {
            [(1.0 + cos) / 2.0, -(1.0 + cos), (1.0 + cos) / 2.0]
        } else {
            [(1.0 - cos) / 2.0, 1.0 - cos, (1.0 - cos) / 2.0]
        };
        Self {
            b: b.map(|each| each / a0),
            a: [-2.0 * cos / a0, (1.0 - alpha) / a0],
            z: [0.0; 2],
        }
    }

    #[inline]
    fn run(&mut self, x: f64) -> f64 {
        let y = self.b[0] * x + self.z[0];
        self.z[0] = self.b[1] * x - self.a[0] * y + self.z[1];
        self.z[1] = self.b[2] * x - self.a[1] * y;
        y
    }
}

/// An eighth-order Butterworth band: four high-pass and four low-pass
/// sections, and the average of the band's power.
#[derive(Clone, Copy, Debug)]
struct BandFilter {
    sections: [Biquad; 8],
    smoothing: f64,
    mean_square: f64,
}

impl BandFilter {
    fn new(sample_rate: f64, (lo_hz, hi_hz): (f64, f64), tau: f64) -> Self {
        let hi_hz = hi_hz.min(sample_rate * 0.45);
        let lo_hz = lo_hz.min(hi_hz * 0.5);
        Self {
            sections: std::array::from_fn(|index| {
                let q = BUTTERWORTH_Q[index % 4];
                if index < 4 {
                    Biquad::new(sample_rate, lo_hz, q, true)
                } else {
                    Biquad::new(sample_rate, hi_hz, q, false)
                }
            }),
            smoothing: one_pole(1.0 / sample_rate, tau),
            mean_square: 0.0,
        }
    }

    #[inline]
    fn run(&mut self, x: f64) {
        let y = self
            .sections
            .iter_mut()
            .fold(x, |signal, section| section.run(signal));
        self.mean_square += (y * y - self.mean_square) * self.smoothing;
    }

    fn reset(&mut self) {
        for section in &mut self.sections {
            section.z = [0.0; 2];
        }
        self.mean_square = 0.0;
    }
}

/// The share of the way that a one-pole filter with time constant `tau`
/// moves towards its target in `dt`.
fn one_pole(dt: f64, tau: f64) -> f64 {
    1.0 - (-dt / tau).exp()
}

/// The band features of the mid signal. They follow the sound at all times:
/// the Analyzer's channel mode and Freeze do not change them.
pub(crate) struct BandAnalyzer {
    sample_rate: u32,
    filters: [BandFilter; 4],
    level_smoothing: f64,
    level_square: f64,
    in_block: usize,
    stft: StftBuffers,
    previous_power: Vec<f64>,
    flux: f32,
    mono: Vec<f32>,
    tracker: BandTracker,
    latest: BandFeatures,
    stamped: Vec<(u64, BandFeatures)>,
}

impl BandAnalyzer {
    pub(crate) fn new(sample_rate: u32) -> Self {
        let rate = sample_rate.max(1);
        Self {
            sample_rate: rate,
            filters: band_filters(rate),
            level_smoothing: one_pole(1.0 / f64::from(rate), LEVEL_TAU),
            level_square: 0.0,
            in_block: 0,
            stft: StftBuffers::new(STRIP_FFT_SIZE),
            previous_power: vec![0.0; STRIP_FFT_SIZE / 2 + 1],
            flux: 0.0,
            mono: Vec::new(),
            tracker: BandTracker::new(),
            latest: BandFeatures::default(),
            stamped: Vec::new(),
        }
    }

    pub(crate) fn set_sample_rate(&mut self, sample_rate: u32) {
        let rate = sample_rate.max(1);
        if rate != self.sample_rate {
            self.sample_rate = rate;
            self.filters = band_filters(rate);
            self.level_smoothing = one_pole(1.0 / f64::from(rate), LEVEL_TAU);
            self.in_block = 0;
            self.stft.reset();
            self.previous_power.fill(0.0);
        }
    }

    /// Clear filter, STFT, and follower history when playback stops or changes
    /// streams so pre-pause energy does not carry into the next run.
    pub(crate) fn reset(&mut self) {
        for filter in &mut self.filters {
            filter.reset();
        }
        self.level_square = 0.0;
        self.in_block = 0;
        self.stft.reset();
        self.previous_power.fill(0.0);
        self.flux = 0.0;
        self.tracker.reset();
        self.latest = BandFeatures::default();
        self.stamped.clear();
    }

    /// Analyze `interleaved`, whose last frame is ring frame `end_frame - 1`.
    /// The features of each block that it completes are in `stamped`.
    pub(crate) fn push_interleaved(
        &mut self,
        interleaved: &[f32],
        channels: usize,
        end_frame: u64,
    ) {
        self.stamped.clear();
        downmix(interleaved, channels, ChannelMode::Mid, &mut self.mono);
        let total = self.mono.len();
        let mut start = 0;
        while start < total {
            let take = (BLOCK_FRAMES - self.in_block).min(total - start);
            let chunk = start..start + take;
            self.run_filters(chunk.clone());
            self.run_strip(chunk);
            start += take;
            self.in_block += take;
            if self.in_block == BLOCK_FRAMES {
                self.in_block = 0;
                self.finish_block(end_frame.saturating_sub((total - start) as u64));
            }
        }
    }

    fn run_filters(&mut self, chunk: std::ops::Range<usize>) {
        for &sample in &self.mono[chunk] {
            let x = f64::from(sample);
            for filter in &mut self.filters {
                filter.run(x);
            }
            self.level_square += (x * x - self.level_square) * self.level_smoothing;
        }
    }

    fn run_strip(&mut self, chunk: std::ops::Range<usize>) {
        let Self {
            stft,
            previous_power,
            flux,
            mono,
            tracker,
            sample_rate,
            ..
        } = self;
        let hop_sec = (STRIP_FFT_SIZE / super::spectrum::HOP_DIVISOR) as f32 / *sample_rate as f32;
        stft.push_and_run(&mono[chunk], |power| {
            *flux = spectral_flux(power, previous_power);
            tracker.update_spectrum_64(power, *sample_rate, hop_sec);
        });
    }

    fn finish_block(&mut self, end_frame: u64) {
        let dt = BLOCK_FRAMES as f32 / self.sample_rate as f32;
        // A sine's mean square is half its peak power, which the FFT bands
        // that these replace measured: the same sound keeps its level.
        let instant = self
            .filters
            .map(|filter| power_to_level(2.0 * filter.mean_square));
        let rms = self.level_square.sqrt() as f32;
        self.latest = self.tracker.update(instant, self.flux, rms, dt);
        self.stamped.push((end_frame, self.latest.clone()));
    }

    /// The newest features.
    pub(crate) fn latest(&self) -> &BandFeatures {
        &self.latest
    }

    /// The features of the blocks that the last push completed, oldest first.
    pub(crate) fn stamped(&self) -> &[(u64, BandFeatures)] {
        &self.stamped
    }
}

fn band_filters(sample_rate: u32) -> [BandFilter; 4] {
    let rate = f64::from(sample_rate);
    std::array::from_fn(|band| BandFilter::new(rate, RANGES[band], BAND_TAU[band]))
}

struct BandTracker {
    fast: [f32; 4],
    slow: [f32; 4],
    level: f32,
    spectrum_64: Vec<f32>,
    player_levels: [f32; PLAYER_BINS],
    party_freqs: Vec<f32>,
}

impl BandTracker {
    fn new() -> Self {
        let ratio = (16_000.0_f64 / f64::from(MIN_HZ)).ln();
        let party_freqs = (0..PARTY_BINS)
            .map(|i| {
                let t = i as f64 / (PARTY_BINS - 1) as f64;
                (f64::from(MIN_HZ) * (ratio * t).exp()) as f32
            })
            .collect();
        Self {
            fast: [0.0; 4],
            slow: [0.0; 4],
            level: 0.0,
            spectrum_64: vec![0.0; PARTY_BINS],
            player_levels: [0.0; PLAYER_BINS],
            party_freqs,
        }
    }

    fn reset(&mut self) {
        self.fast = [0.0; 4];
        self.slow = [0.0; 4];
        self.level = 0.0;
        self.spectrum_64.fill(0.0);
        self.player_levels.fill(0.0);
    }

    fn update(&mut self, instant: [f32; 4], flux: f32, rms: f32, dt_sec: f32) -> BandFeatures {
        let punch = self.update_followers(instant, rms, dt_sec);
        BandFeatures {
            fast: self.fast,
            slow: self.slow,
            punch,
            level: self.level,
            flux: flux.clamp(0.0, 1.0),
            spectrum_64: self.spectrum_64.clone(),
            player_levels: self.player_levels,
        }
    }

    fn update_followers(&mut self, instant: [f32; 4], rms: f32, dt_sec: f32) -> [f32; 4] {
        let fast_attack = follow(dt_sec, 0.0075);
        let fast_release = follow(dt_sec, 0.065);
        let slow_alpha = follow(dt_sec, 0.45);
        let mut punch = [0.0_f32; 4];
        for (i, &val) in instant.iter().enumerate() {
            let a_fast = if val > self.fast[i] {
                fast_attack
            } else {
                fast_release
            };
            self.fast[i] += (val - self.fast[i]) * a_fast;
            self.slow[i] += (val - self.slow[i]) * slow_alpha;
            punch[i] = ((self.fast[i] - self.slow[i] * 0.72) * 2.6).clamp(0.0, 1.0);
        }
        let target_level = rms_to_normalized(rms);
        let a_lvl = if target_level > self.level {
            follow(dt_sec, 0.012)
        } else {
            follow(dt_sec, 0.090)
        };
        self.level += (target_level - self.level) * a_lvl;
        punch
    }

    fn update_spectrum_64(&mut self, instant_power: &[f64], sample_rate: u32, dt_sec: f32) {
        let tilted_db = smooth_psd_curve(
            instant_power,
            sample_rate,
            STRIP_FFT_SIZE,
            &self.party_freqs,
            1.0 / 6.0,
            4.5,
        );
        // Use the same FFT, before the Party curve suppresses quiet bins.
        // Reduce the display tilt to 2 dB/octave to retain the low end.
        let level = |index: usize| {
            let tilt = super::spectrum::tilt_offset_db(self.party_freqs[index], 2.5);
            ((tilted_db[index] + STRIP_DB_OFFSET - tilt + 90.0) / 75.0).clamp(0.0, 1.0)
        };
        self.player_levels = std::array::from_fn(|i| level(2 * i).max(level(2 * i + 1)));
        let attack = follow(dt_sec, 0.007);
        let release = follow(dt_sec, 0.060);
        for (dst, db) in self.spectrum_64.iter_mut().zip(tilted_db) {
            let target = ((db + STRIP_DB_OFFSET + 54.0) / 50.0)
                .clamp(0.0, 1.0)
                .powf(1.5);
            let alpha = if target > *dst { attack } else { release };
            *dst += (target - *dst) * alpha;
        }
    }
}

fn follow(dt_sec: f32, tau: f32) -> f32 {
    1.0 - (-dt_sec / tau).exp()
}

fn rms_to_normalized(rms: f32) -> f32 {
    if !rms.is_finite() || rms <= 1e-6 {
        return 0.0;
    }
    let db = 20.0 * rms.log10();
    ((db + 48.0) / 44.0).clamp(0.0, 1.0).powf(1.5)
}

/// A band's power on the `0..1` scale of the shaders.
fn power_to_level(power: f64) -> f32 {
    if !power.is_finite() || power <= 1e-12 {
        return 0.0;
    }
    let db = 10.0 * power.log10() as f32;
    ((db + 48.0) / 44.0).clamp(0.0, 1.0).powf(1.65)
}
