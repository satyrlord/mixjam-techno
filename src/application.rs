//! Headless application boundary. UI clients read immutable views and submit typed commands.
pub mod effects {
    pub use crate::effects::{
        DistortionShape, Echo, EffectPreset, EffectsState, Filter, FilterMode, MIN_ECHO_BEATS,
        Modulation, ModulationMode, Reverb, ReverbSpace, Robotize, RobotizeMode, TailMode,
        effect_presets, matching_effect_preset, sample_drive_curve, sample_filter_curve,
    };
}
pub use crate::{
    APP_VERSION, TEST_SUPPORT, agent, album_review, analysis,
    audio::Pcm,
    categories::categories,
    compat::rejected_import_path,
    downloads,
    effects::EffectsState,
    engine::{
        CLIP_SILENCE_DB, Clip, FILTER_RESONANCE, Fade, FadeCurve, Fades, GroupStatus, LaneGroup,
        LaneRole, MAX_CLIP_GAIN, MAX_LANE_GROUP_NAME, MAX_MIXER_GAIN_DB, MAX_PITCH_CENTS,
        MAX_SECTION_NAME, MAX_TICKS, MissingReference, MissingSample, OccupiedTracks, PITCH_RANGE,
        Project, SOURCE_BPM, SUPPORTED_BPMS, SampleConflict, Section, Silence, TEMPO_RANGE,
        TICKS_PER_BAR, TICKS_PER_BEAT, TRACK_COUNT, TRACK_MONO_BELOW, TRACK_WIDTH, Track, TrackMix,
        amplitude_to_db, check_pitch, clip_gain_db, clip_gain_from_db, clip_gain_max_db,
        db_to_amplitude, frames_per_tick_at, lane_groups_error, playback_bpm, tick_seconds,
    },
    library::{MAX_LIBRARY_FOLDERS, Sample},
    master::{
        EQ_BAND_MAX, EQ_FREQUENCIES, FxBusMeterReading, INPUT_PEAK_LAMP_DBFS, KNOB_MAX, Knob,
        KnobRange, LimiterStyle, MasterChain, MeterReading, OVER_DBTP, PedalKind,
        TrackMeterReading, VECTORSCOPE_POINTS, VU_REFERENCE_DBFS, presets, sample_master_eq_curve,
        sample_saturation_curve,
    },
    peaks::{PeakState, Peaks},
    products::{LibraryBinding, Product},
    project_io::same_recent_file,
    synth::{Step, StepSynthState, Trig, pattern_beside},
    video_export::{VideoAudioPlan, VideoEncoder, VideoExportConfig, VideoExportPrep},
};
/// The sample rate of the prepared mix and of export, in hertz.
pub const MIX_SAMPLE_RATE: u32 = crate::audio::Mix::SAMPLE_RATE;
/// The channel EQ of each track and its controls.
pub mod eq {
    pub use crate::eq::{ChannelEq, CutSlope, EqParam, sample_channel_eq_curve};
}
/// Validated application preferences, independent of the song model.
pub mod options {
    pub use crate::options::{
        AppOptions, DEFAULT_REPEAT_COOLDOWN_SECONDS, DriveOversampling, LaneHeight,
        MAX_REPEAT_COOLDOWN_SECONDS, MIN_REPEAT_COOLDOWN_SECONDS, MeterDisplayRate, Oversampling,
        PARTY_AUTO_ADVANCE_CHOICES, PARTY_VOYAGE_CHOICES, PartyCadence, PartyVoyage,
        PlaybackBufferTarget, REPEAT_COOLDOWN_STEP_SECONDS, SampleQuality, ScreenCorner,
        SongFolderMode, StartingModule, Theme, VISUALIZER_PRESETS, VisualizerFrameRate,
        VisualizerMode, VisualizerOptions, WorkspaceLayout,
    };
    /// The message when the active options changed after a draft was taken.
    pub const STALE_DRAFT: &str =
        "Options changed outside this window. Select Reload active options before Apply.";
}
/// The drive of each track and its controls.
pub mod drive {
    pub use crate::drive::{Drive, DriveParam, sample_drive_curve};
}
/// The compressor of each track and its controls.
pub mod compressor {
    pub use crate::compressor::{Compressor, CompressorParam};
}
/// The ducker of each track and its controls.
pub mod ducker {
    pub use crate::ducker::{Ducker, DuckerParam};
}
/// Track automation lanes and their values.
pub mod automation {
    pub use crate::automation::{
        Automation, FilterSlope, Lane, Point, REPEAT_STEPS, RETURN_CEILING, VOLUME_FLOOR_DB,
        filter_cutoff, moved_point, return_label, set_point, snap_return, value_at,
    };
}
/// The FX buses, their effects, and the controls of both.
pub mod fx {
    pub use crate::fx::{
        Aetherform, BUSES, DelayCharacter, DelayParam, DistortionParam, DistortionShape, Division,
        Echoform, Emberform, FxBus, FxBuses, Module, Range, ReverbCharacter, ReverbParam,
        ReverbProfile, SHIMMER_INTERVALS, SpaceModel, TimeMode, return_limiter_ceiling_dbfs,
    };
}
/// Step synth pattern edits and the board's undo, apart from the screen.
pub mod pattern {
    pub use crate::synth::{
        AMP_DECAY_MS_RANGE, BAR_STEPS, DEFAULT_FILTER_ENV_DECAY_MS, DEFAULT_PATTERN_SEED,
        FILTER_ENV_DECAY_MS_RANGE, FILTER_MOD_RANGE, FLAM_RANGE, LENGTH_RANGE, MICRO_TIMING_RANGE,
        NOTE_RANGE, OSC_OCTAVE_RANGE, OSC2_DETUNE_RANGE, OscWaveform, PROBABILITY_RANGE,
        ROLL_RANGE, START_MS_RANGE, STEPS, SourceMode, StepSynthPreset, VELOCITY_RANGE,
        drums::{DrumBus, DrumEdit, DrumKitKind, DrumState, DrumStep, DrumVoiceState, VoiceId},
        edit::{
            BARS, Lane, LaneTarget, Line, NoteEdit, ROOTS, Scale, bar_in_loop, bar_is_empty,
            clamp_length, clear_bar, clear_pattern, copy_bar, copy_target, covers, double_length,
            doubled_length, fill_bars, halved_length, in_selection, is_note, note_end, note_steps,
            pattern_is_empty, pitch_middle, randomise,
        },
        first_hit,
        history::PatternHistory,
        matching_step_synth_preset, next_pattern_seed,
        presets::{DrumPreset, PresetChange},
        step_synth_presets,
        transforms::{self, Transform, apply_drum_transform, apply_transform},
    };
}
use crate::{
    audio::{self, Player},
    engine::Editor,
    library::Library,
    master::MasterControl,
};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

#[cfg(test)]
mod boundary_tests;
mod edit;
mod files;
mod gesture;
mod groups;
mod library;
mod recent_files;
mod recording;
mod references;
mod render_worker;
mod settings;
mod sources;
#[cfg(test)]
mod tests;
mod transport;
mod visualizer;
mod wave_scan;
pub mod workspace;
pub use edit::{ClipSound, EditCommand, TrackSwitch};
pub use files::LoadingState;
use files::{Export, OpenJob};
use gesture::{GESTURE_GAP, Gesture};
pub use library::LibraryView;
use render_worker::RenderWorker;
use sources::StretchJob;
pub use sources::StretchSettings;
pub use visualizer::director as visualizer_director;
pub use visualizer::{
    DirectorAudio, LiveBeatClock, LiveTrackPeaks, SampleClipTag, SampleTrackMap,
    SceneBrightnessTier, SceneEnergyTier, SceneTagFile, SceneTagProfile, clean_sample_display_name,
    has_visualizer_asset, read_visualizer_asset, read_visualizer_scene_tags, sample_category_code,
};
use wave_scan::WaveScan;
pub use wave_scan::WaveScanStatus;

/// Read-only inputs for the native Semantic replay tests. Opening a fixture
/// must not change the user's recent songs or start the video encoder.
#[cfg(feature = "test-support")]
#[doc(hidden)]
pub mod replay_fixture {
    use super::*;

    #[expect(clippy::panic, reason = "test-support fixture")]
    pub fn file_hash(path: &Path) -> String {
        use sha2::{Digest, Sha256};
        let mut hash = Sha256::new();
        let mut file = std::fs::File::open(path)
            .unwrap_or_else(|e| panic!("Cannot open {}: {e}", path.display()));
        std::io::copy(&mut file, &mut hash)
            .unwrap_or_else(|e| panic!("Cannot read {}: {e}", path.display()));
        format!("{:x}", hash.finalize())
    }

    pub fn project(path: &Path) -> Result<(Arc<SampleTrackMap>, f64, f32), String> {
        let input = director_project(path, None, None)?;
        Ok((input.map, input.bpm, input.end))
    }

    pub struct DirectorProject {
        pub map: Arc<SampleTrackMap>,
        pub bpm: f64,
        pub end: f32,
        pub missing: usize,
        pub source_notices: usize,
        pub frames: Vec<analysis::BandFeatures>,
    }

    fn replay_library(path: &Path, provider: Option<&str>) -> Result<Library, String> {
        let mut library = Library::empty();
        for item in provider.unwrap_or_default().split(';') {
            let item = item.trim();
            if item.is_empty() {
                continue;
            }
            let (product, root) = match item.split_once('=') {
                Some((slug, root)) => (Product::parse(slug.trim())?, root.trim()),
                None => (crate::project_io::detect_product(path)?, item),
            };
            library.register(
                product,
                Path::new(root),
                &crate::project_io::reference_samples_root(),
            )?;
        }
        Ok(library)
    }

    pub fn director_project(
        path: &Path,
        provider: Option<&str>,
        render_fps: Option<u32>,
    ) -> Result<DirectorProject, String> {
        let library = replay_library(path, provider)?;
        let (project, library, _) = crate::project_io::open_song(path, &library)?;
        let end = project.end_tick() as f32 / TICKS_PER_BAR as f32;
        let bpm = project.bpm;
        let missing = project.missing_samples.len();
        let source_notices = project.source_notices.len();
        let frames = if let Some(fps) = render_fps {
            let mix = audio::prepare_project(&project, &library)?;
            let pcm = mix.to_pcm(&project.master, &project.fx)?;
            crate::video_export::analyze_pcm_frames(&pcm, fps)
        } else {
            Vec::new()
        };
        let mut session = Session::headless(Arc::new(library), project)?;
        Ok(DirectorProject {
            map: session.sample_track_map(),
            bpm,
            end,
            missing,
            source_notices,
            frames,
        })
    }

    pub struct DirectorRecording {
        pub map: Arc<SampleTrackMap>,
        pub frames: Vec<analysis::BandFeatures>,
        pub end: f32,
        pub missing: usize,
        pub source_notices: usize,
    }

    pub fn cue_map(start: u32, end: u32, events: [f32; 3]) -> Arc<SampleTrackMap> {
        cue_sequence(&[([start, end], events)])
    }

    pub fn cue_sequence(cues: &[([u32; 2], [f32; 3])]) -> Arc<SampleTrackMap> {
        let events = cues
            .iter()
            .map(|&(span, events)| {
                (
                    span,
                    analysis::SoundEvidence {
                        events,
                        ..Default::default()
                    },
                )
            })
            .collect();
        SampleTrackMap::recording(events)
    }

    fn referenced_recording(
        pcm: &Pcm,
        bpm: f64,
        song: &Path,
    ) -> Result<(Arc<SampleTrackMap>, usize, usize), String> {
        let (project, library, _) = crate::project_io::open_song(song, &Library::empty())?;
        if project.bpm != bpm {
            return Err("Use the project tempo for the recording replay.".into());
        }
        let missing = project.missing_samples.len();
        let notices = project.source_notices.len();
        let sections: Arc<[Section]> = project.sections.clone().into();
        let cancel = std::sync::atomic::AtomicBool::new(false);
        let events =
            DirectorAudio::recording_analysis(project, Arc::new(library))(pcm, bpm, &cancel)?;
        let mut map = SampleTrackMap::recording(events);
        Arc::make_mut(&mut map).sections = sections;
        Ok((map, missing, notices))
    }

    pub fn director_recording(
        path: &Path,
        bpm: f64,
        fps: u32,
        project_path: Option<&Path>,
    ) -> Result<DirectorRecording, String> {
        let pcm = audio::read_wav(path)?;
        let (map, missing, source_notices) = match project_path {
            Some(song) => referenced_recording(&pcm, bpm, song)?,
            None => {
                let cancel = std::sync::atomic::AtomicBool::new(false);
                let events = DirectorAudio::analyze_recording(&pcm, bpm, &cancel)?;
                (SampleTrackMap::recording(events), 0, 0)
            }
        };
        Ok(DirectorRecording {
            map,
            frames: crate::video_export::analyze_pcm_frames(&pcm, fps),
            end: (pcm.frames() as f64 / f64::from(pcm.sample_rate) * bpm / 240.0) as f32,
            missing,
            source_notices,
        })
    }

    pub fn wav(path: &Path, fps: u32) -> Result<(Vec<analysis::BandFeatures>, f64), String> {
        let pcm = audio::read_wav(path)?;
        let seconds = pcm.frames() as f64 / f64::from(pcm.sample_rate);
        Ok((crate::video_export::analyze_pcm_frames(&pcm, fps), seconds))
    }
}

#[derive(Clone, Copy)]
struct SongBeatBounds {
    song_end_bar: Option<f32>,
    opening_fade_bars: f32,
    closing_fade_bars: f32,
}

#[derive(Clone, Copy)]
struct SongBeatBoundsCache {
    token: (u64, u64),
    bounds: SongBeatBounds,
}

/// Owns project history, sources, audio transport, rendering, recording, and persistence.
/// No mutable project, catalog, device, or renderer is exposed to a frontend.
pub struct Session {
    window: workspace::WindowState,
    /// Includes import paths, which are never Save destinations.
    song_source: Option<PathBuf>,
    instance_id: u64,
    library: Arc<Library>,
    catalog_revision: u64,
    editor_load: Option<workspace::EditorLoad>,
    /// Cancelled resolvers can still be finishing a retained audio file.
    editor_workers: Vec<std::thread::JoinHandle<()>>,
    wave_scan: Option<WaveScan>,
    /// Keep a changed catalog pending until a replacement library is adopted.
    catalog_rescan_needed: bool,
    /// A deferred song, with the render revision and editor generation when queued.
    pending_open: Option<wave_scan::PendingOpen>,
    /// The deferred song, once opened, until a frontend reports it.
    opened_after_scan: Option<PathBuf>,
    /// A song currently reading from disk on a worker thread.
    open_job: Option<OpenJob>,
    /// A song opened asynchronously, until a frontend resets views and announces it.
    opened_song: Option<PathBuf>,
    /// `(path, revision)` while a freshly opened song prepares audio until playable.
    loading_audio_for: Option<(PathBuf, u64)>,
    /// A successful folder adoption, until the frontend resets its source selection.
    wave_folder_adopted: bool,
    export: Option<Export>,
    stretch_job: Option<StretchJob>,
    /// A request accepted while a discarded worker finishes.
    stretch_waiting: Option<(StretchSettings, Arc<Library>)>,
    stretch_result: Option<(StretchSettings, Result<Pcm, String>)>,
    /// Products whose provider replaces the same product found in a WAV folder.
    preferred_providers: Vec<Product>,
    /// Where the sample folder setting and scan cache live.
    settings_root: PathBuf,
    options: crate::options::AppOptions,
    options_revision: u64,
    options_error: Option<String>,
    options_invalid: bool,
    options_future: bool,
    /// Which workspace panels are open; saved in `layout.json`.
    layout: crate::options::WorkspaceLayout,
    /// The songs opened or saved most recently, newest first.
    recent_files: Vec<PathBuf>,
    /// Whether the settings folder is loaded. Headless sessions never write
    /// the layout or the recent files record.
    settings_loaded: bool,
    editor: Editor,
    player: Option<Player>,
    /// The prepared mix of the current revision. With audio output, each
    /// revision is prepared as it appears; otherwise when it is needed.
    render: Option<Arc<audio::Mix>>,
    render_dirty: bool,
    render_worker: RenderWorker,
    /// Waveform peaks of library sounds, filled by their own worker thread.
    peaks: std::cell::RefCell<crate::peaks::PeakStore>,
    revision: u64,
    /// Bounds passed to the live Visualizer, keyed by project revision and editor generation.
    beat_bounds_cache: Option<SongBeatBoundsCache>,
    requested_revision: Option<u64>,
    /// Whether each revision is prepared before Play asks for it.
    prepares_ahead: bool,
    /// A revision whose preparation failed, which waits for Play to try again.
    failed_revision: Option<u64>,
    wants_playback: bool,
    /// Keep a Player run outside the saved Editor loop through pause and seek.
    bypass_saved_loop: bool,
    /// Player played a song to its end; the window then opens the next one.
    song_ended: bool,
    /// Whether the window has shown that playback runs without an audio
    /// thread's priority. It says so once.
    priority_reported: bool,
    playback_frames_per_tick: f64,
    seek_pending: bool,
    previewing: bool,
    preview_revision: u64,
    #[cfg(any(test, feature = "test-support"))]
    fixture_preview: bool,
    cursor_tick: u32,
    file: Option<PathBuf>,
    unsaved: bool,
    notice: Option<(String, bool)>,
    record_track: usize,
    record_bpm: f64,
    recorder: Option<crate::recording::Recorder>,
    record_start_tick: u32,
    record_mix_started: bool,
    recorded_take: Option<Arc<Pcm>>,
    /// The control changed by the last edit, while later edits may continue it.
    gesture: Option<(Gesture, std::time::Instant)>,
    /// An arrangement point drag has an explicit lifetime, including pauses.
    automation_gesture: Option<(usize, crate::automation::Lane)>,
    /// The FX bus whose return lane a point drag edits, as one undo step.
    return_gesture: Option<usize>,
    /// The pause that ends a gesture: `GESTURE_GAP`, except in some tests.
    gesture_gap: std::time::Duration,
    /// The master pedalboard and FX bus settings that mix playback reads as it
    /// plays, with its Clear Tail requests and meter readings.
    master: Arc<MasterControl>,
    visualizer: visualizer::VisualizerSession,
}

impl Session {
    pub fn headless(library: Arc<Library>, project: Project) -> Result<Self, String> {
        static NEXT_SESSION_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        project.validate()?;
        let master = MasterControl::new(&project.master);
        master.set_returns(&project.fx);
        Ok(Self {
            window: Default::default(),
            song_source: None,
            instance_id: NEXT_SESSION_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            library,
            catalog_revision: 0,
            editor_load: None,
            editor_workers: Vec::new(),
            wave_scan: None,
            catalog_rescan_needed: false,
            pending_open: None,
            opened_after_scan: None,
            open_job: None,
            opened_song: None,
            loading_audio_for: None,
            wave_folder_adopted: false,
            export: None,
            stretch_job: None,
            stretch_waiting: None,
            stretch_result: None,
            preferred_providers: Vec::new(),
            settings_root: crate::project_io::data_root(),
            options: crate::options::AppOptions::default(),
            options_revision: 0,
            options_error: None,
            options_invalid: false,
            options_future: false,
            layout: crate::options::WorkspaceLayout::default(),
            recent_files: Vec::new(),
            settings_loaded: false,
            editor: Editor::new(project),
            player: None,
            render: None,
            render_dirty: true,
            render_worker: RenderWorker::new()?,
            peaks: Default::default(),
            revision: 0,
            beat_bounds_cache: None,
            requested_revision: None,
            prepares_ahead: false,
            failed_revision: None,
            wants_playback: false,
            bypass_saved_loop: false,
            song_ended: false,
            priority_reported: false,
            playback_frames_per_tick: 1.0,
            seek_pending: false,
            previewing: false,
            preview_revision: 0,
            #[cfg(any(test, feature = "test-support"))]
            fixture_preview: false,
            cursor_tick: 0,
            file: None,
            unsaved: false,
            notice: None,
            record_track: 0,
            record_bpm: crate::engine::SOURCE_BPM,
            recorder: None,
            record_start_tick: 0,
            record_mix_started: false,
            recorded_take: None,
            gesture: None,
            automation_gesture: None,
            return_gesture: None,
            gesture_gap: GESTURE_GAP,
            master,
            visualizer: visualizer::VisualizerSession::default(),
        })
    }
    pub fn new(library: Arc<Library>, project: Project) -> Result<Self, String> {
        let mut session = Self::headless(library, project)?;
        session.load_options();
        match Player::new_with_buffer(session.options.playback_buffer_target) {
            Ok(mut player) => {
                player.set_preview_gain(session.options.preview_gain());
                session.player = Some(player);
                session.prepares_ahead = true;
                session.prepare_ahead();
            }
            Err(error) => session.error(format!("Audio output is unavailable: {error}")),
        }
        Ok(session)
    }
    pub fn project(&self) -> &Project {
        self.editor.project()
    }
    /// Identify the project state for a deferred frontend action. Render-only
    /// and history-only changes both invalidate an earlier request.
    pub fn project_change_token(&self) -> (u64, u64) {
        (self.revision, self.editor.generation())
    }
    /// Distinguish separate `Session` instances whose revisions start at zero.
    pub fn instance_id(&self) -> u64 {
        self.instance_id
    }
    pub fn cursor_tick(&self) -> u32 {
        self.cursor_tick
    }
    pub fn wants_playback(&self) -> bool {
        self.wants_playback
    }
    /// Whether Player played a song to its end since the last call.
    pub fn take_song_end(&mut self) -> bool {
        std::mem::take(&mut self.song_ended)
    }
    #[cfg(any(test, feature = "test-support"))]
    #[doc(hidden)]
    pub fn end_song_fixture(&mut self) {
        self.song_ended = true;
    }
    pub fn is_recording(&self) -> bool {
        self.recorder.is_some()
    }
    pub fn has_recorded_take(&self) -> bool {
        self.recorded_take.is_some()
    }
    pub fn unsaved(&self) -> bool {
        self.unsaved
    }
    pub fn needs_save_confirmation(&self) -> bool {
        self.unsaved || self.recorded_take.is_some()
    }
    pub fn file(&self) -> Option<&Path> {
        self.file.as_deref()
    }

    pub fn take_notice(&mut self) -> Option<(String, bool)> {
        self.notice.take()
    }
    fn message(&mut self, text: impl Into<String>) {
        self.notice = Some((text.into(), false));
    }
    fn error(&mut self, text: impl Into<String>) {
        self.notice = Some((text.into(), true));
    }
    /// Start editing another project: a new history, and no gesture of the
    /// old project continues into it.
    fn replace_project(&mut self, project: Project) {
        self.editor = Editor::new(project);
        self.clear_editor_controls();
        self.reset_project_audio();
    }

    fn clear_editor_controls(&mut self) {
        self.bypass_saved_loop = false;
        self.gesture = None;
        self.automation_gesture = None;
        self.return_gesture = None;
        self.master.clear_fx_solos();
    }

    fn reset_project_audio(&mut self) {
        self.sync_master(true);
        self.revision = self.revision.wrapping_add(1);
        self.render = None;
        self.render_dirty = true;
        self.loading_audio_for = None;
    }
    fn changed(&mut self) {
        self.gesture = None;
        self.unsaved = true;
        self.render_dirty = true;
        self.revision = self.revision.wrapping_add(1);
        self.sync_master(true);
        if self.wants_playback {
            self.start_playback();
        } else {
            self.prepare_ahead();
        }
    }
    /// A change of the song's sections only. They do not change the sound, so
    /// the prepared mix and playback continue.
    fn sections_changed(&mut self) {
        self.gesture = None;
        self.unsaved = true;
    }
    /// A change of track faders, pans, polarity, or the master gain only.
    /// Playback reads the levels as it plays, so the prepared mix stays
    /// valid for it and glides to them. Export checks the mix's own levels.
    fn levels_changed(&mut self) {
        self.gesture = None;
        self.unsaved = true;
        self.master.set_levels(self.editor.project());
    }
    /// A change of the master pedalboard or the FX buses only. The prepared
    /// mix stays valid, and playback continues with the new settings.
    fn master_changed(&mut self) {
        self.gesture = None;
        self.unsaved = true;
        self.sync_master(false);
    }
    /// Give the live master the song's pedalboard and FX buses, and its
    /// levels when `levels` is set.
    fn sync_master(&self, levels: bool) {
        let project = self.editor.project();
        self.master.set(&project.master);
        self.master.set_returns(&project.fx);
        if levels {
            self.master.set_levels(project);
        }
    }
    fn report_priority_failure(&mut self) {
        if self.player.is_some()
            && !self.priority_reported
            && let Some(failure) = audio::priority_failure()
        {
            self.priority_reported = true;
            self.error(failure);
        }
    }
    fn sync_transport_after_poll(&mut self) {
        if self.wants_playback
            && !self.render_dirty
            && self.requested_revision.is_none()
            && !self.playing_mix()
        {
            self.wants_playback = false;
            self.bypass_saved_loop = false;
            if self.is_player_mode() {
                self.seek(0);
                self.song_ended = true;
            }
        }
        self.sync_cursor_tick();
    }
    /// Advances devices and the render queue. Returns a suggested polling delay in milliseconds.
    pub fn poll(&mut self) -> Option<u64> {
        self.poll_capture();
        self.poll_stretch();
        let scan_delay = min_delay(
            min_delay(self.poll_wave_scan(), self.poll_export()),
            self.poll_open_job(),
        );
        self.poll_render();
        let peaks_pending = self.peaks.get_mut().poll();
        self.prepare_ahead();
        self.sync_transport_after_poll();
        self.poll_recording();
        self.sync_visualizer_transport();
        self.report_priority_failure();
        let busy = self.render_worker.current_revision.is_some()
            || self.stretch_job.is_some()
            || self.open_job.is_some()
            || peaks_pending;
        let playing = self.playing_mix() || self.is_previewing();
        poll_delay_ms(
            busy,
            playing,
            self.is_recording(),
            self.player.is_some(),
            scan_delay,
        )
    }
}

fn min_delay(a: Option<u64>, b: Option<u64>) -> Option<u64> {
    a.into_iter().chain(b).min()
}

fn poll_delay_ms(
    busy: bool,
    playing: bool,
    recording: bool,
    has_player: bool,
    scan_delay: Option<u64>,
) -> Option<u64> {
    let delay = if busy {
        Some(20)
    } else if playing {
        Some(30)
    } else if recording {
        Some(40)
    } else if has_player {
        // Refresh capture context and report worker results even when
        // neither transport nor user input wakes the window.
        Some(250)
    } else {
        None
    };
    min_delay(delay, scan_delay)
}

fn duration_ticks(frames: u64, rate: u32, bpm: f64) -> u32 {
    (frames as f64 * bpm / rate as f64 / 240.0 * TICKS_PER_BAR as f64)
        .round()
        .max(1.0) as u32
}
