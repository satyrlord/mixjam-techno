//! Source audio for the Visualizer director. Each clip map owns its results.
//! Only a director query starts the work. Neither playback nor the UI waits
//! for the source files, FFTs or an older map's worker.

use super::{Library, SampleTrackMap};
use crate::analysis::SoundEvidence;
use crate::engine::{Clip, Project, TICKS_PER_BAR, frames_per_tick_at};
use crate::video_export::{ExternalEvents, VideoAudioPlan};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock, Weak, mpsc};

mod ambience;
mod calls;
mod spectrum;
#[cfg(test)]
mod tests;
mod verified;

const MAX_CROPS: usize = 256;
type Features = [f32; 64];

/// The shared data stays attached when a replay hides all names.
#[derive(Clone, Default)]
pub struct DirectorAudio {
    job: Option<Arc<Job>>,
    recording: Option<Arc<ExternalEvents>>,
    instruments: Arc<HashSet<u32>>,
}

impl std::fmt::Debug for DirectorAudio {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DirectorAudio")
            .field("crops", &self.job.as_ref().map_or(0, |job| job.crops.len()))
            .field("has_recording", &self.recording.is_some())
            .finish_non_exhaustive()
    }
}

impl PartialEq for DirectorAudio {
    fn eq(&self, other: &Self) -> bool {
        if self.instruments != other.instruments {
            return false;
        }
        // Comparing maps must not depend on how much the worker has done.
        match (&self.job, &other.job) {
            (None, None) => {
                self.recording.as_ref().map(Arc::as_ptr)
                    == other.recording.as_ref().map(Arc::as_ptr)
            }
            (Some(a), Some(b)) => Arc::ptr_eq(a, b) || a.same_sources(b),
            _ => false,
        }
    }
}

impl Eq for DirectorAudio {}

struct Job {
    library: Arc<Library>,
    crops: Vec<Crop>,
    queued: OnceLock<()>,
    revision: AtomicUsize,
    complete: OnceLock<()>,
}

struct Crop {
    source: Source,
    spans: Vec<[u32; 2]>,
    evidence: OnceLock<SoundEvidence>,
}

#[derive(Clone, Copy, Hash, Eq, PartialEq)]
struct Source {
    sample_id: u32,
    offset: u32,
    length: u32,
    channels: [bool; 2],
    reverse: bool,
    recording: bool,
}

pub(super) fn active_channels(project: &Project, audible: &[bool]) -> Vec<[bool; 2]> {
    project
        .tracks
        .iter()
        .enumerate()
        .map(|(i, track)| {
            if audible[i] && project.master_gain > 0.0 && project.effective_track_gain(i) != 0.0 {
                [track.left_enabled, track.right_enabled]
            } else {
                [false; 2]
            }
        })
        .collect()
}

// The source runs on its own tempo clock. A short source leaves a silent
// tail (or a silent lead when reversed).
fn placement(
    project: &Project,
    library: &Library,
    clip: &Clip,
    channels: [bool; 2],
) -> Option<(Source, [u32; 2])> {
    if !channels.contains(&true)
        || clip.gain <= 0.0
        || !project.tracks[clip.track].automation.pitch.is_empty()
        || project.missing_sample(clip.sample_id).is_some()
    {
        return None;
    }
    let sample = library.sample_by_id(clip.sample_id)?;
    let bpm = project.sample_playback_bpm(sample.id, sample.source_bpm);
    let per_tick = frames_per_tick_at(sample.sample_rate, bpm);
    let frames = ((f64::from(clip.length_ticks) * per_tick) as u32)
        .min(sample.frame_count.saturating_sub(clip.offset_frames));
    if frames < spectrum::SIZE as u32 {
        return None;
    }
    let ticks = ((f64::from(frames) / per_tick).ceil() as u32).min(clip.length_ticks);
    let start = if clip.reverse {
        clip.start_tick + (clip.length_ticks - ticks)
    } else {
        clip.start_tick
    };
    Some((
        Source {
            sample_id: sample.id,
            offset: clip.offset_frames,
            length: frames,
            channels,
            reverse: clip.reverse,
            recording: false,
        },
        [start, start + ticks],
    ))
}

fn next_split_stop(project: &Project, start: u32, end: u32, is_first: bool, extra: usize) -> u32 {
    let budget = MAX_CROPS.saturating_sub(usize::from(!is_first));
    if extra >= budget {
        return end;
    }
    let next = project.sections.partition_point(|s| s.start_tick <= start);
    let boundary = project.sections.get(next).map_or(end, |s| s.start_tick);
    end.min(boundary)
        .min(start.saturating_add(8 * TICKS_PER_BAR))
}

// A single long placement can be a finished song. Use its source clock so that
// rounding a window to whole project ticks never accumulates across the song.
fn recording_windows(source: Source, [start, end]: [u32; 2], rate: u32) -> Vec<(Source, [u32; 2])> {
    let limit = rate.saturating_mul(4);
    let stride = limit.max(source.length.div_ceil(MAX_CROPS as u32)).max(1);
    let tick = |frame: u32| {
        let length = u64::from(source.length);
        start + ((u64::from(frame) * u64::from(end - start) + length / 2) / length) as u32
    };
    (0..source.length)
        .step_by(stride as usize)
        .map(|frame| {
            let length = limit.min(source.length - frame);
            let offset = source.offset
                + if source.reverse {
                    source.length - frame - length
                } else {
                    frame
                };
            let crop = Source {
                length,
                offset,
                recording: true,
                ..source
            };
            (
                crop,
                [
                    tick(frame),
                    tick(frame.saturating_add(stride).min(source.length)),
                ],
            )
        })
        .collect()
}

// Re-sample long clips at section boundaries and every eight bars. Bound
// the extra work separately so that it cannot displace later placements.
fn split_long(project: &Project, library: &Library, placements: &mut Vec<(Source, [u32; 2])>) {
    let mut extra = Vec::new();
    if let &[(source, span)] = placements.as_slice()
        && span[1] - span[0] > 8 * TICKS_PER_BAR
        && let Some(sample) = library.sample_by_id(source.sample_id)
    {
        *placements = recording_windows(source, span, sample.sample_rate);
        return;
    }
    for (source, span) in placements.iter_mut() {
        let Some(sample) = library.sample_by_id(source.sample_id) else {
            continue;
        };
        let limit = sample.sample_rate.saturating_mul(4);
        let [first, end] = *span;
        let original = *source;
        let mut start = first;
        while start < end {
            let is_first = start == first;
            let stop = next_split_stop(project, start, end, is_first, extra.len());
            let frame = |tick| {
                (u64::from(tick - first) * u64::from(original.length) / u64::from(end - first))
                    as u32
            };
            let length = limit.min(frame(stop) - frame(start));
            let offset = original.offset
                + if source.reverse {
                    original.length - frame(start) - length
                } else {
                    frame(start)
                };
            let crop = Source {
                length,
                offset,
                ..original
            };
            if is_first {
                *source = crop;
                span[1] = stop;
            } else {
                extra.push((crop, [start, stop]));
            }
            start = stop;
        }
    }
    placements.extend(extra);
}

fn group_crops(placements: Vec<(Source, [u32; 2])>) -> Vec<Crop> {
    let mut ids = HashMap::new();
    let mut crops: Vec<Crop> = Vec::new();
    for (source, span) in placements {
        if crops.len() == MAX_CROPS * 2 && !ids.contains_key(&source) {
            continue;
        }
        let index = *ids.entry(source).or_insert_with(|| {
            crops.push(Crop {
                source,
                spans: Vec::new(),
                evidence: OnceLock::new(),
            });
            crops.len() - 1
        });
        let spans = &mut crops[index].spans;
        if let Some(last) = spans.last_mut()
            && span[0] <= last[1]
        {
            last[1] = last[1].max(span[1]);
        } else {
            spans.push(span);
        }
    }
    crops
}

// A badge can also come from the first two letters of a filename.
// Trust only explicit instrument groups, never initials or a song title.
fn instrument_group(group: &str) -> bool {
    let group = group.trim().to_ascii_lowercase();
    crate::categories::categories()
        .badges
        .codes
        .iter()
        .any(|badge| {
            matches!(
                badge.code,
                ['P', 'D']
                    | ['S', 'Q']
                    | ['D', 'R']
                    | ['B', 'A']
                    | ['S', 'Y']
                    | ['A', 'R']
                    | ['L', 'D']
                    | ['P', 'L']
                    | ['C', 'H']
                    | ['P', 'C']
            ) && badge
                .words
                .iter()
                .any(|word| group == *word || group.strip_suffix('s') == Some(word.as_str()))
        })
}

impl DirectorAudio {
    pub(super) fn new(project: &Project, library: &Arc<Library>, channels: &[[bool; 2]]) -> Self {
        let mut placements: Vec<_> = project
            .clips
            .iter()
            .filter_map(|clip| placement(project, library, clip, *channels.get(clip.track)?))
            .collect();
        if placements.is_empty() {
            return Self::default();
        }
        split_long(project, library, &mut placements);
        placements.sort_by_key(|(_, span)| span[0]);
        let crops = group_crops(placements);
        // A detached Visualizer can outlive the Editor. Its analysis only
        // needs these clips, never the entire Sounds panel.
        let used: HashSet<_> = crops.iter().map(|crop| crop.source.sample_id).collect();
        let instruments = used
            .iter()
            .copied()
            .filter(|&id| {
                library
                    .sample_by_id(id)
                    .is_some_and(|s| instrument_group(&s.group_name))
            })
            .collect();
        Self {
            instruments: Arc::new(instruments),
            recording: None,
            job: Some(Arc::new(Job {
                library: Arc::new(library.selected_sources(&used)),
                crops,
                queued: OnceLock::new(),
                revision: AtomicUsize::new(0),
                complete: OnceLock::new(),
            })),
        }
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn hide_instrument_groups(&mut self) {
        self.instruments = Arc::default();
    }

    fn start(&self) -> Option<&Job> {
        let job = self.job.as_ref()?;
        job.queued
            .get_or_init(|| enqueue(Work(Arc::downgrade(job))));
        Some(job)
    }

    pub(crate) fn analyze_recording(
        pcm: &crate::audio::Pcm,
        bpm: f64,
        cancel: &AtomicBool,
    ) -> Result<ExternalEvents, String> {
        let channels = usize::from(pcm.channels);
        let frames_per_tick = frames_per_tick_at(pcm.sample_rate, bpm);
        let ticks = |frame: usize| (frame as f64 / frames_per_tick).round() as u32;
        let mut events = Vec::new();
        let mut context = ambience::Context::new();
        let mut emit = |span, sound| events.push((span, sound));
        let mut start = 0;
        for samples in pcm.samples.chunks(4 * pcm.sample_rate as usize * channels) {
            if cancel.load(Ordering::Acquire) {
                return Err("Video export cancelled.".into());
            }
            let end = start + samples.len() / channels;
            let mono = spectrum::downmix(samples, pcm.channels, [true; 2]);
            let span = [ticks(start), ticks(end)];
            if span[1] > span[0]
                && let Some(sound) = classify(&mono, pcm.sample_rate, true)
            {
                let stereo = if channels == 2 {
                    ambience::describe(samples, pcm.sample_rate)
                } else {
                    None
                };
                context.push(span, sound, stereo, &mut emit);
            } else {
                context.flush(&mut emit);
            }
            start = end;
        }
        context.flush(emit);
        Ok(events)
    }
}

impl VideoAudioPlan {
    /// External audio supplies sound evidence without project titles or
    /// source names. Only waveform-confirmed sources can refine its scores.
    pub fn take_external_sample_map(&mut self) -> Option<Arc<SampleTrackMap>> {
        self.external_events.take().map(SampleTrackMap::recording)
    }
}

// A failed spawn, a disconnected queue or a worker unwind must also
// release an export waiting for completion.
struct Work(Weak<Job>);

impl Drop for Work {
    fn drop(&mut self) {
        if let Some(job) = self.0.upgrade() {
            let _ = job.complete.set(());
        }
    }
}

// One worker for concurrent live and export queries. Queued and in-progress
// analysis stop at the next crop when no session or export needs that map.
fn enqueue(work: Work) {
    static WORKER: OnceLock<Option<mpsc::Sender<Work>>> = OnceLock::new();
    let worker = WORKER.get_or_init(|| {
        let (send, receive) = mpsc::channel::<Work>();
        std::thread::Builder::new()
            .name("director-audio".into())
            .spawn(move || {
                for work in receive {
                    analyze(&work.0);
                }
            })
            .ok()?;
        Some(send)
    });
    if let Some(sender) = worker {
        let _ = sender.send(work);
    }
}

fn classify(mono: &[f32], rate: u32, recording: bool) -> Option<SoundEvidence> {
    let mut sound = super::director::sound(&spectrum::describe(mono, rate)?);
    if recording && let Some(features) = calls::describe(mono, rate) {
        super::director::include_calls(&mut sound, &features);
    }
    Some(sound)
}

fn analyze(weak: &Weak<Job>) {
    let mut context = ambience::Context::new();
    for index in 0.. {
        let Some(job) = weak.upgrade() else { break };
        let publish = |i: usize, sound| {
            let _ = job.crops[i].evidence.set(sound);
            job.revision.fetch_add(1, Ordering::Release);
        };
        let Some(crop) = job.crops.get(index) else {
            context.flush(publish);
            break;
        };
        if let Some((mono, rate, stereo)) = spectrum::read_window(&job.library, crop.source)
            && let Some(sound) = classify(&mono, rate, crop.source.recording)
        {
            if index > 0 && !adjacent(job.crops[index - 1].source, crop.source) {
                context.flush(publish);
            }
            context.push(index, sound, stereo, publish);
        } else {
            context.flush(publish);
        }
    }
}

// Long recordings beyond the crop budget can have unsampled gaps.
fn adjacent(previous: Source, current: Source) -> bool {
    previous.sample_id == current.sample_id
        && previous.offset.checked_add(previous.length) == Some(current.offset)
}

fn external_window(
    events: &ExternalEvents,
    start: u32,
    end: u32,
) -> Vec<(SoundEvidence, f32, bool)> {
    let first = events.partition_point(|(span, _)| span[1] <= start);
    events[first..]
        .iter()
        .take_while(|(span, _)| span[0] < end)
        .map(|([a, b], evidence)| {
            let duration = (*b).min(end).saturating_sub((*a).max(start));
            (*evidence, duration as f32 / (end - start) as f32, false)
        })
        .collect()
}

impl SampleTrackMap {
    /// Return the earliest sustained, confident sound entrance in an
    /// inclusive interval. Never wait for a crop that is still in the queue.
    pub fn next_director_cue(&self, first: u32, last: u32) -> Option<u32> {
        if first > last {
            return None;
        }
        if let Some(events) = self.audio.recording.as_ref() {
            let begin = events.partition_point(|(span, _)| span[0] < first);
            return recording_onset(
                events[begin.saturating_sub(1)..].iter().copied(),
                first,
                last,
            );
        }
        let job = self.audio.start()?;
        job.first_onset(first, last, &self.audio.instruments)
    }

    pub(crate) fn recording(events: ExternalEvents) -> Arc<Self> {
        Arc::new(Self {
            audio: DirectorAudio {
                recording: Some(Arc::new(events)),
                ..Default::default()
            },
            ..Self::default()
        })
    }

    /// Sound evidence for each distinct audible crop
    /// with its longest contiguous share and whether the source enters
    /// at this arrival. Splitting a long recording is not a new entrance.
    pub fn director_events(&self, start: u32, end: u32) -> Vec<(SoundEvidence, f32, bool)> {
        if start >= end {
            return Vec::new();
        }
        let overlap = |&[a, b]: &[u32; 2]| b.min(end).saturating_sub(a.max(start));
        let share = |ticks: u32| ticks as f32 / (end - start) as f32;
        if let Some(events) = self.audio.recording.as_ref() {
            return external_window(events, start, end);
        }
        let Some(job) = self.audio.start() else {
            return Vec::new();
        };
        let previous = job.continuing_sources(start);
        job.crops
            .iter()
            .filter_map(|crop| {
                let evidence = crop.evidence_for(&self.audio.instruments)?;
                let ticks = crop.spans.iter().map(overlap).max()?;
                (ticks > 0).then(|| {
                    (
                        evidence,
                        share(ticks),
                        !previous.contains(&crop.source.sample_id),
                    )
                })
            })
            .collect()
    }

    /// Compare only within the same clip map.
    pub fn director_audio_revision(&self) -> usize {
        if let Some(events) = self.audio.recording.as_ref() {
            return events.len();
        }
        self.audio
            .start()
            .map_or(0, |job| job.revision.load(Ordering::Acquire))
    }

    /// Start or poll analysis without waiting for any file or FFT.
    pub fn director_audio_ready(&self) -> bool {
        self.audio
            .start()
            .is_none_or(|job| job.complete.get().is_some())
    }

    /// For replay and batch tools only. Never call on the audio or UI thread.
    pub fn wait_for_director_audio(&self) {
        if let Some(job) = self.audio.start() {
            job.complete.wait();
        }
    }
}

fn prominent_change(sound: SoundEvidence, previous: [f32; 3]) -> bool {
    sound
        .events
        .iter()
        .zip(previous)
        .any(|(&p, old)| p >= 0.85 && old < 0.5)
}

fn recording_onset(
    events: impl Iterator<Item = ([u32; 2], SoundEvidence)>,
    first: u32,
    last: u32,
) -> Option<u32> {
    let mut previous = (0, [0.; 3]);
    for ([start, end], sound) in events {
        if start > last {
            break;
        }
        let before = if previous.0 == start {
            previous.1
        } else {
            [0.; 3]
        };
        if start >= first && end - start >= TICKS_PER_BAR && prominent_change(sound, before) {
            return Some(start);
        }
        previous = (end, sound.events);
    }
    None
}

impl Job {
    fn same_sources(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.library, &other.library)
            && self.crops.len() == other.crops.len()
            && self
                .crops
                .iter()
                .zip(&other.crops)
                .all(|(x, y)| x.source == y.source && x.spans == y.spans)
    }

    fn first_onset(&self, first: u32, last: u32, instruments: &HashSet<u32>) -> Option<u32> {
        if self.crops.first()?.source.recording {
            let events = self
                .crops
                .iter()
                .filter_map(|crop| Some((crop.spans[0], *crop.evidence.get()?)));
            return recording_onset(events, first, last);
        }
        let mut next = None;
        for crop in &self.crops {
            if crop.is_prominent()
                && !instruments.contains(&crop.source.sample_id)
                && let Some(onset) = self.crop_onset(crop, first, next.unwrap_or(last))
            {
                next = Some(onset);
            }
        }
        next
    }

    fn crop_onset(&self, crop: &Crop, first: u32, limit: u32) -> Option<u32> {
        let begin = crop.spans.partition_point(|s| s[0] < first);
        for &[start, end] in &crop.spans[begin..] {
            if start > limit {
                break;
            }
            let id = crop.source.sample_id;
            if !self.continues(id, start) && self.sustained(id, start, end) {
                return Some(start);
            }
        }
        None
    }

    fn sustained(&self, id: u32, start: u32, mut reach: u32) -> bool {
        let target = start.saturating_add(2 * TICKS_PER_BAR);
        while reach < target {
            let Some(next) = self
                .crops
                .iter()
                .filter(|c| c.source.sample_id == id && c.is_prominent())
                .filter_map(|c| c.end_at(reach))
                .max()
            else {
                return false;
            };
            reach = next;
        }
        true
    }

    fn continues(&self, id: u32, tick: u32) -> bool {
        self.crops
            .iter()
            .any(|c| c.source.sample_id == id && c.active_before(tick))
    }

    fn continuing_sources(&self, tick: u32) -> HashSet<u32> {
        // An onset up to half a bar early still belongs to this downbeat.
        // Check both sides to avoid counting a source that stopped earlier.
        let cutoff = tick.saturating_sub(TICKS_PER_BAR / 2);
        let active = |at| {
            self.crops
                .iter()
                .filter(move |crop| crop.active_before(at))
                .map(|crop| crop.source.sample_id)
        };
        let earlier: HashSet<_> = active(cutoff).collect();
        active(tick).filter(|id| earlier.contains(id)).collect()
    }
}

impl Crop {
    fn evidence_for(&self, instruments: &HashSet<u32>) -> Option<SoundEvidence> {
        let mut sound = *self.evidence.get()?;
        if !self.source.recording && instruments.contains(&self.source.sample_id) {
            // Keep the musical role. A single instrument should not override
            // an actual field recording in the mix.
            sound.events = sound.events.map(|p| p * 0.25);
        }
        Some(sound)
    }

    fn is_prominent(&self) -> bool {
        self.evidence
            .get()
            .is_some_and(|s| s.events.iter().any(|&p| p >= 0.80))
    }

    fn active_before(&self, tick: u32) -> bool {
        if self.source.length < spectrum::SIZE as u32 {
            return false;
        }
        let end = self.spans.partition_point(|s| s[0] < tick);
        end > 0 && self.spans[end - 1][1] >= tick
    }

    fn end_at(&self, tick: u32) -> Option<u32> {
        let idx = self
            .spans
            .partition_point(|s| s[0] <= tick)
            .checked_sub(1)?;
        let [_, end] = self.spans[idx];
        (end > tick).then_some(end)
    }
}
