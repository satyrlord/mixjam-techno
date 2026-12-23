//! Headless live master spectrum analysis, spectral hints, beat clock, and
//! band energy features for the Visualizer.

mod bands;
mod beat;
mod clip_envelope;
mod hints;
mod spectrum;
mod worker;

/// Sound learned from a placed clip or four seconds of a recording.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SoundEvidence {
    /// Nature, water and urban probabilities. The remaining mass is music.
    pub events: [f32; 3],
    /// Relative evidence for rhythm, bass, sustained pads, leads and voices.
    pub music: [f32; 5],
}

pub(crate) use bands::{BandAnalyzer, FeatureTimeline};
pub use bands::{BandFeatures, PARTY_BINS, PLAYER_BINS};
pub use beat::BeatClock;
pub use clip_envelope::{
    ClipClock, ClipEnvelopeKey, WAVE_FLOOR, clip_fade_gain, clip_scaled_peak_range,
    clip_sound_span, clip_trim_edge, sound_family,
};
pub use hints::{
    AnalysisHint, BROAD_MIN_WIDTH_OCT, BROAD_THRESHOLD_DB, FIT_HIGH_HZ, FIT_LOW_HZ, HintKind,
    MAX_HINTS, NARROW_MAX_WIDTH_OCT, NARROW_PROMINENCE_DB, SPIKY_INTERMITTENCY_THRESHOLD,
    SPIKY_MIN_HZ, SPIKY_PEAKINESS_THRESHOLD, TILT_TOLERANCE_DB_PER_OCT, analyze_hints,
    fit_log_line,
};
pub use spectrum::{
    ACCUM_FFT_SIZE, AnalyzerConfig, ChannelMode, DISPLAY_BINS, DisplayTilt, FLOOR_DB,
    LIVE_FFT_SIZE, MAX_HZ, MIN_HZ, SpectrumAnalyzer, SpectrumSmoothing, display_frequencies,
    power_to_db, sixth_octave_centers, smooth_psd_curve, tilt_offset_db,
};
pub(crate) use worker::{AnalyzerWorker, ParkedAnalyzer, WorkerMessage};
pub use worker::{OctaveBand, VisualizerSnapshot};

#[cfg(test)]
mod tests;
