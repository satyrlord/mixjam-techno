//! Background analyzer thread reading the flight source ring off the audio thread.

use super::{
    AnalysisHint, AnalyzerConfig, BandFeatures, SpectrumAnalyzer, analyze_hints,
    bands::{BandAnalyzer, FeatureTimeline},
    spectrum::{ACCUM_FFT_SIZE, LIVE_FFT_SIZE, sixth_octave_centers, smooth_psd_curve},
};
use crate::audio::flight::Flight;
use serde::{Deserialize, Serialize};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Sender},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

/// How often the worker reads the ring. The band features follow the sound
/// closely, so they are read more often than a snapshot is published.
const POLL_NORMAL: Duration = Duration::from_millis(8);
const POLL_REDUCED: Duration = Duration::from_millis(33);
/// The shortest time between two published snapshots.
const PUBLISH_NORMAL: Duration = Duration::from_millis(16);
const MAX_RING_READ_FRAMES: usize = 16_384;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OctaveBand {
    pub center_hz: f32,
    pub db: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VisualizerSnapshot {
    #[serde(skip)]
    pub snapshot_seq: u64,
    pub run: u32,
    pub frames_analyzed: u64,
    pub sample_rate: u32,
    pub frozen: bool,
    pub frequencies_hz: Vec<f32>,
    pub live_db: Vec<f32>,
    pub average_db: Vec<f32>,
    pub max_hold_db: Vec<f32>,
    pub bands_sixth_oct: Vec<OctaveBand>,
    pub max_hold_sixth_oct_db: Vec<f32>,
    pub fitted_slope_db_per_oct: f32,
    pub hints: Vec<AnalysisHint>,
    pub band_features: BandFeatures,
}

impl Default for VisualizerSnapshot {
    fn default() -> Self {
        let analyzer = SpectrumAnalyzer::new(48_000);
        let freqs = analyzer.display_frequencies().to_vec();
        let sixth = analyzer.sixth_octave_centers().to_vec();
        let bands_sixth_oct = sixth
            .iter()
            .map(|&center_hz| OctaveBand {
                center_hz,
                db: super::spectrum::FLOOR_DB,
            })
            .collect();
        let max_hold_sixth_oct_db = vec![super::spectrum::FLOOR_DB; sixth.len()];
        let n = freqs.len();
        Self {
            snapshot_seq: 0,
            run: 0,
            frames_analyzed: 0,
            sample_rate: 48_000,
            frozen: false,
            frequencies_hz: freqs,
            live_db: vec![super::spectrum::FLOOR_DB; n],
            average_db: vec![super::spectrum::FLOOR_DB; n],
            max_hold_db: vec![super::spectrum::FLOOR_DB; n],
            bands_sixth_oct,
            max_hold_sixth_oct_db,
            fitted_slope_db_per_oct: -4.5,
            hints: Vec::new(),
            band_features: BandFeatures::default(),
        }
    }
}

pub(crate) enum WorkerMessage {
    Transport {
        playing_mix: bool,
        master_run: u32,
        analysis_epoch: u32,
        flight: Option<Arc<Flight>>,
    },
    Config(AnalyzerConfig),
    Freeze(bool),
    ReducedRate(bool),
    Reset,
    Stop,
}

/// A stopped worker's analysis and its last snapshot. The next worker goes on
/// from them.
pub(crate) struct ParkedAnalyzer {
    state: Box<WorkerState>,
    snapshot: Arc<VisualizerSnapshot>,
}

/// Owns the background analysis thread and latest published snapshot.
pub(crate) struct AnalyzerWorker {
    tx: Sender<WorkerMessage>,
    latest: Arc<Mutex<Arc<VisualizerSnapshot>>>,
    timeline: Arc<Mutex<FeatureTimeline>>,
    stop: Arc<AtomicBool>,
    join: Option<JoinHandle<Box<WorkerState>>>,
}

impl AnalyzerWorker {
    /// Start a worker, from the analysis of an earlier one when given.
    pub(crate) fn start(
        config: AnalyzerConfig,
        parked: Option<ParkedAnalyzer>,
    ) -> Result<Self, String> {
        let (state, snapshot) = match parked {
            Some(parked) => (parked.state, parked.snapshot),
            None => (Box::new(WorkerState::new(config)), Arc::default()),
        };
        let (tx, rx) = mpsc::channel();
        let latest = Arc::new(Mutex::new(snapshot));
        let stop = Arc::new(AtomicBool::new(false));
        let timeline = Arc::clone(&state.timeline);
        let thread_latest = Arc::clone(&latest);
        let thread_stop = Arc::clone(&stop);
        let join = thread::Builder::new()
            .name("mixjam-visualizer-analyzer".into())
            .spawn(move || run_worker(rx, thread_latest, thread_stop, state))
            .map_err(|error| format!("Cannot start the visualizer analyzer thread: {error}"))?;
        let worker = Self {
            tx,
            latest,
            timeline,
            stop,
            join: Some(join),
        };
        worker.send(WorkerMessage::Config(config));
        Ok(worker)
    }

    pub(crate) fn latest_handle(&self) -> Arc<Mutex<Arc<VisualizerSnapshot>>> {
        Arc::clone(&self.latest)
    }

    /// The band features of the last second, stamped with their ring frames.
    pub(crate) fn timeline_handle(&self) -> Arc<Mutex<FeatureTimeline>> {
        Arc::clone(&self.timeline)
    }

    pub(crate) fn send(&self, msg: WorkerMessage) {
        let _ = self.tx.send(msg);
    }

    pub(crate) fn snapshot(&self) -> Arc<VisualizerSnapshot> {
        self.latest
            .lock()
            .map(|guard| Arc::clone(&guard))
            .unwrap_or_default()
    }

    /// Stop the thread and keep its analysis. `None` when the thread failed.
    pub(crate) fn park(mut self) -> Option<ParkedAnalyzer> {
        let mut state = self.join_thread()?;
        state.flight = None;
        state.playing_mix = false;
        state.reset_bands();
        Some(ParkedAnalyzer {
            state,
            snapshot: self.snapshot(),
        })
    }

    fn join_thread(&mut self) -> Option<Box<WorkerState>> {
        self.stop.store(true, Ordering::Release);
        let _ = self.tx.send(WorkerMessage::Stop);
        self.join.take()?.join().ok()
    }
}

impl Drop for AnalyzerWorker {
    fn drop(&mut self) {
        self.join_thread();
    }
}

/// What the worker does after a message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Step {
    Idle,
    Publish,
    Stop,
}

/// What new audio a look at the ring gave the analysis.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Heard {
    Nothing,
    /// The band features only, because the spectrum is frozen.
    Bands,
    Spectrum,
}

pub(super) struct WorkerState {
    config: AnalyzerConfig,
    analyzer: SpectrumAnalyzer,
    bands: BandAnalyzer,
    band_features: BandFeatures,
    playing_mix: bool,
    master_run: u32,
    analysis_epoch: u32,
    frozen: bool,
    /// A reset that came while the spectrum was frozen. Unfreeze does it.
    pending_reset: bool,
    flight: Option<Arc<Flight>>,
    last_pos: u64,
    ring_scratch: Vec<f32>,
    timeline: Arc<Mutex<FeatureTimeline>>,
    sixth_centers: Vec<f32>,
    reduced_rate: bool,
    snapshot_seq: u64,
}

impl WorkerState {
    pub(super) fn new(config: AnalyzerConfig) -> Self {
        Self {
            config,
            analyzer: SpectrumAnalyzer::new(48_000),
            bands: BandAnalyzer::new(48_000),
            band_features: BandFeatures::default(),
            playing_mix: false,
            master_run: 0,
            analysis_epoch: 0,
            frozen: false,
            pending_reset: false,
            flight: None,
            last_pos: 0,
            ring_scratch: Vec::with_capacity(MAX_RING_READ_FRAMES * 2),
            timeline: Arc::default(),
            sixth_centers: sixth_octave_centers(),
            reduced_rate: false,
            snapshot_seq: 0,
        }
    }

    /// Take the messages that wait, and tell whether they changed the snapshot.
    /// `None` stops the worker.
    fn take_messages(&mut self, rx: &mpsc::Receiver<WorkerMessage>) -> Option<bool> {
        let mut publish = false;
        while let Ok(msg) = rx.try_recv() {
            match self.handle_message(msg) {
                Step::Stop => return None,
                Step::Publish => publish = true,
                Step::Idle => {}
            }
        }
        Some(publish)
    }

    pub(super) fn handle_message(&mut self, msg: WorkerMessage) -> Step {
        match msg {
            WorkerMessage::Transport {
                playing_mix,
                master_run,
                analysis_epoch,
                flight,
            } => self.handle_transport(playing_mix, master_run, analysis_epoch, flight),
            WorkerMessage::Config(config) => self.handle_config(config),
            WorkerMessage::Freeze(frozen) => self.handle_freeze(frozen),
            WorkerMessage::ReducedRate(reduced) => {
                self.reduced_rate = reduced;
                Step::Idle
            }
            WorkerMessage::Reset => {
                self.pending_reset = false;
                self.analyzer.reset_accumulation();
                Step::Publish
            }
            WorkerMessage::Stop => Step::Stop,
        }
    }

    fn handle_config(&mut self, config: AnalyzerConfig) -> Step {
        if config == self.config {
            return Step::Idle;
        }
        let mode_changed = config.channel_mode != self.config.channel_mode;
        self.config = config;
        if mode_changed {
            self.reset_when_unfrozen();
        }
        Step::Publish
    }

    fn handle_freeze(&mut self, frozen: bool) -> Step {
        if frozen == self.frozen {
            return Step::Idle;
        }
        self.frozen = frozen;
        if !frozen && std::mem::take(&mut self.pending_reset) {
            self.analyzer.reset_accumulation();
        }
        Step::Publish
    }

    fn handle_transport(
        &mut self,
        playing_mix: bool,
        master_run: u32,
        analysis_epoch: u32,
        flight: Option<Arc<Flight>>,
    ) -> Step {
        if !self.same_flight(&flight) || (self.playing_mix && !playing_mix) {
            // What another ring holds, or what played before a pause, is not
            // part of the next run.
            self.last_pos = flight
                .as_ref()
                .map_or(0, |flight| flight.copy_source(0, &mut self.ring_scratch));
            self.reset_bands();
        }
        let epoch_changed = analysis_epoch != self.analysis_epoch;
        self.analysis_epoch = analysis_epoch;
        self.master_run = master_run;
        self.playing_mix = playing_mix;
        self.flight = flight;
        if epoch_changed && self.config.reset_on_play {
            self.reset_when_unfrozen();
            return Step::Publish;
        }
        Step::Idle
    }

    fn same_flight(&self, flight: &Option<Arc<Flight>>) -> bool {
        match (&self.flight, flight) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        }
    }

    fn reset_bands(&mut self) {
        self.bands.reset();
        self.band_features = BandFeatures::default();
        self.clear_timeline();
    }

    fn clear_timeline(&self) {
        if let Ok(mut timeline) = self.timeline.lock() {
            timeline.clear();
        }
    }

    /// Reset the accumulation, now or when Freeze ends.
    fn reset_when_unfrozen(&mut self) {
        self.pending_reset = self.frozen;
        if !self.frozen {
            self.analyzer.reset_accumulation();
        }
    }

    /// Analyze what the mixer wrote since the last look at its ring.
    pub(super) fn poll_audio(&mut self) -> Heard {
        let Some(flight) = &self.flight else {
            return Heard::Nothing;
        };
        if !self.playing_mix {
            self.last_pos = flight.copy_source(0, &mut self.ring_scratch);
            // Features from before a pause would stand for the sound after it.
            self.reset_bands();
            return Heard::Nothing;
        }
        let end = flight.copy_source(MAX_RING_READ_FRAMES, &mut self.ring_scratch);
        let advance = end.saturating_sub(self.last_pos) as usize;
        self.last_pos = end;
        let fresh = advance.min(self.ring_scratch.len());
        if fresh == 0 {
            return Heard::Nothing;
        }
        let tail = &self.ring_scratch[self.ring_scratch.len() - fresh..];
        let channels = usize::from(flight.channels.max(1));
        self.bands.set_sample_rate(flight.sample_rate);
        self.bands
            .push_interleaved(tail, channels, end / channels as u64);
        self.band_features = self.bands.latest().clone();
        if let Ok(mut timeline) = self.timeline.lock() {
            timeline.extend(self.bands.stamped(), flight.sample_rate);
        }
        if self.frozen {
            return Heard::Bands;
        }
        self.analyzer.set_sample_rate(flight.sample_rate);
        self.analyzer
            .push_interleaved(tail, channels, self.config.channel_mode);
        Heard::Spectrum
    }

    /// The held spectrum with the latest band features.
    pub(super) fn with_bands(&mut self, held: &VisualizerSnapshot) -> VisualizerSnapshot {
        self.snapshot_seq = self.snapshot_seq.wrapping_add(1);
        VisualizerSnapshot {
            snapshot_seq: self.snapshot_seq,
            band_features: self.band_features.clone(),
            ..held.clone()
        }
    }

    pub(super) fn build_snapshot(&mut self) -> VisualizerSnapshot {
        let freqs = self.analyzer.display_frequencies().to_vec();
        let octaves = self.config.smoothing.octaves();
        let tilt = self.config.tilt.db_per_oct();
        let live_power = self.analyzer.live_power_bins();
        let avg_power = self.analyzer.average_power_bins();
        let max_power = self.analyzer.max_hold_power_bins();
        let rate = self.analyzer.sample_rate();

        let live_db = self
            .analyzer
            .smooth_db_at(&live_power, LIVE_FFT_SIZE, &freqs, octaves, tilt);
        let average_db =
            self.analyzer
                .smooth_db_at(&avg_power, ACCUM_FFT_SIZE, &freqs, octaves, tilt);
        let max_hold_db =
            self.analyzer
                .smooth_db_at(max_power, ACCUM_FFT_SIZE, &freqs, octaves, tilt);

        let untitled_1_12 =
            smooth_psd_curve(&avg_power, rate, ACCUM_FFT_SIZE, &freqs, 1.0 / 12.0, 0.0);
        let trend_1_oct = smooth_psd_curve(&avg_power, rate, ACCUM_FFT_SIZE, &freqs, 1.0, 0.0);
        let peakiness = self.analyzer.sample_fraction_at(
            &self.analyzer.peakiness_bins(),
            ACCUM_FFT_SIZE,
            &freqs,
        );
        let intermittency = self.analyzer.sample_fraction_at(
            &self.analyzer.intermittency_bins(),
            ACCUM_FFT_SIZE,
            &freqs,
        );
        let (fitted_slope, hints) = analyze_hints(
            &freqs,
            &untitled_1_12,
            &trend_1_oct,
            &peakiness,
            &intermittency,
            self.config.reference_slope_db_per_oct,
        );

        let sixth_avg = smooth_psd_curve(
            &avg_power,
            rate,
            ACCUM_FFT_SIZE,
            &self.sixth_centers,
            1.0 / 6.0,
            0.0,
        );
        let max_hold_sixth_oct_db = smooth_psd_curve(
            max_power,
            rate,
            ACCUM_FFT_SIZE,
            &self.sixth_centers,
            1.0 / 6.0,
            0.0,
        );
        let bands_sixth_oct = self
            .sixth_centers
            .iter()
            .zip(sixth_avg)
            .map(|(&center_hz, db)| OctaveBand { center_hz, db })
            .collect();
        self.snapshot_seq = self.snapshot_seq.wrapping_add(1);

        VisualizerSnapshot {
            snapshot_seq: self.snapshot_seq,
            run: self.master_run,
            frames_analyzed: self.analyzer.frames_analyzed(),
            sample_rate: rate,
            frozen: self.frozen,
            frequencies_hz: freqs,
            live_db,
            average_db,
            max_hold_db,
            bands_sixth_oct,
            max_hold_sixth_oct_db,
            fitted_slope_db_per_oct: fitted_slope,
            hints,
            band_features: self.band_features.clone(),
        }
    }
    fn publish_due(
        &mut self,
        latest: &Mutex<Arc<VisualizerSnapshot>>,
        republish: bool,
        unpublished: &mut Heard,
        published: &mut Instant,
    ) {
        let due = published.elapsed() >= PUBLISH_NORMAL;
        if republish || (due && *unpublished == Heard::Spectrum) {
            publish_snapshot(latest, |_| self.build_snapshot());
        } else if due && *unpublished == Heard::Bands {
            publish_snapshot(latest, |held| self.with_bands(held));
        } else {
            return;
        }
        *unpublished = Heard::Nothing;
        *published = Instant::now();
    }

    fn poll_interval(&self) -> Duration {
        if self.reduced_rate {
            POLL_REDUCED
        } else {
            POLL_NORMAL
        }
    }
}

fn run_worker(
    rx: mpsc::Receiver<WorkerMessage>,
    latest: Arc<Mutex<Arc<VisualizerSnapshot>>>,
    stop: Arc<AtomicBool>,
    mut state: Box<WorkerState>,
) -> Box<WorkerState> {
    // What the ring gave since the last snapshot, and when that was.
    let mut unpublished = Heard::Nothing;
    let mut published = Instant::now();
    while !stop.load(Ordering::Acquire) {
        let Some(republish) = state.take_messages(&rx) else {
            break;
        };
        unpublished = unpublished.max(state.poll_audio());
        state.publish_due(&latest, republish, &mut unpublished, &mut published);
        thread::sleep(state.poll_interval());
    }
    state
}

/// Replace the published snapshot with the one that `next` makes of it.
fn publish_snapshot(
    latest: &Mutex<Arc<VisualizerSnapshot>>,
    next: impl FnOnce(&VisualizerSnapshot) -> VisualizerSnapshot,
) {
    let Ok(held) = latest.lock().map(|guard| Arc::clone(&guard)) else {
        return;
    };
    let snapshot = Arc::new(next(&held));
    if let Ok(mut guard) = latest.lock() {
        *guard = snapshot;
    }
}
