//! Visualizer analyzer lifecycle and beat-clock queries on `Session`.

use super::Session;
use crate::analysis::{
    AnalyzerConfig, AnalyzerWorker, BandFeatures, BeatClock, FeatureTimeline, ParkedAnalyzer,
    VisualizerSnapshot, WorkerMessage,
};
use crate::audio::flight::Flight;
use crate::engine::{Section, TRACK_COUNT};
use crate::library::Library;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const VISUALIZER_ASSET_FOLDER: &str = "visualizer";

/// Read a runtime Visualizer scene asset from `assets/visualizer/<name>`.
pub fn read_visualizer_asset(name: &str) -> Result<Vec<u8>, String> {
    if std::path::Path::new(name).file_name() != Some(std::ffi::OsStr::new(name))
        || name.contains(['/', '\\', ':'])
    {
        return Err(format!("Invalid visualizer asset name: {name}"));
    }
    let folder = crate::runtime_data::find(VISUALIZER_ASSET_FOLDER).ok_or_else(|| {
        format!("Missing runtime folder assets/{VISUALIZER_ASSET_FOLDER} beside the application.")
    })?;
    let path = folder.join(name);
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
    sections: Arc<[Section]>,
    track_map: Option<CachedTrackMap>,
}

/// A clip map, and the song revision and library that it was made from.
struct CachedTrackMap {
    revision: u64,
    library: Arc<Library>,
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

/// Metadata for one placed clip used to label active tracks in Sample mode.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SampleClipTag {
    pub sample_id: u32,
    pub start_tick: u32,
    pub end_tick: u32,
    pub name: String,
    pub category: [char; 2],
}

/// Pre-resolved per-track clip layout and Mute/Solo audibility for Sample mode.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SampleTrackMap {
    pub tracks: Vec<Vec<SampleClipTag>>,
    pub audible: Vec<bool>,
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

/// The starts of the words that name a category, in order of preference.
const CATEGORY_CODES: &[(&[&str], [char; 2])] = &[
    (&["bass", "subbass"], ['B', 'A']),
    (
        &[
            "drum", "kick", "snare", "hat", "hihat", "openhat", "clap", "rim",
        ],
        ['D', 'R'],
    ),
    (&["perc"], ['P', 'C']),
    (&["sequence", "seq"], ['S', 'Q']),
    (&["arp"], ['A', 'R']),
    (&["lead"], ['L', 'D']),
    (&["pad"], ['P', 'D']),
    (
        &["sphere", "atmo", "ambient", "ambience", "texture"],
        ['S', 'P'],
    ),
    (&["synth", "stab"], ['S', 'Y']),
    (&["pluck"], ['P', 'L']),
    (&["chord"], ['C', 'H']),
    (&["voice", "vox", "vocal", "speech"], ['V', 'O']),
    (&["effect", "fx", "riser", "sweep", "impact"], ['F', 'X']),
];

/// The category whose word starts a word of `text`, so "Rimshot" is a drum
/// and "Primal" is not.
fn match_category_code(text: &str) -> Option<[char; 2]> {
    let lower = text.to_ascii_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| !c.is_alphabetic())
        .filter(|word| !word.is_empty())
        .collect();
    CATEGORY_CODES
        .iter()
        .find(|(keys, _)| {
            keys.iter()
                .any(|key| words.iter().any(|word| word.starts_with(key)))
        })
        .map(|&(_, code)| code)
}

fn fallback_two_chars(text: &str) -> Option<[char; 2]> {
    let mut chars = text
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_uppercase());
    let first = chars.next()?;
    Some([first, chars.next().unwrap_or(first)])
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

/// Map a sample group/name to a compact two-letter uppercase category badge code.
pub fn sample_category_code(group_name: &str, sample_name: &str) -> [char; 2] {
    if let Some(code) = match_category_code(group_name).or_else(|| match_category_code(sample_name))
    {
        return code;
    }
    match group_name.trim().to_ascii_lowercase().as_str() {
        "loop" => ['L', 'P'],
        "wave" => ['W', 'V'],
        _ => fallback_two_chars(group_name)
            .or_else(|| fallback_two_chars(sample_name))
            .unwrap_or(['T', 'R']),
    }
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
        if let Some(worker) = self.visualizer.worker.take() {
            self.visualizer.snapshot = worker.snapshot();
            self.visualizer.parked = worker.park();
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
        let audible: Vec<bool> = project
            .tracks
            .iter()
            .map(|track| track.sounds(any_solo))
            .collect();
        if let Some(cached) = &self.visualizer.track_map
            && cached.revision == self.revision
            && Arc::ptr_eq(&cached.library, &self.library)
            && cached.map.audible == audible
        {
            return Arc::clone(&cached.map);
        }
        let map = Arc::new(SampleTrackMap {
            tracks: self.sample_clip_tags(),
            audible,
        });
        self.visualizer.track_map = Some(CachedTrackMap {
            revision: self.revision,
            library: Arc::clone(&self.library),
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
                let (name, category) = self.sample_tag_info(clip.track, clip.sample_id);
                track_list.push((
                    clip.start_tick,
                    clip.id,
                    SampleClipTag {
                        sample_id: clip.sample_id,
                        start_tick: clip.start_tick,
                        end_tick: clip.start_tick.saturating_add(clip.length_ticks),
                        name,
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

    fn sample_tag_info(&self, track_idx: usize, sample_id: u32) -> (String, [char; 2]) {
        if let Some(sample) = self.library.sample_by_id(sample_id) {
            return (
                clean_sample_display_name(&sample.name),
                sample_category_code(&sample.group_name, &sample.name),
            );
        }
        if let Some(missing) = self.project().missing_sample(sample_id) {
            let group = missing.group_name().unwrap_or("");
            return (
                clean_sample_display_name(&missing.name),
                sample_category_code(group, &missing.name),
            );
        }
        (format!("Track {}", track_idx + 1), ['T', 'R'])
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
            worker.send(WorkerMessage::Transport {
                playing_mix,
                master_run,
                analysis_epoch: visualizer.analysis_epoch,
                flight: self.player.as_ref().map(|player| player.flight()),
            });
            visualizer.snapshot = worker.snapshot();
        }
    }
}

#[cfg(test)]
mod asset_tests {
    use super::*;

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
        }
        assert!(
            read_visualizer_asset("aurora.png")
                .unwrap()
                .starts_with(b"\x89PNG")
        );
    }
}
