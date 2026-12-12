//! Stereo STFT spectrum processor, fractional-octave smoothing, and display
//! tilt.
//!
//! # Power convention
//!
//! Bin powers are normalized as **power spectral density (PSD)** relative to a
//! full-scale sinusoid (`0 dBFS` peak sine = `0 dB` in its peak bin):
//! - White noise has `0.0 dB/oct` PSD (`+3.01 dB/oct` per-octave band power).
//! - Pink noise has `-3.01 dB/oct` PSD (`0.0 dB/oct` per-octave band power).
//! - The default `-4.5 dB/oct` reference slope cancels the default `+4.5 dB/oct`
//!   display tilt around `1 kHz` into a flat horizontal curve.

use serde::{Deserialize, Serialize};

pub const LIVE_FFT_SIZE: usize = 4096;
pub const ACCUM_FFT_SIZE: usize = 8192;
pub const HOP_DIVISOR: usize = 4;
pub const MIN_HZ: f32 = 20.0;
pub const MAX_HZ: f32 = 20_000.0;
pub const DISPLAY_BINS: usize = 240;
pub const FLOOR_DB: f32 = -120.0;
pub const FLOOR_POWER: f64 = 1e-12;
const LIVE_RELEASE_DB_PER_SEC: f32 = 36.0;
const SPIKE_EXCESS_DB: f64 = 6.0;
const NOISE_GATE_POWER: f64 = 1e-8;
const TILT_PIVOT_HZ: f32 = 1000.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ChannelMode {
    #[default]
    Mid,
    Side,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SpectrumSmoothing {
    Third,
    #[default]
    Sixth,
    Twelfth,
}

impl SpectrumSmoothing {
    pub const ALL: [Self; 3] = [Self::Third, Self::Sixth, Self::Twelfth];

    pub fn octaves(self) -> f64 {
        match self {
            Self::Third => 1.0 / 3.0,
            Self::Sixth => 1.0 / 6.0,
            Self::Twelfth => 1.0 / 12.0,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Third => "1/3 oct",
            Self::Sixth => "1/6 oct",
            Self::Twelfth => "1/12 oct",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DisplayTilt {
    Zero,
    Three,
    #[default]
    FourPointFive,
}

impl DisplayTilt {
    pub const ALL: [Self; 3] = [Self::Zero, Self::Three, Self::FourPointFive];

    pub fn db_per_oct(self) -> f32 {
        match self {
            Self::Zero => 0.0,
            Self::Three => 3.0,
            Self::FourPointFive => 4.5,
        }
    }

    /// The tilt per octave. The toolbar key has no room for "per octave", so
    /// its tooltip says it.
    pub fn label(self) -> &'static str {
        match self {
            Self::Zero => "0 dB",
            Self::Three => "+3 dB",
            Self::FourPointFive => "+4.5 dB",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalyzerConfig {
    pub smoothing: SpectrumSmoothing,
    pub tilt: DisplayTilt,
    pub reference_slope_db_per_oct: f32,
    pub channel_mode: ChannelMode,
    pub reset_on_play: bool,
}

impl Default for AnalyzerConfig {
    fn default() -> Self {
        Self {
            smoothing: SpectrumSmoothing::Sixth,
            tilt: DisplayTilt::FourPointFive,
            reference_slope_db_per_oct: -4.5,
            channel_mode: ChannelMode::Mid,
            reset_on_play: true,
        }
    }
}

/// Convert linear PSD power to decibels clamped at [`FLOOR_DB`].
pub fn power_to_db(power: f64) -> f32 {
    if power <= FLOOR_POWER {
        FLOOR_DB
    } else {
        (10.0 * power.log10() as f32).max(FLOOR_DB)
    }
}

/// Convert display-tilted dB at `freq_hz` around 1 kHz.
pub fn tilt_offset_db(freq_hz: f32, tilt_db_per_oct: f32) -> f32 {
    if freq_hz <= 0.0 || tilt_db_per_oct == 0.0 {
        0.0
    } else {
        tilt_db_per_oct * (freq_hz / TILT_PIVOT_HZ).log2()
    }
}

/// Log-spaced display frequencies from 20 Hz to 20 kHz.
pub fn display_frequencies() -> Vec<f32> {
    let ratio = (MAX_HZ / MIN_HZ) as f64;
    (0..DISPLAY_BINS)
        .map(|i| {
            let frac = i as f64 / (DISPLAY_BINS - 1) as f64;
            (f64::from(MIN_HZ) * ratio.powf(frac)) as f32
        })
        .collect()
}

/// 1/6-octave ISO-like center frequencies from 20 Hz to 20 kHz.
pub fn sixth_octave_centers() -> Vec<f32> {
    (-33_i32..=25)
        .map(|k| (1000.0 * 2.0_f64.powf(f64::from(k) / 6.0)) as f32)
        .filter(|&hz| (MIN_HZ..=MAX_HZ).contains(&hz))
        .collect()
}

pub(super) struct StftBuffers {
    size: usize,
    hop: usize,
    window: Vec<f32>,
    twiddles: Vec<(f32, f32)>,
    real: Vec<f32>,
    imag: Vec<f32>,
    power: Vec<f64>,
    norm: f64,
    fifo: Vec<f32>,
}

impl StftBuffers {
    pub(super) fn new(size: usize) -> Self {
        let window = crate::fft::hann_window(size);
        let hann_sum: f64 = window.iter().map(|&w| f64::from(w)).sum();
        let norm = 4.0 / (hann_sum * hann_sum);
        Self {
            size,
            hop: size / HOP_DIVISOR,
            window,
            twiddles: crate::fft::twiddles(size),
            real: vec![0.0; size],
            imag: vec![0.0; size],
            power: vec![0.0; size / 2 + 1],
            norm,
            fifo: Vec::with_capacity(size * 2),
        }
    }

    pub(super) fn reset(&mut self) {
        self.fifo.clear();
        self.power.fill(0.0);
    }

    pub(super) fn push_and_run(&mut self, mono: &[f32], mut on_frame: impl FnMut(&[f64])) {
        self.fifo.extend_from_slice(mono);
        while self.fifo.len() >= self.size {
            self.run_head();
            on_frame(&self.power);
            self.fifo.drain(..self.hop);
        }
    }

    fn run_head(&mut self) {
        for n in 0..self.size {
            self.real[n] = self.fifo[n] * self.window[n];
            self.imag[n] = 0.0;
        }
        crate::fft::fft(&mut self.real, &mut self.imag, &self.twiddles);
        for (bin, out) in self.power.iter_mut().enumerate() {
            let re = f64::from(self.real[bin]);
            let im = f64::from(self.imag[bin]);
            *out = (re * re + im * im) * self.norm;
        }
    }
}

/// Stateful stereo STFT analyzer producing live, average, max-hold, and
/// peakiness spectra.
pub struct SpectrumAnalyzer {
    sample_rate: u32,
    live_stft: StftBuffers,
    accum_stft: StftBuffers,
    live_bin_db: Vec<f32>,
    /// The highest level that each live bin had. The live window is shorter
    /// than the accumulation window, so a short hit is higher here.
    live_hold_db: Vec<f32>,
    accum_sum_power: Vec<f64>,
    max_hold_power: Vec<f64>,
    spike_frames: Vec<u64>,
    burst_frames: Vec<u64>,
    frames_analyzed: u64,
    display_freqs: Vec<f32>,
    sixth_centers: Vec<f32>,
    scratch_mono: Vec<f32>,
}

impl SpectrumAnalyzer {
    pub fn new(sample_rate: u32) -> Self {
        let live_bins = LIVE_FFT_SIZE / 2 + 1;
        let accum_bins = ACCUM_FFT_SIZE / 2 + 1;
        Self {
            sample_rate: sample_rate.max(8000),
            live_stft: StftBuffers::new(LIVE_FFT_SIZE),
            accum_stft: StftBuffers::new(ACCUM_FFT_SIZE),
            live_bin_db: vec![FLOOR_DB; live_bins],
            live_hold_db: vec![FLOOR_DB; live_bins],
            accum_sum_power: vec![0.0; accum_bins],
            max_hold_power: vec![0.0; accum_bins],
            spike_frames: vec![0; accum_bins],
            burst_frames: vec![0; accum_bins],
            frames_analyzed: 0,
            display_freqs: display_frequencies(),
            sixth_centers: sixth_octave_centers(),
            scratch_mono: Vec::new(),
        }
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn frames_analyzed(&self) -> u64 {
        self.frames_analyzed
    }

    /// Start the measurement again. The live trace starts again too, or it
    /// would show sound that the new max hold does not hold.
    pub fn reset(&mut self) {
        self.live_bin_db.fill(FLOOR_DB);
        self.live_hold_db.fill(FLOOR_DB);
        self.live_stft.reset();
        self.accum_sum_power.fill(0.0);
        self.max_hold_power.fill(0.0);
        self.spike_frames.fill(0);
        self.burst_frames.fill(0);
        self.frames_analyzed = 0;
        self.accum_stft.reset();
    }

    pub fn set_sample_rate(&mut self, sample_rate: u32) {
        let rate = sample_rate.max(8000);
        if rate != self.sample_rate {
            self.sample_rate = rate;
            self.reset();
        }
    }

    /// Feed interleaved stereo (or mono) frames into the live and accumulation
    /// STFT pipelines.
    pub fn push_interleaved(&mut self, interleaved: &[f32], channels: usize, mode: ChannelMode) {
        downmix(interleaved, channels, mode, &mut self.scratch_mono);
        self.process_mono_slice();
    }

    fn process_mono_slice(&mut self) {
        let release_step =
            LIVE_RELEASE_DB_PER_SEC * (self.live_stft.hop as f32 / self.sample_rate as f32);
        let live_bin_db = &mut self.live_bin_db;
        let live_hold_db = &mut self.live_hold_db;
        self.live_stft.push_and_run(&self.scratch_mono, |power| {
            update_live_ballistics(power, live_bin_db, release_step);
            for (hold, &live) in live_hold_db.iter_mut().zip(&*live_bin_db) {
                *hold = hold.max(live);
            }
        });

        let accum_sum = &mut self.accum_sum_power;
        let max_hold = &mut self.max_hold_power;
        let spikes = &mut self.spike_frames;
        let bursts = &mut self.burst_frames;
        let analyzed = &mut self.frames_analyzed;
        let sample_rate = self.sample_rate;
        self.accum_stft.push_and_run(&self.scratch_mono, |power| {
            update_accumulation(
                power,
                sample_rate,
                accum_sum,
                max_hold,
                spikes,
                bursts,
                analyzed,
            );
        });
    }

    pub fn live_power_bins(&self) -> Vec<f64> {
        powers_of(&self.live_bin_db)
    }

    pub fn average_power_bins(&self) -> Vec<f64> {
        let denom = self.frames_analyzed.max(1) as f64;
        self.accum_sum_power.iter().map(|&s| s / denom).collect()
    }

    /// The smoothed max hold (in dB) at `freqs`. It holds the live trace and
    /// the accumulated frames, so neither the live nor the average curve with
    /// the same smoothing can go above it.
    pub fn max_hold_db_at(&self, freqs: &[f32], octaves: f64, tilt_db_per_oct: f32) -> Vec<f32> {
        let mut hold = self.smooth_db_at(
            &self.max_hold_power,
            ACCUM_FFT_SIZE,
            freqs,
            octaves,
            tilt_db_per_oct,
        );
        let live = self.smooth_db_at(
            &powers_of(&self.live_hold_db),
            LIVE_FFT_SIZE,
            freqs,
            octaves,
            tilt_db_per_oct,
        );
        for (hold, live) in hold.iter_mut().zip(live) {
            *hold = hold.max(live);
        }
        hold
    }

    pub fn peakiness_bins(&self) -> Vec<f32> {
        let denom = self.frames_analyzed.max(1) as f32;
        self.spike_frames
            .iter()
            .map(|&count| count as f32 / denom)
            .collect()
    }

    pub fn intermittency_bins(&self) -> Vec<f32> {
        let denom = self.frames_analyzed.max(1) as f32;
        self.burst_frames
            .iter()
            .map(|&count| count as f32 / denom)
            .collect()
    }

    pub fn display_frequencies(&self) -> &[f32] {
        &self.display_freqs
    }

    pub fn sixth_octave_centers(&self) -> &[f32] {
        &self.sixth_centers
    }

    /// Evaluate a smoothed PSD curve (in dB) at `freqs` from raw FFT bin powers.
    pub fn smooth_db_at(
        &self,
        bin_powers: &[f64],
        fft_size: usize,
        freqs: &[f32],
        octaves: f64,
        tilt_db_per_oct: f32,
    ) -> Vec<f32> {
        smooth_psd_curve(
            bin_powers,
            self.sample_rate,
            fft_size,
            freqs,
            octaves,
            tilt_db_per_oct,
        )
    }

    /// Sample scalar fraction (such as peakiness or intermittency) at `freqs`.
    pub fn sample_fraction_at(&self, values: &[f32], fft_size: usize, freqs: &[f32]) -> Vec<f32> {
        let bin_hz = f64::from(self.sample_rate) / fft_size as f64;
        let max_bin = values.len().saturating_sub(1);
        freqs
            .iter()
            .map(|&hz| {
                let half = 2.0_f64.powf(1.0 / 24.0);
                let lo = ((f64::from(hz) / half / bin_hz).floor() as usize).clamp(1, max_bin);
                let hi = ((f64::from(hz) * half / bin_hz).ceil() as usize).clamp(lo, max_bin);
                values[lo..=hi].iter().copied().fold(0.0_f32, f32::max)
            })
            .collect()
    }
}

/// The linear powers of levels in dB. The floor is silence.
fn powers_of(levels_db: &[f32]) -> Vec<f64> {
    levels_db
        .iter()
        .map(|&db| {
            if db <= FLOOR_DB {
                0.0
            } else {
                10.0_f64.powf(f64::from(db) / 10.0)
            }
        })
        .collect()
}

fn clean_sample(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}

/// The mid or side signal of `interleaved` frames. A mono stream is its own
/// mid.
pub(super) fn downmix(
    interleaved: &[f32],
    channels: usize,
    mode: ChannelMode,
    mono: &mut Vec<f32>,
) {
    mono.clear();
    mono.extend(interleaved.chunks_exact(channels.max(1)).map(|frame| {
        let left = clean_sample(frame[0]);
        let right = frame.get(1).map_or(left, |&sample| clean_sample(sample));
        match mode {
            ChannelMode::Mid => 0.5 * left + 0.5 * right,
            ChannelMode::Side => 0.5 * left - 0.5 * right,
        }
    }));
}

fn update_live_ballistics(power: &[f64], live_db: &mut [f32], release_step: f32) {
    for (live, &p) in live_db.iter_mut().zip(power) {
        let inst_db = power_to_db(p);
        *live = if inst_db >= *live {
            inst_db
        } else {
            (*live - release_step).max(inst_db)
        };
    }
}

/// How much louder `power` became than `previous`, as a share of its level.
pub(super) fn spectral_flux(power: &[f64], previous: &mut [f64]) -> f32 {
    let mut flux = 0.0_f64;
    let mut total = 0.0_f64;
    for (&p, before) in power.iter().zip(previous) {
        let magnitude = p.sqrt();
        flux += (magnitude - before.sqrt()).max(0.0);
        total += magnitude;
        *before = p;
    }
    if total > 1e-6 {
        (flux / total * 3.5).clamp(0.0, 1.0) as f32
    } else {
        0.0
    }
}

fn update_accumulation(
    power: &[f64],
    sample_rate: u32,
    accum_sum: &mut [f64],
    max_hold: &mut [f64],
    spikes: &mut [u64],
    bursts: &mut [u64],
    analyzed: &mut u64,
) {
    *analyzed += 1;
    let n = *analyzed as f64;
    let bin_hz = f64::from(sample_rate) / ACCUM_FFT_SIZE as f64;
    let prefix = build_prefix(power);
    let spike_ratio = 10.0_f64.powf(SPIKE_EXCESS_DB / 10.0);
    let burst_ratio = 10.0_f64.powf(4.5 / 10.0);
    let half_oct = 2.0_f64.powf(0.5);

    for (bin, &p) in power.iter().enumerate() {
        accum_sum[bin] += p;
        if p > max_hold[bin] {
            max_hold[bin] = p;
        }
        if bin == 0 || p < NOISE_GATE_POWER {
            continue;
        }
        let hz = bin as f64 * bin_hz;
        let neigh = window_mean(&prefix, hz / half_oct / bin_hz, hz * half_oct / bin_hz);
        if p > neigh * spike_ratio {
            spikes[bin] += 1;
        }
        let mean_so_far = accum_sum[bin] / n;
        if *analyzed >= 4 && p > mean_so_far * burst_ratio {
            bursts[bin] += 1;
        }
    }
}

fn build_prefix(power: &[f64]) -> Vec<f64> {
    let mut prefix = Vec::with_capacity(power.len() + 1);
    prefix.push(0.0);
    let mut acc = 0.0;
    for &p in power {
        acc += p;
        prefix.push(acc);
    }
    prefix
}

fn window_mean(prefix: &[f64], lo_bin: f64, hi_bin: f64) -> f64 {
    let max_bin = prefix.len().saturating_sub(2);
    if max_bin == 0 {
        return 0.0;
    }
    let lo = lo_bin.clamp(1.0, max_bin as f64);
    let hi = hi_bin.clamp(lo, max_bin as f64);
    if hi - lo <= 1.0 {
        let mid = 0.5 * (lo + hi);
        let i0 = (mid.floor() as usize).min(max_bin);
        let i1 = (i0 + 1).min(max_bin);
        let frac = mid - i0 as f64;
        let p0 = prefix[i0 + 1] - prefix[i0];
        let p1 = prefix[i1 + 1] - prefix[i1];
        return p0 * (1.0 - frac) + p1 * frac;
    }
    let i0 = (lo.ceil() as usize).min(max_bin);
    let i1 = (hi.floor() as usize).clamp(i0, max_bin);
    let count = (i1 + 1 - i0) as f64;
    (prefix[i1 + 1] - prefix[i0]) / count
}

/// Smooth raw FFT bin PSD `bin_powers` at `freqs` using `octaves` bandwidth
/// and `tilt_db_per_oct` around 1 kHz.
pub fn smooth_psd_curve(
    bin_powers: &[f64],
    sample_rate: u32,
    fft_size: usize,
    freqs: &[f32],
    octaves: f64,
    tilt_db_per_oct: f32,
) -> Vec<f32> {
    let bin_hz = f64::from(sample_rate.max(1)) / fft_size.max(2) as f64;
    let prefix = build_prefix(bin_powers);
    let half = 2.0_f64.powf(0.5 * octaves);
    freqs
        .iter()
        .map(|&hz| {
            let lo = f64::from(hz) / half / bin_hz;
            let hi = f64::from(hz) * half / bin_hz;
            let mean = window_mean(&prefix, lo, hi);
            power_to_db(mean) + tilt_offset_db(hz, tilt_db_per_oct)
        })
        .collect()
}
