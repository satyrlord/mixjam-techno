//! Visualizer analyzer lifecycle and beat-clock queries on `Session`.

use super::Session;
use crate::analysis::{
    AnalyzerConfig, AnalyzerWorker, BandFeatures, BeatClock, FeatureTimeline, ParkedAnalyzer,
    VisualizerSnapshot, WorkerMessage,
};
use crate::audio::flight::Flight;
use crate::engine::{Section, TRACK_COUNT};
use crate::library::Library;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub mod director;
mod director_audio;
pub use director_audio::DirectorAudio;

const VISUALIZER_ASSET_FOLDER: &str = "visualizer";
const SCENE_TAGS_ASSET: &str = "scene-tags.json";

/// Energy tier of a Visualizer scene in `assets/visualizer/scene-tags.json`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SceneEnergyTier {
    Calm,
    Mid,
    Peak,
}

/// Visual brightness tier of a Visualizer scene.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SceneBrightnessTier {
    Dark,
    Bright,
}

/// Semantic tag profile of one landscape, abstract scene or tunnel.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct SceneTagProfile {
    pub tags: Vec<String>,
    pub energy: SceneEnergyTier,
    pub brightness: SceneBrightnessTier,
}

/// Parsed runtime `assets/visualizer/scene-tags.json` catalog.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct SceneTagFile {
    pub schema: u32,
    pub tags: HashMap<String, Vec<String>>,
    pub scenes: HashMap<String, SceneTagProfile>,
}

/// Read and validate `assets/visualizer/scene-tags.json` at run time.
pub fn read_visualizer_scene_tags() -> Result<SceneTagFile, String> {
    let bytes = read_visualizer_asset(SCENE_TAGS_ASSET)?;
    let parsed: SceneTagFile = serde_json::from_slice(&bytes)
        .map_err(|err| format!("Invalid {SCENE_TAGS_ASSET}: {err}"))?;
    if parsed.schema != 1 {
        return Err(format!(
            "Unsupported {SCENE_TAGS_ASSET} schema {}",
            parsed.schema
        ));
    }
    Ok(parsed)
}

fn valid_visualizer_asset_name(name: &str) -> Result<(), String> {
    if std::path::Path::new(name).file_name() != Some(std::ffi::OsStr::new(name))
        || name.contains(['/', '\\', ':'])
    {
        return Err(format!("Invalid visualizer asset name: {name}"));
    }
    Ok(())
}

/// Whether a runtime Visualizer scene asset exists beside the application or
/// in the user data folder.
pub fn has_visualizer_asset(name: &str) -> bool {
    valid_visualizer_asset_name(name).is_ok()
        && crate::runtime_data::find_file(VISUALIZER_ASSET_FOLDER, name).is_some()
}

/// Read a runtime Visualizer scene asset from `assets/visualizer/<name>`.
pub fn read_visualizer_asset(name: &str) -> Result<Vec<u8>, String> {
    valid_visualizer_asset_name(name)?;
    let path = crate::runtime_data::find_file(VISUALIZER_ASSET_FOLDER, name).ok_or_else(|| {
        format!(
            "Missing visualizer asset assets/{VISUALIZER_ASSET_FOLDER}/{name}. \
             Download the Visualizer backdrop pack to enable landscape scenes."
        )
    })?;
    std::fs::read(&path)
        .map_err(|error| format!("Cannot read visualizer asset {}: {error}", path.display()))
}

/// The Visualizer's side of a session.
#[derive(Default)]
pub(super) struct VisualizerSession {
    worker: Option<AnalyzerWorker>,
    /// The analysis of a closed window, for when it opens again.
    parked: Option<ParkedAnalyzer>,
    config: AnalyzerConfig,
    frozen: bool,
    snapshot: Arc<VisualizerSnapshot>,
    last_master_run: u32,
    analysis_epoch: u32,
    /// The next playback run is a seek, which keeps the accumulation.
    pub(super) preserve_run: bool,
    last_sent_transport: Option<(bool, u32, u32, Option<usize>)>,
    sections: Arc<[Section]>,
    track_map: Option<CachedTrackMap>,
}

/// A clip map, and the song revision and library that it was made from.
struct CachedTrackMap {
    revision: u64,
    library: Arc<Library>,
    channels: Vec<[bool; 2]>,
    map: Arc<SampleTrackMap>,
}

/// Live lock-free clock for reading playback beat/bar position from the Visualizer viewport.
#[derive(Clone)]
pub struct LiveBeatClock {
    playback: Option<crate::audio::PlaybackClock>,
    fallback_tick: u32,
    frames_per_tick: f64,
    bpm: f64,
    sections: Arc<[Section]>,
    song_end_bar: Option<f32>,
    opening_fade_bars: f32,
    closing_fade_bars: f32,
    /// The device's clock, which places the sound in the device's queue.
    flight: Option<Arc<Flight>>,
    /// The analyzer's features, stamped with the ring frames of their sound.
    timeline: Option<Arc<Mutex<FeatureTimeline>>>,
}

/// The song where the device plays it at a moment, and its sound there.
#[derive(Clone, Debug)]
pub struct HeardMoment {
    pub beat: BeatClock,
    /// The band features of the sound at that moment, if the analyzer has
    /// them.
    pub bands: Option<BandFeatures>,
}

impl LiveBeatClock {
    pub fn is_playing(&self) -> bool {
        self.playback
            .as_ref()
            .is_some_and(crate::audio::PlaybackClock::is_playing)
    }

    pub fn now(&self) -> BeatClock {
        let tick = self
            .playback
            .as_ref()
            .and_then(crate::audio::PlaybackClock::position_frames)
            .filter(|_| self.frames_per_tick > 0.0)
            .map_or(self.fallback_tick, |frame| {
                (frame as f64 / self.frames_per_tick) as u32
            });
        BeatClock::from_tick(tick, self.bpm, &self.sections).with_song_bounds(
            self.song_end_bar,
            self.opening_fade_bars,
            self.closing_fade_bars,
        )
    }

    /// The song as the device plays it `lead` from now: the frame that is
    /// on screen then shows the sound that is heard then. Without the
    /// device's clock, the song is where the mixer is.
    pub fn heard(&self, lead: Duration) -> HeardMoment {
        let now = Instant::now();
        let (song_frame, ring_frame) = self.heard_frames(now, lead);
        let song_frame = song_frame.or_else(|| {
            self.playback
                .as_ref()
                .and_then(crate::audio::PlaybackClock::position_frames)
        });
        let beat = match song_frame.filter(|_| self.frames_per_tick > 0.0) {
            Some(frame) => BeatClock::from_ticks(
                frame as f64 / self.frames_per_tick,
                self.bpm,
                &self.sections,
            ),
            None => BeatClock::from_tick(self.fallback_tick, self.bpm, &self.sections),
        }
        .with_song_bounds(
            self.song_end_bar,
            self.opening_fade_bars,
            self.closing_fade_bars,
        );
        let bands = ring_frame.and_then(|frame| {
            let timeline = self.timeline.as_ref()?.lock().ok()?;
            timeline.at(frame).cloned()
        });
        HeardMoment { beat, bands }
    }

    /// The song frame and the ring frame that the device plays `lead` after
    /// `now`. The mixer's position and the device's stamp are read again
    /// when a callback ran between them.
    fn heard_frames(&self, now: Instant, lead: Duration) -> (Option<u64>, Option<u64>) {
        let Some(flight) = &self.flight else {
            return (None, None);
        };
        let device_rate = flight.sample_rate.max(1);
        let mut time = flight.device_time();
        for _ in 0..4 {
            let Some(stamp) = time else {
                return (None, None);
            };
            let offset = stamp.heard_offset(now, lead, device_rate);
            // The mixer counts the song's frames, which the device plays at
            // its own rate.
            let song_offset =
                offset * i64::from(crate::audio::Mix::SAMPLE_RATE) / i64::from(device_rate);
            let song = self
                .playback
                .as_ref()
                .and_then(|playback| playback.position_frames_at(song_offset));
            let again = flight.device_time();
            if again.is_some_and(|again| again.frames == stamp.frames) {
                let ring = stamp.frames.saturating_add_signed(offset);
                return (song, Some(ring));
            }
            time = again;
        }
        (None, None)
    }
}

/// Live lock-free handle for reading per-track audio output peaks from Sample mode.
#[derive(Clone)]
pub struct LiveTrackPeaks {
    master: Arc<crate::master::MasterControl>,
}

impl LiveTrackPeaks {
    pub fn peaks(&self) -> [f32; TRACK_COUNT] {
        self.master.track_peaks()
    }
}

/// Metadata for one placed clip used by Sample labels and Semantic matching.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SampleClipTag {
    pub sample_id: u32,
    pub start_tick: u32,
    pub end_tick: u32,
    pub name: String,
    pub group: String,
    pub pack: String,
    pub category: [char; 2],
}

/// Pre-resolved per-track clip layout, Mute/Solo audibility, and song sections.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SampleTrackMap {
    pub title: String,
    pub tracks: Vec<Vec<SampleClipTag>>,
    pub audible: Vec<bool>,
    pub sections: Arc<[Section]>,
    pub audio: DirectorAudio,
}

impl Default for SampleTrackMap {
    fn default() -> Self {
        Self {
            title: String::new(),
            tracks: Vec::new(),
            audible: Vec::new(),
            sections: Arc::from([]),
            audio: DirectorAudio::default(),
        }
    }
}

impl SampleTrackMap {
    pub fn at(&self, track: usize, tick: u32) -> Option<&SampleClipTag> {
        if !self.audible.get(track).copied().unwrap_or(false) {
            return None;
        }
        self.tracks
            .get(track)?
            .iter()
            .rev()
            .find(|clip| clip.start_tick <= tick && tick < clip.end_tick)
    }
}

/// Strip a trailing `.wav` extension while preserving readable casing.
pub fn clean_sample_display_name(name: &str) -> String {
    let trimmed = name.trim();
    if let Some((stem, ext)) = trimmed.rsplit_once('.')
        && ext.eq_ignore_ascii_case("wav")
        && !stem.trim().is_empty()
    {
        stem.trim_end().to_owned()
    } else {
        trimmed.to_owned()
    }
}

/// Extract informative parent/grandparent pack folder names from a WAV path.
fn sample_pack_hint(path: Option<&std::path::Path>) -> String {
    let Some(parent) = path.and_then(std::path::Path::parent) else {
        return String::new();
    };
    let mut parts = Vec::with_capacity(2);
    for dir in [Some(parent), parent.parent()].into_iter().flatten() {
        let Some(name) = dir.file_name().and_then(std::ffi::OsStr::to_str) else {
            continue;
        };
        let lower = name.to_ascii_lowercase();
        if matches!(
            lower.as_str(),
            "imported-audio" | "samples" | "_samples" | "wav" | "mixjam techno" | "local"
        ) {
            continue;
        }
        parts.push(name);
    }
    parts.join(" ")
}

/// The two-letter Visualizer badge of a sound, from the categories data
/// (`assets/categories`).
pub fn sample_category_code(group_name: &str, sample_name: &str) -> [char; 2] {
    crate::categories::categories()
        .badges
        .badge(group_name, sample_name)
}

impl Session {
    fn project_beat_bounds(project: &crate::engine::Project) -> super::SongBeatBounds {
        super::SongBeatBounds {
            song_end_bar: (!project.clips.is_empty())
                .then(|| project.end_tick() as f32 / crate::engine::TICKS_PER_BAR as f32),
            opening_fade_bars: project.opening_fade_bars(),
            closing_fade_bars: project.closing_fade_bars(),
        }
    }

    fn song_beat_bounds(&mut self) -> super::SongBeatBounds {
        let token = self.project_change_token();
        if let Some(cache) = self.beat_bounds_cache
            && cache.token == token
        {
            return cache.bounds;
        }
        let bounds = Self::project_beat_bounds(self.project());
        self.beat_bounds_cache = Some(super::SongBeatBoundsCache { token, bounds });
        bounds
    }

    /// Start the background spectrum analyzer worker if it is not running.
    /// It goes on from the analysis of a window that closed before.
    pub fn open_visualizer(&mut self) -> Result<(), String> {
        if self.visualizer.worker.is_some() {
            return Ok(());
        }
        let worker = AnalyzerWorker::start(self.visualizer.config, self.visualizer.parked.take())?;
        worker.send(WorkerMessage::ReducedRate(
            self.options.meter_display_rate == crate::options::MeterDisplayRate::Reduced,
        ));
        worker.send(WorkerMessage::Freeze(self.visualizer.frozen));
        self.visualizer.worker = Some(worker);
        self.sync_visualizer_transport();
        Ok(())
    }

    /// Shared live snapshot handle updated directly by the analyzer worker thread.
    pub fn visualizer_live_snapshot(&self) -> Option<Arc<Mutex<Arc<VisualizerSnapshot>>>> {
        self.visualizer
            .worker
            .as_ref()
            .map(AnalyzerWorker::latest_handle)
    }

    /// Update the background analyzer worker cadence when MeterDisplayRate changes.
    pub fn set_visualizer_reduced_rate(&self, reduced: bool) {
        self.send_visualizer(WorkerMessage::ReducedRate(reduced));
    }

    /// Atomic playback clock handle so Visualizer updates beats without waiting on `ROOT`.
    pub fn live_beat_clock(&mut self) -> LiveBeatClock {
        let bounds = self.song_beat_bounds();
        let project = self.editor.project();
        if *self.visualizer.sections != *project.sections {
            self.visualizer.sections = Arc::from(project.sections.as_slice());
        }
        let playback = (!self.seek_pending)
            .then(|| self.player.as_ref().map(crate::audio::Player::clock))
            .flatten();
        let flight = playback
            .as_ref()
            .and(self.player.as_ref())
            .map(crate::audio::Player::flight);
        LiveBeatClock {
            playback,
            fallback_tick: self.cursor_tick(),
            frames_per_tick: self.playback_frames_per_tick.max(1.0),
            bpm: project.bpm,
            sections: Arc::clone(&self.visualizer.sections),
            song_end_bar: bounds.song_end_bar,
            opening_fade_bars: bounds.opening_fade_bars,
            closing_fade_bars: bounds.closing_fade_bars,
            flight,
            timeline: self
                .visualizer
                .worker
                .as_ref()
                .map(AnalyzerWorker::timeline_handle),
        }
    }

    /// Stop the background spectrum analyzer worker and keep its analysis.
    pub fn close_visualizer(&mut self) {
        self.visualizer.last_sent_transport = None;
        if let Some(worker) = self.visualizer.worker.take() {
            self.visualizer.snapshot = worker.snapshot();
            self.visualizer.parked = worker.park();
        }
    }

    /// Keep a current clip map and its director analysis across compaction.
    pub(super) fn update_player_map(&mut self, previous: &Arc<Library>, same_song: bool) {
        if same_song
            && let Some(map) = &mut self.visualizer.track_map
            && Arc::ptr_eq(&map.library, previous)
        {
            map.library = self.library.clone();
        } else {
            self.visualizer.track_map = None;
        }
    }

    /// Latest non-blocking spectrum analysis snapshot.
    pub fn visualizer_snapshot(&self) -> Arc<VisualizerSnapshot> {
        self.visualizer.worker.as_ref().map_or_else(
            || Arc::clone(&self.visualizer.snapshot),
            AnalyzerWorker::snapshot,
        )
    }

    pub fn set_visualizer_config(&mut self, config: AnalyzerConfig) {
        self.visualizer.config = config;
        self.send_visualizer(WorkerMessage::Config(config));
    }

    pub fn visualizer_frozen(&self) -> bool {
        self.visualizer.frozen
    }

    pub fn set_visualizer_frozen(&mut self, frozen: bool) {
        self.visualizer.frozen = frozen;
        self.send_visualizer(WorkerMessage::Freeze(frozen));
    }

    pub fn reset_visualizer_analyzer(&mut self) {
        self.send_visualizer(WorkerMessage::Reset);
    }

    fn send_visualizer(&self, message: WorkerMessage) {
        if let Some(worker) = &self.visualizer.worker {
            worker.send(message);
        }
    }

    pub fn beat_clock(&self) -> BeatClock {
        let project = self.project();
        let token = self.project_change_token();
        let bounds = self
            .beat_bounds_cache
            .filter(|cache| cache.token == token)
            .map_or_else(|| Self::project_beat_bounds(project), |cache| cache.bounds);
        BeatClock::from_tick(self.cursor_tick(), project.bpm, &project.sections).with_song_bounds(
            bounds.song_end_bar,
            bounds.opening_fade_bars,
            bounds.closing_fade_bars,
        )
    }

    /// Lock-free handle for reading live per-track output peaks in Sample mode.
    pub fn live_track_peaks(&self) -> LiveTrackPeaks {
        LiveTrackPeaks {
            master: Arc::clone(&self.master),
        }
    }

    /// Resolved clip map and Mute/Solo audibility across all 64 tracks. The
    /// same map stays in use until the song or the library changes.
    pub fn sample_track_map(&mut self) -> Arc<SampleTrackMap> {
        let project = self.editor.project();
        let any_solo = project.any_solo();
        let audible: Vec<bool> = (0..project.tracks.len())
            .map(|index| project.track_sounds(index, any_solo))
            .collect();
        let channels = director_audio::active_channels(project, &audible);
        if let Some(cached) = &self.visualizer.track_map
            && cached.revision == self.revision
            && Arc::ptr_eq(&cached.library, &self.library)
            && cached.map.audible == audible
            && cached.channels == channels
            && cached.map.title == project.title
            && *cached.map.sections == *project.sections
        {
            return Arc::clone(&cached.map);
        }
        let map = Arc::new(SampleTrackMap {
            title: project.title.clone(),
            tracks: self.sample_clip_tags(),
            audible,
            sections: Arc::from(project.sections.as_slice()),
            audio: DirectorAudio::new(project, &self.library, &channels),
        });
        self.visualizer.track_map = Some(CachedTrackMap {
            revision: self.revision,
            library: Arc::clone(&self.library),
            channels,
            map: Arc::clone(&map),
        });
        map
    }

    /// The clips of each track, in time order.
    fn sample_clip_tags(&self) -> Vec<Vec<SampleClipTag>> {
        let project = self.project();
        let mut grouped: Vec<Vec<(u32, u64, SampleClipTag)>> = vec![Vec::new(); TRACK_COUNT];
        for clip in &project.clips {
            if let Some(track_list) = grouped.get_mut(clip.track) {
                let (name, group, pack, category) =
                    self.sample_tag_info(clip.track, clip.sample_id);
                track_list.push((
                    clip.start_tick,
                    clip.id,
                    SampleClipTag {
                        sample_id: clip.sample_id,
                        start_tick: clip.start_tick,
                        end_tick: clip.start_tick.saturating_add(clip.length_ticks),
                        name,
                        group,
                        pack,
                        category,
                    },
                ));
            }
        }
        grouped
            .into_iter()
            .map(|mut list| {
                list.sort_by_key(|&(start, id, _)| (start, id));
                list.into_iter().map(|(_, _, tag)| tag).collect()
            })
            .collect()
    }

    fn sample_tag_info(
        &self,
        track_idx: usize,
        sample_id: u32,
    ) -> (String, String, String, [char; 2]) {
        if let Some(sample) = self.library.sample_by_id(sample_id) {
            return (
                clean_sample_display_name(&sample.name),
                sample.group_name.clone(),
                sample_pack_hint(sample.wav_path.as_deref()),
                sample_category_code(&sample.group_name, &sample.name),
            );
        }
        if let Some(missing) = self.project().missing_sample(sample_id) {
            let group = missing.group_name().unwrap_or("");
            return (
                clean_sample_display_name(&missing.name),
                group.to_owned(),
                String::new(),
                sample_category_code(group, &missing.name),
            );
        }
        (
            format!("Track {}", track_idx + 1),
            String::new(),
            String::new(),
            ['T', 'R'],
        )
    }

    pub(super) fn sync_visualizer_transport(&mut self) {
        let playing_mix = self.playing_mix();
        let master_run = self.master.meters().run;
        let visualizer = &mut self.visualizer;
        if master_run != visualizer.last_master_run {
            visualizer.last_master_run = master_run;
            if !visualizer.preserve_run {
                visualizer.analysis_epoch = visualizer.analysis_epoch.wrapping_add(1);
            }
            visualizer.preserve_run = false;
        }
        if let Some(worker) = &visualizer.worker {
            let flight = self.player.as_ref().map(|player| player.flight());
            let key = (
                playing_mix,
                master_run,
                visualizer.analysis_epoch,
                flight.as_ref().map(|f| Arc::as_ptr(f) as usize),
            );
            if visualizer.last_sent_transport != Some(key) {
                visualizer.last_sent_transport = Some(key);
                worker.send(WorkerMessage::Transport {
                    playing_mix,
                    master_run,
                    analysis_epoch: visualizer.analysis_epoch,
                    flight,
                });
            }
            visualizer.snapshot = worker.snapshot();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closing_the_visualizer_forgets_the_parked_workers_transport() {
        let mut session = Session::headless(
            Arc::new(Library::empty()),
            crate::engine::Project::default(),
        )
        .unwrap();
        session.open_visualizer().unwrap();
        let sent = session.visualizer.last_sent_transport;
        assert!(sent.is_some());

        session.close_visualizer();
        assert!(session.visualizer.last_sent_transport.is_none());

        session.open_visualizer().unwrap();
        assert_eq!(session.visualizer.last_sent_transport, sent);
    }

    #[test]
    fn scene_assets_require_a_plain_file_name() {
        for name in [
            "",
            ".",
            "..",
            "a/b.png",
            "a\\b.png",
            "D:scene.png",
            "a.png:data",
        ] {
            let error = read_visualizer_asset(name).unwrap_err();
            assert!(
                error.starts_with("Invalid visualizer asset name"),
                "{error}"
            );
            assert!(!has_visualizer_asset(name), "{name}");
        }
        assert!(has_visualizer_asset("aurora.png"));
        assert!(!has_visualizer_asset("missing-backdrop.png"));
        assert!(
            read_visualizer_asset("aurora.png")
                .unwrap()
                .starts_with(b"\x89PNG")
        );
    }

    #[test]
    fn runtime_scene_tags_asset_parses_with_schema_one() {
        let catalog = read_visualizer_scene_tags().unwrap();
        assert_eq!(catalog.schema, 1);
        assert!(!catalog.tags.is_empty());
        assert_eq!(catalog.scenes.len(), crate::options::VISUALIZER_PRESETS);
        for (key, profile) in &catalog.scenes {
            assert!(!profile.tags.is_empty(), "{key}");
            for tag in &profile.tags {
                assert!(catalog.tags.contains_key(tag), "{key}: {tag}");
                assert!(director::TAGS.contains(&tag.as_str()), "{key}: {tag}");
            }
        }
    }

    #[test]
    fn sample_track_map_refreshes_after_non_audio_metadata_edits() {
        let root = crate::test_folder::TestFolder::new("mixjam-visualizer-map");
        let mut session = Session::headless(
            Arc::new(Library::empty()),
            crate::engine::Project::default(),
        )
        .unwrap()
        .with_settings_root(root.join("settings"));
        let original = session.sample_track_map();
        let revision = session.revision;
        let sections = vec![Section {
            start_tick: 0,
            name: "Neon Highway".into(),
        }];
        session
            .edit(crate::application::EditCommand::SetSections(
                sections.clone(),
            ))
            .unwrap();
        assert_eq!(session.revision, revision);
        assert_eq!(&*session.sample_track_map().sections, sections);
        session.save(&root.join("Forest Dawn.mixjam")).unwrap();
        let renamed = session.sample_track_map();
        assert_ne!(original.title, renamed.title);
        assert_eq!(renamed.title, "Forest Dawn");
        assert!(Arc::ptr_eq(&renamed, &session.sample_track_map()));
    }
}
