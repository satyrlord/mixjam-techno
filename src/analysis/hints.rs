//! Pure spectral advice hints generated from the accumulated average spectrum.
//! Hints are strictly read-only advice and never edit the project.

use super::spectrum::FLOOR_DB;
use serde::{Deserialize, Serialize};

pub const FIT_LOW_HZ: f32 = 40.0;
pub const FIT_HIGH_HZ: f32 = 16_000.0;
pub const TILT_TOLERANCE_DB_PER_OCT: f32 = 1.0;
pub const NARROW_PROMINENCE_DB: f32 = 4.0;
pub const NARROW_MAX_WIDTH_OCT: f32 = 1.0 / 3.0;
pub const SPIKY_PEAKINESS_THRESHOLD: f32 = 0.20;
pub const SPIKY_INTERMITTENCY_THRESHOLD: f32 = 0.08;
pub const SPIKY_MIN_HZ: f32 = 4000.0;
pub const BROAD_THRESHOLD_DB: f32 = 3.0;
pub const BROAD_MIN_WIDTH_OCT: f32 = 1.0;
pub const MAX_HINTS: usize = 5;
const ACTIVE_FLOOR_DB: f32 = FLOOR_DB + 20.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HintKind {
    Tilt,
    Resonance,
    Spiky,
    BroadBuildup,
}

impl HintKind {
    pub fn badge(self) -> &'static str {
        match self {
            Self::Tilt => "TILT",
            Self::Resonance => "RESONANCE",
            Self::Spiky => "SPIKY",
            Self::BroadBuildup => "BUILDUP",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AnalysisHint {
    pub kind: HintKind,
    pub freq_hz: f32,
    pub end_freq_hz: Option<f32>,
    pub severity_db: f32,
    pub short_label: String,
    pub message: String,
}

/// Fit `y = slope * log2(f / 1000) + intercept` by least squares over
/// `[FIT_LOW_HZ, FIT_HIGH_HZ]`. Returns `(slope_db_per_oct, intercept_at_1khz)`.
pub fn fit_log_line(freqs: &[f32], db: &[f32]) -> Option<(f32, f32)> {
    let (mut n, mut sx, mut sy, mut sxx, mut sxy) = (0.0_f64, 0.0, 0.0, 0.0, 0.0);
    for (&f, &y) in freqs.iter().zip(db.iter()) {
        if !(FIT_LOW_HZ..=FIT_HIGH_HZ).contains(&f) || !y.is_finite() || y <= ACTIVE_FLOOR_DB {
            continue;
        }
        let x = f64::from((f / 1000.0).log2());
        let y = f64::from(y);
        n += 1.0;
        sx += x;
        sy += y;
        sxx += x * x;
        sxy += x * y;
    }
    let denom = n * sxx - sx * sx;
    if n < 8.0 || denom.abs() < 1e-9 {
        return None;
    }
    let slope = (n * sxy - sx * sy) / denom;
    let intercept = (sy - slope * sx) / n;
    Some((slope as f32, intercept as f32))
}

/// Generate up to [`MAX_HINTS`] prioritized hints from the untilted
/// 1/12-octave average PSD, 1-octave trend PSD, peakiness, and intermittency.
pub fn analyze_hints(
    freqs: &[f32],
    avg_1_12_db: &[f32],
    trend_1_oct_db: &[f32],
    peakiness: &[f32],
    intermittency: &[f32],
    reference_slope_db_per_oct: f32,
) -> (f32, Vec<AnalysisHint>) {
    let Some((slope, intercept)) = fit_log_line(freqs, avg_1_12_db) else {
        return (reference_slope_db_per_oct, Vec::new());
    };
    let mut hints = Vec::new();
    collect_tilt_hint(slope, reference_slope_db_per_oct, &mut hints);
    let narrow_ranges = collect_narrow_hints(
        freqs,
        avg_1_12_db,
        trend_1_oct_db,
        peakiness,
        intermittency,
        &mut hints,
    );
    let broad = BroadFit {
        freqs,
        avg_db: avg_1_12_db,
        slope,
        intercept,
        narrow_ranges: &narrow_ranges,
    };
    broad.collect(&mut hints);
    hints.sort_by(|a, b| b.severity_db.total_cmp(&a.severity_db));
    hints.truncate(MAX_HINTS);
    (slope, hints)
}

fn collect_tilt_hint(slope: f32, reference_slope: f32, out: &mut Vec<AnalysisHint>) {
    let diff = slope - reference_slope;
    if diff.abs() <= TILT_TOLERANCE_DB_PER_OCT {
        return;
    }
    let dir = if diff > 0.0 { "brighter" } else { "darker" };
    let mag = diff.abs();
    out.push(AnalysisHint {
        kind: HintKind::Tilt,
        freq_hz: 1000.0,
        end_freq_hz: None,
        severity_db: mag * 2.0,
        short_label: format!("{:+.1} dB/oct", diff),
        message: format!(
            "Overall balance is {mag:.1} dB/oct {dir} than the reference. \
             Consider a broad Tilt EQ on the master."
        ),
    });
}

fn collect_narrow_hints(
    freqs: &[f32],
    avg_db: &[f32],
    trend_db: &[f32],
    peakiness: &[f32],
    intermittency: &[f32],
    out: &mut Vec<AnalysisHint>,
) -> Vec<(f32, f32)> {
    let mut narrow_ranges = Vec::new();
    let len = freqs.len();
    let mut i = 1;
    while i + 1 < len {
        let Some(excess) = is_narrow_peak(freqs, avg_db, trend_db, i) else {
            i += 1;
            continue;
        };
        let (lo_f, hi_f, width_oct) = peak_width_octaves(freqs, avg_db, trend_db, i);
        if width_oct < NARROW_MAX_WIDTH_OCT {
            let spiky = freqs[i] > SPIKY_MIN_HZ
                && peakiness[i] >= SPIKY_PEAKINESS_THRESHOLD
                && intermittency[i] >= SPIKY_INTERMITTENCY_THRESHOLD;
            out.push(build_narrow_hint(freqs[i], excess, spiky));
            narrow_ranges.push((lo_f, hi_f));
            while i + 1 < len && freqs[i] <= hi_f {
                i += 1;
            }
            continue;
        }
        i += 1;
    }
    narrow_ranges
}

fn is_narrow_peak(freqs: &[f32], avg_db: &[f32], trend_db: &[f32], i: usize) -> Option<f32> {
    let f = freqs[i];
    let excess = avg_db[i] - trend_db[i];
    let ok = excess >= NARROW_PROMINENCE_DB
        && (FIT_LOW_HZ..=FIT_HIGH_HZ).contains(&f)
        && avg_db[i] > ACTIVE_FLOOR_DB
        && excess >= (avg_db[i - 1] - trend_db[i - 1])
        && excess > (avg_db[i + 1] - trend_db[i + 1]);
    ok.then_some(excess)
}

fn peak_width_octaves(
    freqs: &[f32],
    avg_db: &[f32],
    trend_db: &[f32],
    idx: usize,
) -> (f32, f32, f32) {
    let half_prom = 0.5 * (avg_db[idx] - trend_db[idx]);
    let mut lo = idx;
    while lo > 0 && (avg_db[lo - 1] - trend_db[lo - 1]) >= half_prom {
        lo -= 1;
    }
    let mut hi = idx;
    while hi + 1 < freqs.len() && (avg_db[hi + 1] - trend_db[hi + 1]) >= half_prom {
        hi += 1;
    }
    let width = (freqs[hi] / freqs[lo].max(1.0)).log2().max(0.0);
    (freqs[lo], freqs[hi], width)
}

fn build_narrow_hint(freq_hz: f32, excess_db: f32, spiky: bool) -> AnalysisHint {
    let f_text = format_hz(freq_hz);
    if spiky {
        AnalysisHint {
            kind: HintKind::Spiky,
            freq_hz,
            end_freq_hz: None,
            severity_db: excess_db,
            short_label: format!("{f_text} spiky"),
            message: format!(
                "Spiky energy near {f_text}. Solo the hats and cymbals and \
                 lower the one that peaks (or soften it there)."
            ),
        }
    } else {
        AnalysisHint {
            kind: HintKind::Resonance,
            freq_hz,
            end_freq_hz: None,
            severity_db: excess_db,
            short_label: format!("{f_text} +{excess_db:.1} dB"),
            message: format!(
                "Resonance near {f_text} (+{excess_db:.1} dB). \
                 Consider a narrow cut or resonance suppression."
            ),
        }
    }
}

/// The average spectrum against its fitted line.
struct BroadFit<'a> {
    freqs: &'a [f32],
    avg_db: &'a [f32],
    slope: f32,
    intercept: f32,
    narrow_ranges: &'a [(f32, f32)],
}

impl BroadFit<'_> {
    fn excess_db(&self, index: usize) -> f32 {
        let line_y = self.slope * (self.freqs[index] / 1000.0).log2() + self.intercept;
        self.avg_db[index] - line_y
    }

    fn collect(&self, out: &mut Vec<AnalysisHint>) {
        let mut start: Option<usize> = None;
        for (i, (&f, &y)) in self.freqs.iter().zip(self.avg_db).enumerate() {
            let in_band = (FIT_LOW_HZ..=FIT_HIGH_HZ).contains(&f) && y > ACTIVE_FLOOR_DB;
            if in_band && self.excess_db(i) >= BROAD_THRESHOLD_DB {
                start.get_or_insert(i);
            } else if let Some(s) = start.take() {
                out.extend(self.hint(s, i - 1));
            }
        }
        if let Some(s) = start {
            out.extend(self.hint(s, self.freqs.len() - 1));
        }
    }

    /// The hint for the bins from `lo` to `hi`, if they are wide enough and
    /// no narrow hint covers them.
    fn hint(&self, lo: usize, hi: usize) -> Option<AnalysisHint> {
        let f_a = self.freqs[lo];
        let f_b = self.freqs[hi];
        let octaves = (f_b / f_a.max(1.0)).log2();
        let covered = self.narrow_ranges.iter().any(|&(n_lo, n_hi)| {
            n_lo >= f_a && n_hi <= f_b && (n_hi / n_lo).log2() >= 0.7 * octaves
        });
        if octaves < BROAD_MIN_WIDTH_OCT || covered {
            return None;
        }
        let mut max_excess = 0.0_f32;
        let mut center_hz = (f_a * f_b).sqrt();
        for i in lo..=hi {
            let excess = self.excess_db(i);
            if excess > max_excess {
                max_excess = excess;
                center_hz = self.freqs[i];
            }
        }
        let a_text = format_hz(f_a);
        let b_text = format_hz(f_b);
        Some(AnalysisHint {
            kind: HintKind::BroadBuildup,
            freq_hz: center_hz,
            end_freq_hz: Some(f_b),
            severity_db: max_excess,
            short_label: format!("{a_text}-{b_text}"),
            message: format!(
                "Buildup from {a_text} to {b_text}. Solo lanes in this range \
                 and lower the one that dominates."
            ),
        })
    }
}

fn format_hz(hz: f32) -> String {
    if hz >= 1000.0 {
        format!("{:.1} kHz", hz / 1000.0)
    } else {
        format!("{:.0} Hz", hz)
    }
}
