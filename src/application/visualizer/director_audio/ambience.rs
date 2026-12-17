//! Stereo background evidence for complete recordings. Match tools/visualizer/ambience.py.
use super::super::director;
use super::SoundEvidence;
use super::spectrum::{SIZE, transform};
use std::collections::VecDeque;

const FRAMES: usize = 48;
const EDGES: [usize; 5] = [5000, 7500, 10500, 14000, 17500];
const BANDS: usize = EDGES.len() - 1;
const MIN_RISE_DB: f64 = 3.0;
const STRONG: f32 = 0.85;

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Default)]
struct Bin {
    mid: f64,
    side: f64,
    real: f64,
    imag: f64,
}

impl Bin {
    fn new(lr: f32, li: f32, rr: f32, ri: f32) -> Self {
        let (a, b, c, d) = (f64::from(lr), f64::from(li), f64::from(rr), f64::from(ri));
        Self {
            mid: ((a + c).powi(2) + (b + d).powi(2)) * 0.25,
            side: ((a - c).powi(2) + (b - d).powi(2)) * 0.25,
            real: a * c + b * d,
            imag: b * c - a * d,
        }
    }

    fn power(self) -> f64 {
        self.mid + self.side
    }
}

fn spectra(pcm: &[[f32; 2]], bins: std::ops::Range<usize>) -> Option<(Vec<Bin>, f64)> {
    let mut result = Vec::with_capacity(FRAMES * bins.len());
    let mut peak = 0.0_f64;
    let (mut mid, mut side) = (0.0, 0.0);
    for frame in 0..FRAMES {
        let start = frame * (pcm.len() - SIZE) / (FRAMES - 1);
        let channel = |ch: usize| {
            let input: [f32; SIZE] = std::array::from_fn(|i| pcm[start + i][ch]);
            transform(&input)
        };
        let (lr, li) = channel(0);
        let (rr, ri) = channel(1);
        for k in 0..=SIZE / 2 {
            let bin = Bin::new(lr[k], li[k], rr[k], ri[k]);
            peak = peak.max(bin.power());
            mid += bin.mid;
            side += bin.side;
            if bins.contains(&k) {
                result.push(bin);
            }
        }
    }
    (peak >= 1e-6 && (mid + side).is_finite() && mid.min(side) >= 1e-6 * (mid + side))
        .then_some((result, peak))
}

#[derive(Default, Clone, Copy)]
struct Stats {
    sum: f64,
    square: f64,
    count: usize,
}

impl Stats {
    fn add(&mut self, value: f64) {
        self.sum += value;
        self.square += value * value;
        self.count += 1;
    }

    fn mean(self) -> f64 {
        self.sum / self.count as f64
    }

    fn std(self) -> f64 {
        (self.square / self.count as f64 - self.mean().powi(2))
            .max(0.0)
            .sqrt()
    }
}

fn frame_values(row: &[Bin], previous: &[Bin], peak: f64) -> [f64; 9] {
    let db = |p: f64| 10.0 * (p / peak).max(1e-10).log10();
    let mut level = Stats::default();
    let mut side = Stats::default();
    let mut width = Stats::default();
    let (mut real, mut imag, mut power, mut change) = (0.0, 0.0, 0.0, 0.0);
    for (bin, prev) in row.iter().zip(previous) {
        let value = db(bin.power());
        level.add(value);
        side.add(db(bin.side));
        width.add(db(bin.side) - db(bin.mid));
        change += (value - db(prev.power())).abs();
        real += bin.real;
        imag += bin.imag;
        power += bin.power();
    }
    let count = row.len() as f64;
    let coherence = real.hypot(imag) / (power + count * peak * 1e-10);
    [
        level.mean(),
        level.std(),
        side.mean(),
        side.std(),
        coherence,
        width.std(),
        db(power / count) - level.mean(),
        change / count,
        width.mean(),
    ]
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Observation {
    distance: f64,
    coherence: f64,
    rise: f64,
    initial_coherence: f64,
}

fn summarize(bins: &[Bin], edges: [usize; 5], peak: f64) -> Observation {
    let stride = edges[BANDS] - edges[0];
    let mut summary = [Stats::default(); 10];
    let mut widths = Stats::default();
    let mut seconds = [[Stats::default(); 2]; 4];
    for bounds in edges.windows(2) {
        let lo = bounds[0] - edges[0];
        let hi = bounds[1] - edges[0];
        let mut band = [Stats::default(); 9];
        let row = |i: usize| &bins[i * stride + lo..i * stride + hi];
        for i in 0..FRAMES {
            let values = frame_values(row(i), row((i + FRAMES - 1) % FRAMES), peak);
            let second = &mut seconds[i / (FRAMES / 4)];
            second[0].add(values[2]);
            second[1].add(values[4]);
            for (stat, value) in band.iter_mut().zip(values) {
                stat.add(value);
            }
        }
        widths.add(band[8].mean());
        for (total, stat) in summary[..8].iter_mut().zip(band) {
            total.add(stat.mean());
        }
        summary[8].add(band[0].std());
        summary[9].add(band[2].std());
    }
    let mut features = [0.0; director::AMBIENCE_FEATURES];
    features[..10].copy_from_slice(&summary.map(Stats::mean));
    features[10] = summary[4].std();
    features[11] = widths.std();
    let quiet = seconds[..3]
        .iter()
        .min_by(|a, b| a[0].sum.total_cmp(&b[0].sum))
        .unwrap_or(&seconds[0]);
    Observation {
        distance: director::ambience_distance(features),
        coherence: features[4],
        rise: seconds[3][0].mean() - quiet[0].mean(),
        initial_coherence: quiet[1].mean(),
    }
}

pub(super) fn describe(samples: &[f32], rate: u32) -> Option<Observation> {
    if !matches!(rate, 44100 | 48000)
        || samples.len() != 8 * rate as usize
        || !samples.iter().all(|v| v.is_finite())
    {
        return None;
    }
    let edges = EDGES.map(|hz| (hz * SIZE).div_ceil(rate as usize));
    let (bins, peak) = spectra(samples.as_chunks::<2>().0, edges[0]..edges[BANDS])?;
    Some(summarize(&bins, edges, peak))
}

struct Pending<K> {
    key: K,
    sound: SoundEvidence,
    observation: Observation,
}

impl<K> Pending<K> {
    // A widening instrument can also raise the side level. Preserve a strong
    // music classification and any window where water is already dominant.
    fn possible_rise(&self) -> bool {
        self.observation.rise > MIN_RISE_DB
            && self.sound.events[1] < 0.5
            && self.sound.events.iter().sum::<f32>() >= 1.0 - STRONG
    }
}

// The strongest rise in the preceding eight seconds can be a slow fade.
// Confirm it on two adjacent windows before publishing the score. Only
// keep descriptors and evidence, never the source audio.
pub(super) struct Context<K>(VecDeque<Pending<K>>);

impl<K> Context<K> {
    pub(super) fn new() -> Self {
        Self(VecDeque::new())
    }

    fn confirm(&mut self) {
        let len = self.0.len();
        if len < 2 {
            return;
        }
        let a = &self.0[len - 2];
        let b = &self.0[len - 1];
        if a.sound.events[1] >= 0.5 || b.sound.events[1] >= 0.5 {
            return;
        }
        let distance = ((a.observation.distance + b.observation.distance) * 0.5).sqrt();
        let support = (1.0 / (1.0 + (6.0 * (distance - 2.0)).exp())) as f32;
        if support < STRONG {
            return;
        }
        let coherence = (a.observation.coherence + b.observation.coherence) * 0.5;
        let onset = self
            .0
            .iter_mut()
            .take(len - 1)
            .filter(|w| w.possible_rise() && w.observation.initial_coherence > coherence + 0.05)
            .max_by(|a, b| a.observation.rise.total_cmp(&b.observation.rise));
        if let Some(window) = onset {
            director::strengthen_nature(&mut window.sound, support);
        }
    }

    pub(super) fn push(
        &mut self,
        key: K,
        sound: SoundEvidence,
        observation: Option<Observation>,
        mut emit: impl FnMut(K, SoundEvidence),
    ) {
        // A strong water event breaks the sequence. Do not reinterpret it as forest.
        let Some(observation) = observation.filter(|_| sound.events[1] < STRONG) else {
            self.flush(&mut emit);
            emit(key, sound);
            return;
        };
        self.0.push_back(Pending {
            key,
            sound,
            observation,
        });
        self.confirm();
        while self
            .0
            .front()
            .is_some_and(|p| self.0.len() >= 4 || !p.possible_rise())
        {
            if let Some(oldest) = self.0.pop_front() {
                emit(oldest.key, oldest.sound);
            }
        }
    }

    pub(super) fn flush(&mut self, mut emit: impl FnMut(K, SoundEvidence)) {
        for p in self.0.drain(..) {
            emit(p.key, p.sound);
        }
    }
}
