//! Source audio for the Visualizer director. Each clip map owns its results.
//! Only a director query starts the work. Neither playback nor the UI waits
//! for the source files, FFTs or an older map's worker.

use super::{Library, SampleTrackMap};
use crate::engine::{Clip, Project, TICKS_PER_BAR, frames_per_tick_at};
use crate::video_export::{ExternalEvents, VideoAudioPlan};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock, Weak, mpsc};

mod spectrum;
#[cfg(test)]
mod tests;

const MAX_CROPS: usize = 256;
type Features = [f32; 64];

/// The shared data stays attached when a replay hides all names.
#[derive(Clone, Default)]
pub struct DirectorAudio {
    job: Option<Arc<Job>>,
    recording: Option<Arc<ExternalEvents>>,
}

impl std::fmt::Debug for DirectorAudio {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DirectorAudio")
            .field("crops", &self.job.as_ref().map_or(0, |job| job.crops.len()))
            .finish()
    }
}

impl PartialEq for DirectorAudio {
    fn eq(&self, other: &Self) -> bool {
        // Comparing maps must not depend on how much the worker has done.
        match (&self.job, &other.job) {
            (None, None) => {
                self.recording.as_ref().map(Arc::as_ptr)
                    == other.recording.as_ref().map(Arc::as_ptr)
            }
            (Some(a), Some(b)) => {
                Arc::ptr_eq(a, b)
                    || (Arc::ptr_eq(&a.library, &b.library)
                        && a.crops.len() == b.crops.len()
                        && a.crops
                            .iter()
                            .zip(&b.crops)
                            .all(|(x, y)| x.source == y.source && x.spans == y.spans))
            }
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
    probabilities: OnceLock<[f32; 3]>,
}

#[derive(Clone, Copy, Hash, Eq, PartialEq)]
struct Source {
    sample_id: u32,
    offset: u32,
    length: u32,
    channels: [bool; 2],
    reverse: bool,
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

// Re-sample long clips at section boundaries and every eight bars. Bound
// the extra work separately so that it cannot displace later placements.
fn split_long(project: &Project, library: &Library, placements: &mut Vec<(Source, [u32; 2])>) {
    let mut extra = Vec::new();
    for (source, span) in placements.iter_mut() {
        let Some(sample) = library.sample_by_id(source.sample_id) else {
            continue;
        };
        let limit = sample.sample_rate.saturating_mul(4);
        let original = *source;
        let [first, end] = *span;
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
                probabilities: OnceLock::new(),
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
        Self {
            recording: None,
            job: Some(Arc::new(Job {
                library: Arc::clone(library),
                crops,
                queued: OnceLock::new(),
                revision: AtomicUsize::new(0),
                complete: OnceLock::new(),
            })),
        }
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
        let mut start = 0;
        for samples in pcm.samples.chunks(4 * pcm.sample_rate as usize * channels) {
            if cancel.load(Ordering::Acquire) {
                return Err("Video export cancelled.".into());
            }
            let end = start + samples.len() / channels;
            let mono = spectrum::downmix(samples, pcm.channels, [true; 2]);
            let span = [ticks(start), ticks(end)];
            if span[1] > span[0]
                && let Some(values) = spectrum::describe(&mono, pcm.sample_rate)
            {
                events.push((span, super::director::sound(&values)));
            }
            start = end;
        }
        Ok(events)
    }
}

impl VideoAudioPlan {
    /// External audio supplies sound evidence without any placed samples,
    /// project title or source names. The plan retains the song clock.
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

fn analyze(weak: &Weak<Job>) {
    for index in 0.. {
        let Some(job) = weak.upgrade() else { break };
        let Some(crop) = job.crops.get(index) else {
            break;
        };
        if let Some(features) = spectrum::extract(&job.library, crop.source) {
            let _ = crop.probabilities.set(super::director::sound(&features));
            job.revision.fetch_add(1, Ordering::Release);
        }
    }
}

fn external_window(events: &ExternalEvents, start: u32, end: u32) -> Vec<([f32; 3], f32, bool)> {
    let first = events.partition_point(|(span, _)| span[1] <= start);
    events[first..]
        .iter()
        .take_while(|(span, _)| span[0] < end)
        .map(|([a, b], probabilities)| {
            let duration = (*b).min(end).saturating_sub((*a).max(start));
            (
                *probabilities,
                duration as f32 / (end - start) as f32,
                false,
            )
        })
        .collect()
}

impl SampleTrackMap {
    fn recording(events: ExternalEvents) -> Arc<Self> {
        Arc::new(Self {
            audio: DirectorAudio {
                job: None,
                recording: Some(Arc::new(events)),
            },
            ..Self::default()
        })
    }

    /// Nature, water and urban probabilities for each distinct audible crop
    /// with its longest contiguous share and whether the source enters
    /// at this arrival. Splitting a long recording is not a new entrance.
    pub fn director_events(&self, start: u32, end: u32) -> Vec<([f32; 3], f32, bool)> {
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
        let previous = job.active_before(start);
        job.crops
            .iter()
            .filter_map(|crop| {
                let probabilities = crop.probabilities.get()?;
                let ticks = crop.spans.iter().map(overlap).max()?;
                (ticks > 0).then(|| {
                    (
                        *probabilities,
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

impl Job {
    fn active_before(&self, tick: u32) -> HashSet<u32> {
        self.crops
            .iter()
            .filter(|crop| crop.spans.iter().any(|&[a, b]| a < tick && b >= tick))
            .map(|crop| crop.source.sample_id)
            .collect()
    }
}
