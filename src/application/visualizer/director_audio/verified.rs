//! Recover quiet field recordings in a master when the open project supplies
//! the original sample. No title, clip tag or filename is evidence of a match.
use super::{
    DirectorAudio, ExternalEvents, Library, Project, Source, active_channels, classify,
    frames_per_tick_at, placement, spectrum,
};
use crate::audio::Pcm;
use crate::video_export::ExternalAnalysis;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

// Prefer sustained placements and bound the extra WAV reads on the export worker.
const MAX_REFERENCES: usize = 64;
const SECONDS: u32 = 4;
const CONFIDENCE: f32 = 0.85;

#[cfg(test)]
mod tests;

#[derive(Clone, Copy)]
struct Candidate {
    source: Source,
    span: [u32; 2],
    inverted: bool,
}

impl DirectorAudio {
    pub(crate) fn recording_analysis(project: Project, library: Arc<Library>) -> ExternalAnalysis {
        Box::new(move |pcm, bpm, cancel| {
            let mut events = Self::analyze_recording(pcm, bpm, cancel)?;
            if !events.is_empty() && bpm == project.bpm {
                verify(&project, &library, pcm, &mut events, cancel)?;
            }
            Ok(events)
        })
    }
}

fn reference_source(project: &Project, library: &Library, mut source: Source) -> Option<Source> {
    let sample = library.sample_by_id(source.sample_id)?;
    let bpm = project.sample_playback_bpm(sample.id, sample.source_bpm);
    let length = sample.sample_rate.checked_mul(SECONDS)?;
    if sample.wav_path.is_none() || source.length < length || bpm != project.bpm {
        return None;
    }
    source.length = length;
    Some(source)
}

fn candidates(project: &Project, library: &Library) -> Vec<Candidate> {
    let solo = project.any_solo();
    let audible: Vec<_> = (0..project.tracks.len())
        .map(|i| project.track_sounds(i, solo))
        .collect();
    let channels = active_channels(project, &audible);
    let mut placed: Vec<_> = project
        .clips
        .iter()
        .filter(|clip| clip.pitch_cents == 0 && !clip.reverse)
        .filter_map(|clip| {
            let (source, span) = placement(project, library, clip, *channels.get(clip.track)?)?;
            Some(Candidate {
                source: reference_source(project, library, source)?,
                span,
                inverted: project.tracks[clip.track].polarity_inverted,
            })
        })
        .collect();
    placed.sort_by_key(|c| (std::cmp::Reverse(c.span[1] - c.span[0]), c.span[0]));
    placed.truncate(MAX_REFERENCES);
    placed
}

fn verify(
    project: &Project,
    library: &Library,
    pcm: &Pcm,
    events: &mut ExternalEvents,
    cancel: &AtomicBool,
) -> Result<(), String> {
    let per_tick = frames_per_tick_at(pcm.sample_rate, project.bpm);
    for candidate in candidates(project, library) {
        if cancel.load(Ordering::Acquire) {
            return Err("Video export cancelled.".into());
        }
        let tick = candidate.span[0];
        let start = (f64::from(tick) * per_tick).round() as usize;
        if let Some(sound) = verified_sound(library, candidate, pcm, start) {
            let end = ((start + pcm.sample_rate as usize * SECONDS as usize) as f64 / per_tick)
                .round() as u32;
            insert_window(events, tick, end, sound);
        }
    }
    Ok(())
}

fn mix_window(pcm: &Pcm, start: usize) -> Option<Vec<f32>> {
    let channels = usize::from(pcm.channels);
    let frames = pcm.sample_rate as usize * SECONDS as usize;
    let end = start.checked_add(frames)?;
    let samples = pcm
        .samples
        .get(start.checked_mul(channels)?..end.checked_mul(channels)?)?;
    Some(spectrum::downmix(samples, pcm.channels, [true; 2]))
}

fn verified_sound(
    library: &Library,
    candidate: Candidate,
    pcm: &Pcm,
    start: usize,
) -> Option<super::SoundEvidence> {
    let mix = mix_window(pcm, start)?;
    let (mut reference, rate) = spectrum::read_source(library, candidate.source)?;
    let confidence = nature_confidence(&reference, rate)?;
    if candidate.inverted {
        for sample in &mut reference {
            *sample = -*sample;
        }
    }
    if !matches_audio(&reference, &mix) {
        return None;
    }
    let mut sound = classify(&mix, pcm.sample_rate, true)?;
    super::super::director::strengthen_nature(&mut sound, confidence);
    Some(sound)
}

// Do not promote an isolated transient, even if it matches the WAV.
fn nature_confidence(reference: &[f32], rate: u32) -> Option<f32> {
    let confidence = classify(reference, rate, true)?.events[0];
    if !confidence.is_finite() || confidence < CONFIDENCE {
        return None;
    }
    (sustained(reference) && broadband(reference)).then_some(confidence)
}

// Two instruments can share loud harmonics without sharing a recording.
// Check the effective number of bins in the same high-passed signal used
// for matching. A pair of steady sinusoids occupies only a few Hann bins.
fn broadband(reference: &[f32]) -> bool {
    if reference.len() / 16 < spectrum::SIZE + 2 {
        return false;
    }
    let mut wide = 0;
    for frame in reference.chunks_exact(reference.len() / 16) {
        let differences: [f32; spectrum::SIZE] =
            std::array::from_fn(|i| frame[i] - 2.0 * frame[i + 1] + frame[i + 2]);
        let (re, im) = spectrum::transform(&differences);
        let mut total = 0.0;
        let mut squares = 0.0;
        for i in 1..=spectrum::SIZE / 2 {
            let power = f64::from(re[i] * re[i] + im[i] * im[i]);
            total += power;
            squares += power * power;
        }
        if total * total > 6.0 * squares {
            wide += 1;
        }
    }
    wide >= 8
}

// The deviation of the high-frequency block RMS must be at most half its mean.
fn sustained(reference: &[f32]) -> bool {
    if reference.len() < 64 * 3 {
        return false;
    }
    let mut total = 0.0;
    let mut squares = 0.0;
    let mut count = 0;
    for block in reference.chunks_exact(reference.len() / 64) {
        let power = block
            .windows(3)
            .map(|p| f64::from(p[0] - 2.0 * p[1] + p[2]).powi(2))
            .sum::<f64>();
        total += power.sqrt();
        squares += power;
        count += 1;
    }
    total > 0.0 && f64::from(count) * squares <= 1.25 * total * total
}

// Keep the verified interval intact. Splitting it at the old analysis boundary
// could make the onset shorter than a bar and suppress the cue.
fn insert_window(events: &mut ExternalEvents, first: u32, last: u32, sound: super::SoundEvidence) {
    let begin = events.partition_point(|(span, _)| span[1] <= first);
    let end = events.partition_point(|(span, _)| span[0] < last);
    let overlap = &events[begin..end];
    if overlap.is_empty() || overlap.iter().any(|(_, s)| s.events[0] >= CONFIDENCE) {
        return;
    }
    let ([a, _], left) = overlap[0];
    let ([_, b], right) = overlap[overlap.len() - 1];
    let replacement = [
        (a < first).then_some(([a, first], left)),
        Some(([first, last], sound)),
        (last < b).then_some(([last, b], right)),
    ];
    events.splice(begin..end, replacement.into_iter().flatten());
}

fn matches_audio(reference: &[f32], mix: &[f32]) -> bool {
    let seconds = SECONDS as usize;
    if reference.len() < seconds || mix.len() < seconds * 161 {
        return false;
    }
    let reference = reference.chunks_exact(reference.len() / seconds);
    let mix = mix.chunks_exact(mix.len() / seconds);
    // A fade can start quietly, but evidence from the end alone must not
    // move the cue back to the start. Require a match in both halves.
    let scores: Vec<_> = reference
        .zip(mix)
        .map(|(dry, wet)| alignment(dry, wet))
        .collect();
    scores[..2].iter().any(|&v| v >= 0.025)
        && scores[2..].iter().any(|&v| v >= 0.08)
        && scores.iter().filter(|&&v| v >= 0.08).count() >= 2
}

// Second differences reduce low-frequency masking. Compare the normalized
// correlation at the expected sample with eight deliberately wrong offsets.
// Each lag also has its double to reject a coincident sinusoid.
fn alignment(dry: &[f32], wet: &[f32]) -> f64 {
    let ratio = dry.len() as f64 / wet.len() as f64;
    let sample = |i: usize| {
        let pos = i as f64 * ratio;
        let k = pos as usize;
        let next = dry[(k + 1).min(dry.len() - 1)];
        dry[k] + (next - dry[k]) * pos.fract() as f32
    };
    let mut dot = [0.0_f64; 9];
    let (mut a, mut b) = (0.0_f64, 0.0_f64);
    for i in 80..wet.len() - 80 {
        let x = f64::from(sample(i - 1) - 2.0 * sample(i) + sample(i + 1));
        let diff = |j: usize| f64::from(wet[j - 1] - 2.0 * wet[j] + wet[j + 1]);
        a += x * x;
        b += diff(i).powi(2);
        for (sum, j) in dot.iter_mut().zip([
            i,
            i - 16,
            i + 16,
            i - 32,
            i + 32,
            i - 37,
            i + 37,
            i - 74,
            i + 74,
        ]) {
            *sum += x * diff(j);
        }
    }
    let shifted = dot[1..].iter().map(|s| s.abs()).fold(0., f64::max);
    if dot[0] > 2.0 * shifted && a * b > 0.0 {
        dot[0] / (a * b).sqrt()
    } else {
        0.0
    }
}
