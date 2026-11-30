//! Band energy followers, level/punch dynamics, and 64-bin spectrum strip for Party shaders.

use super::spectrum::{
    ChannelMode, LIVE_FFT_SIZE, MIN_HZ, StftBuffers, downmix, smooth_psd_curve, spectral_flux,
};
use serde::{Deserialize, Serialize};

pub const PARTY_BINS: usize = 64;
const BASS_RANGE: (f32, f32) = (20.0, 150.0);
const LOW_MID_RANGE: (f32, f32) = (150.0, 600.0);
const HIGH_MID_RANGE: (f32, f32) = (600.0, 3000.0);
const TREBLE_RANGE: (f32, f32) = (3000.0, 16_000.0);
const HANN_ENBW: f64 = 1.5;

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
        }
    }
}

/// The band features of the mid signal. They follow the sound at all times:
/// the Analyzer's channel mode and Freeze do not change them.
pub(crate) struct BandAnalyzer {
    sample_rate: u32,
    stft: StftBuffers,
    previous_power: Vec<f64>,
    flux: f32,
    rms: f32,
    mono: Vec<f32>,
    tracker: BandTracker,
}

impl BandAnalyzer {
    pub(crate) fn new(sample_rate: u32) -> Self {
        Self {
            sample_rate: sample_rate.max(8000),
            stft: StftBuffers::new(LIVE_FFT_SIZE),
            previous_power: vec![0.0; LIVE_FFT_SIZE / 2 + 1],
            flux: 0.0,
            rms: 0.0,
            mono: Vec::new(),
            tracker: BandTracker::new(),
        }
    }

    pub(crate) fn set_sample_rate(&mut self, sample_rate: u32) {
        let rate = sample_rate.max(8000);
        if rate != self.sample_rate {
            self.sample_rate = rate;
            self.stft.reset();
            self.previous_power.fill(0.0);
        }
    }

    pub(crate) fn push_interleaved(&mut self, interleaved: &[f32], channels: usize) {
        downmix(interleaved, channels, ChannelMode::Mid, &mut self.mono);
        if self.mono.is_empty() {
            return;
        }
        let energy: f64 = self.mono.iter().map(|&s| f64::from(s).powi(2)).sum();
        self.rms = (energy / self.mono.len() as f64).sqrt() as f32;
        let (flux, previous) = (&mut self.flux, &mut self.previous_power);
        self.stft.push_and_run(&self.mono, |power| {
            *flux = spectral_flux(power, previous);
        });
    }

    /// The features `dt_sec` after the last ones.
    pub(crate) fn features(&mut self, dt_sec: f32) -> BandFeatures {
        self.tracker.update(
            self.stft.power(),
            self.sample_rate,
            self.flux,
            self.rms,
            dt_sec,
        )
    }
}

struct BandTracker {
    fast: [f32; 4],
    slow: [f32; 4],
    level: f32,
    spectrum_64: Vec<f32>,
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
            party_freqs,
        }
    }

    fn update(
        &mut self,
        instant_power: &[f64],
        sample_rate: u32,
        flux: f32,
        rms: f32,
        dt_sec: f32,
    ) -> BandFeatures {
        let bin_hz = sample_rate as f32 / LIVE_FFT_SIZE as f32;
        let instant = [
            band_level(instant_power, bin_hz, BASS_RANGE),
            band_level(instant_power, bin_hz, LOW_MID_RANGE),
            band_level(instant_power, bin_hz, HIGH_MID_RANGE),
            band_level(instant_power, bin_hz, TREBLE_RANGE),
        ];
        let punch = self.update_followers(instant, rms, dt_sec);
        self.update_spectrum_64(instant_power, sample_rate, dt_sec);
        BandFeatures {
            fast: self.fast,
            slow: self.slow,
            punch,
            level: self.level,
            flux: flux.clamp(0.0, 1.0),
            spectrum_64: self.spectrum_64.clone(),
        }
    }

    fn update_followers(&mut self, instant: [f32; 4], rms: f32, dt_sec: f32) -> [f32; 4] {
        let fast_release = 1.0 - (-dt_sec / 0.065).exp();
        let slow_alpha = 1.0 - (-dt_sec / 0.45).exp();
        let mut punch = [0.0_f32; 4];
        for (i, &val) in instant.iter().enumerate() {
            let a_fast = if val > self.fast[i] {
                0.88
            } else {
                fast_release
            };
            self.fast[i] += (val - self.fast[i]) * a_fast;
            self.slow[i] += (val - self.slow[i]) * slow_alpha;
            punch[i] = ((self.fast[i] - self.slow[i] * 0.72) * 2.6).clamp(0.0, 1.0);
        }
        let target_level = rms_to_normalized(rms);
        let a_lvl = if target_level > self.level {
            1.0 - (-dt_sec / 0.012).exp()
        } else {
            1.0 - (-dt_sec / 0.090).exp()
        };
        self.level += (target_level - self.level) * a_lvl;
        punch
    }

    fn update_spectrum_64(&mut self, instant_power: &[f64], sample_rate: u32, dt_sec: f32) {
        let tilted_db = smooth_psd_curve(
            instant_power,
            sample_rate,
            LIVE_FFT_SIZE,
            &self.party_freqs,
            1.0 / 6.0,
            4.5,
        );
        let release = 1.0 - (-dt_sec / 0.060).exp();
        for (dst, db) in self.spectrum_64.iter_mut().zip(tilted_db) {
            let target = ((db + 54.0) / 50.0).clamp(0.0, 1.0).powf(1.5);
            let alpha = if target > *dst { 0.90 } else { release };
            *dst += (target - *dst) * alpha;
        }
    }
}

fn rms_to_normalized(rms: f32) -> f32 {
    if !rms.is_finite() || rms <= 1e-6 {
        return 0.0;
    }
    let db = 20.0 * rms.log10();
    ((db + 48.0) / 44.0).clamp(0.0, 1.0).powf(1.5)
}

fn band_level(power: &[f64], bin_hz: f32, (lo_hz, hi_hz): (f32, f32)) -> f32 {
    let max_bin = power.len().saturating_sub(1);
    let lo = ((lo_hz / bin_hz).floor() as usize).clamp(1, max_bin);
    let hi = ((hi_hz / bin_hz).ceil() as usize).clamp(lo, max_bin);
    let total_power = power[lo..=hi].iter().sum::<f64>() / HANN_ENBW;
    if total_power <= 1e-12 {
        return 0.0;
    }
    let db = 10.0 * total_power.log10() as f32;
    ((db + 48.0) / 44.0).clamp(0.0, 1.0).powf(1.65)
}
