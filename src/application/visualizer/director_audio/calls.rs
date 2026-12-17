//! Temporal evidence for bird and insect calls in a finished mix.
//! Keep feature order, units and frequency boundaries in sync with tools/visualizer/calls.py.
use super::super::director::CALL_FEATURES;
use super::spectrum::{SIZE, transform};

const FRAMES: usize = 160;
const EDGES: [usize; 5] = [1500, 3200, 5000, 7500, 10500];
const RADIUS: usize = 8;
const WIDTH: usize = 2 * RADIUS + 1;
const PER_BAND: usize = CALL_FEATURES / (EDGES.len() - 1);

pub(super) fn describe(mono: &[f32], rate: u32) -> Option<[f32; CALL_FEATURES]> {
    if !matches!(rate, 44100 | 48000) || mono.len() != 4 * rate as usize {
        return None;
    }
    let edges = EDGES.map(|hz| (hz * SIZE).div_ceil(rate as usize));
    let first = edges[0] - RADIUS;
    let stride = edges[4] + RADIUS - first;
    let power = spectrogram(mono, first, stride)?;
    let mut result = [0.0; CALL_FEATURES];
    let bands = result.as_chunks_mut::<PER_BAND>().0;
    for (slot, bounds) in bands.iter_mut().zip(edges.windows(2)) {
        let lo = bounds[0] - first - RADIUS;
        let hi = bounds[1] - first + RADIUS;
        let rows = power.chunks_exact(stride).map(|row| &row[lo..hi]);
        *slot = band(rows, hi - lo - 2 * RADIUS);
    }
    // Reject broadband noise. Require either a transient 18 dB peak or
    // a persistent line with 3 dB of mean positive contrast.
    bands
        .iter()
        .any(|band| band[6] >= 18.0 || band[8] >= 3.0)
        .then_some(result)
}

fn spectrogram(mono: &[f32], first: usize, stride: usize) -> Option<Vec<f32>> {
    if !mono.iter().all(|v| v.is_finite()) {
        return None;
    }
    let mut power = vec![0.0; FRAMES * stride];
    let mut peak = 0.0_f32;
    for (i, row) in power.chunks_exact_mut(stride).enumerate() {
        let start = i * (mono.len() - SIZE) / (FRAMES - 1);
        let (re, im) = transform(&mono[start..]);
        for k in 0..=SIZE / 2 {
            let value = re[k] * re[k] + im[k] * im[k];
            if !value.is_finite() {
                return None;
            }
            peak = peak.max(value);
            if (first..first + stride).contains(&k) {
                row[k - first] = value;
            }
        }
    }
    if peak < 1e-6 {
        return None;
    }
    for value in &mut power {
        *value = 10.0 * (*value / peak).max(1e-10).log10();
    }
    Some(power)
}

#[derive(Default, Clone, Copy)]
struct Stats {
    sum: f64,
    squares: f64,
    count: usize,
}

impl Stats {
    fn push(&mut self, value: f32) {
        let x = f64::from(value);
        self.sum += x;
        self.squares += x * x;
        self.count += 1;
    }

    fn mean(self) -> f32 {
        (self.sum / self.count as f64) as f32
    }

    fn std(self) -> f32 {
        let n = self.count as f64;
        (self.squares / n - (self.sum / n).powi(2)).max(0.0).sqrt() as f32
    }

    fn rms(self) -> f32 {
        (self.squares / self.count as f64).sqrt() as f32
    }
}

fn summary(values: impl Iterator<Item = f32>) -> [f32; 4] {
    let mut stats = Stats::default();
    let mut min = f32::INFINITY;
    let mut max = f32::NEG_INFINITY;
    for v in values {
        stats.push(v);
        min = min.min(v);
        max = max.max(v);
    }
    [stats.mean(), stats.std(), min, max]
}

#[derive(Clone, Copy, Default)]
struct Bin {
    level: Stats,
    contrast: Stats,
    change: Stats,
}

fn mean_change(values: &[f32], distance: usize) -> f32 {
    let later = &values[distance..];
    let sum: f64 = values
        .iter()
        .zip(later)
        .map(|(a, b)| f64::from((a - b).abs()))
        .sum();
    (sum / later.len() as f64) as f32
}

fn peak_motion(contrast: &[f32], bins: &mut [Bin]) -> (f32, f32) {
    // A held tone remains in one bin. A rising or falling call can move one bin.
    let width = bins.len();
    let mut held = Stats::default();
    let mut moved = Stats::default();
    for frame in contrast.windows(2 * width).step_by(width) {
        let (prev, next) = frame.split_at(width);
        let mut same = 0.0_f32;
        let mut shifted = 0.0_f32;
        for i in 0..width {
            bins[i].change.push((next[i] - prev[i]).abs());
            same = same.max(next[i].min(prev[i]));
            if i > 0 {
                shifted = shifted
                    .max(next[i].min(prev[i - 1]))
                    .max(next[i - 1].min(prev[i]));
            }
        }
        held.push(same);
        moved.push(shifted);
    }
    (held.mean(), moved.mean())
}

fn collect_frame(bins: &mut [Bin], row: &[f32], contrast: &mut Vec<f32>) -> f32 {
    let mut high = 0.0_f32;
    for (bin, window) in bins.iter_mut().zip(row.windows(WIDTH)) {
        let value = window[RADIUS];
        let local = window.iter().sum::<f32>() / WIDTH as f32;
        let relief = (value - local).clamp(0.0, 30.0);
        bin.level.push(value);
        bin.contrast.push(relief);
        contrast.push(relief);
        high = high.max(relief);
    }
    high
}

fn contrast_summary(bins: &[Bin]) -> [f32; 3] {
    [
        summary(bins.iter().map(|b| b.contrast.rms()))[1],
        summary(bins.iter().map(|b| b.contrast.mean()))[3],
        summary(bins.iter().map(|b| b.contrast.std()))[3],
    ]
}

fn band<'a>(rows: impl Iterator<Item = &'a [f32]>, width: usize) -> [f32; PER_BAND] {
    let mut bins = vec![Bin::default(); width];
    let mut contrast = Vec::with_capacity(FRAMES * width);
    let mut means = Vec::with_capacity(FRAMES);
    let mut peaks = Stats::default();
    let mut maxima = Vec::with_capacity(FRAMES);
    for row in rows {
        let high = collect_frame(&mut bins, row, &mut contrast);
        let [mean, _, _, top] = summary(row[RADIUS..RADIUS + width].iter().copied());
        means.push(mean);
        peaks.push(top);
        maxima.push(high);
    }
    let (held, drift) = peak_motion(&contrast, &mut bins);
    let [rms_spread, persistent, variable] = contrast_summary(&bins);
    let [mean, spread, ..] = summary(means.iter().copied());
    let [high, variation, _, maximum] = summary(maxima.into_iter());
    let [delta, _, _, largest_delta] = summary(bins.iter().map(|b| b.change.mean()));
    let [_, shape, _, loudest] = summary(bins.iter().map(|b| b.level.mean()));
    let [motion, scatter, quietest, _] = summary(bins.iter().map(|b| b.level.std()));
    let [_, spread_floor, _, floor] = summary(bins.iter().map(|b| b.level.mean() - b.level.std()));
    let fraction =
        |limit| contrast.iter().filter(|&&c| c > limit).count() as f32 / contrast.len() as f32;
    [
        mean,
        spread,
        peaks.mean(),
        peaks.std(),
        high,
        variation,
        maximum,
        rms_spread,
        persistent,
        variable,
        delta,
        largest_delta,
        held,
        drift,
        mean_change(&means, 1),
        shape,
        motion,
        mean_change(&contrast, 4 * width),
        mean_change(&contrast, 12 * width),
        fraction(12.0),
        fraction(18.0),
        floor,
        spread_floor,
        loudest,
        quietest,
        scatter,
    ]
}
