//! The five drum kits share a trigger scheduler and a stereo bus. Everything
//! is prepared off the device thread, including optional user sample layers.
use super::{BAR_STEPS, Note, Pcm, SYNTH_SAMPLE_RATE, Step, StepSynthState, gcd, random, schedule};

mod analog;
mod digital;
mod edits;
mod hybrid;
mod kits;
mod model;
mod primitives;
#[cfg(test)]
mod tests;
mod voice;

pub use edits::DrumEdit;
pub use kits::{DrumKitKind, VoiceId};
pub use model::{DrumBus, DrumState, DrumStep, DrumVoiceState};
pub(super) use primitives::LinearGlide;
use voice::{Bus, Voice};

const MAX_LOOP: usize = 16 * BAR_STEPS;

/// Include every declared cycle in the period, even with its row muted.
/// Stop as soon as the least common multiple exceeds sixteen bars.
pub(super) fn sequence_steps(kit: &DrumState, length: usize, aligned: usize) -> usize {
    let cycles = kit.voices.iter().filter_map(|v| v.cycle_length);
    let longest = length.max(usize::from(cycles.clone().max().unwrap_or(1)));
    if aligned > MAX_LOOP {
        return longest.next_multiple_of(BAR_STEPS);
    }
    let mut period = aligned;
    for cycle in cycles {
        let n = usize::from(cycle.max(1));
        period = period / gcd(period, n) * n;
        if period > MAX_LOOP {
            // Even when a full repeat will not fit, every active step must
            // have at least one chance to play.
            return longest.next_multiple_of(aligned);
        }
    }
    period
}

#[derive(Clone, Copy)]
struct Hit {
    frame: usize,
    row: usize,
    velocity: f64,
    accent: bool,
}

fn hits(state: &StepSynthState, kit: &DrumState, rate: u32) -> Vec<Hit> {
    let count = state.sequence_steps();
    let frames = state.frames_per_step(f64::from(rate));
    let end = (frames * count as f64).round() as usize;
    let mut all = Vec::new();
    for (row, voice) in kit.voices.iter().enumerate() {
        let cycle = usize::from(voice.cycle_length.unwrap_or(state.length).max(1));
        for index in 0..count {
            let at = index % cycle;
            let hit = voice.steps[at];
            let key = row * super::STEPS + at;
            if !hit.trigger || !random::plays(state.pattern_seed, key, hit.probability) {
                continue;
            }
            let step = Step::from(hit);
            let main = schedule::onset(state, index, step, frames);
            for attack in schedule::attacks(state, index, step, main) {
                let frame = (frames * attack.start).round() as usize;
                if frame < end {
                    all.push(Hit {
                        row,
                        frame,
                        velocity: f64::from(hit.velocity) * 0.01 * attack.level,
                        accent: hit.accent,
                    });
                }
            }
        }
    }
    order_hits(&mut all);
    all
}

fn order_hits(all: &mut Vec<Hit>) {
    // A simultaneous choke group uses roster order, just like live triggers.
    all.sort_by_key(|hit| (hit.frame, hit.row));
    // Keep the later step on a single row. Two starts on that frame would
    // turn a fresh one-shot into a retrigger and skip its attack fade.
    all.dedup_by(|later, first| {
        let same = (later.frame, later.row) == (first.frame, first.row);
        if same {
            std::mem::swap(later, first);
        }
        same
    });
}

fn audible(voice: &DrumVoiceState, any_solo: bool) -> bool {
    !voice.mute && (!any_solo || voice.solo)
}

/// The arrangement paints saved Step synth sounds as short drum strokes.
pub(super) fn notes(state: &StepSynthState, kit: &DrumState) -> Vec<Note> {
    let solo = kit.voices.iter().any(|v| v.solo);
    let scale = state.frames_per_step(f64::from(SYNTH_SAMPLE_RATE));
    let end = state.sequence_steps() as f64;
    hits(state, kit, SYNTH_SAMPLE_RATE)
        .into_iter()
        .filter(|hit| audible(&kit.voices[hit.row], solo))
        .map(|hit| {
            let start = hit.frame as f64 / scale;
            Note {
                start,
                end: (start + 0.5).min(end),
                note: hit.row as i8,
                gain: hit.velocity,
                accent: hit.accent,
                slide_in: false,
            }
        })
        .collect()
}

struct Channel {
    row: usize,
    pan: [f64; 2],
    voice: Voice,
}

impl Channel {
    fn new(kit: &DrumState, row: usize, rate: u32) -> Result<Self, String> {
        let settings = &kit.voices[row];
        let sample = settings
            .sample
            .as_ref()
            .filter(|_| settings.blend > 0.0)
            .map(|path| super::read_source(path))
            .transpose()
            .map_err(|error| {
                format!(
                    "Cannot load the {} sample. {error}",
                    kit.kit.voice_name(row)
                )
            })?;
        Ok(Self {
            row,
            pan: primitives::pan(settings.pan),
            voice: Voice::new(kit.kit, row, settings, sample, rate),
        })
    }

    fn strike(&mut self, kit: DrumKitKind, hit: Hit) {
        if self.row == hit.row {
            self.voice.trigger(hit.velocity, hit.accent);
        } else if kit.chokes(hit.row, self.row) {
            self.voice.choke();
        }
    }
}

struct Engine<'a> {
    kit: &'a DrumState,
    channels: Vec<Channel>,
    bus: Bus,
}

impl<'a> Engine<'a> {
    fn new(
        kit: &'a DrumState,
        rate: u32,
        rows: impl Iterator<Item = usize>,
    ) -> Result<Self, String> {
        let channels = rows
            .map(|row| Channel::new(kit, row, rate))
            .collect::<Result<_, _>>()?;
        Ok(Self {
            kit,
            channels,
            bus: Bus::new(kit.kit, &kit.bus, rate),
        })
    }

    fn pass(&mut self, hits: &[Hit], samples: &mut [f32]) {
        let mut pending = hits.iter().peekable();
        for (frame, dst) in samples.as_chunks_mut::<2>().0.iter_mut().enumerate() {
            while let Some(hit) = pending.next_if(|h| h.frame == frame) {
                for channel in &mut self.channels {
                    channel.strike(self.kit.kit, *hit);
                }
            }
            let mut sum = [0.0; 2];
            for channel in &mut self.channels {
                let [left, right] = channel.voice.tick(&self.kit.bus);
                sum[0] += left * channel.pan[0];
                sum[1] += right * channel.pan[1];
            }
            *dst = self.bus.tick(sum);
        }
    }
}

pub(super) fn render_loop(
    state: &StepSynthState,
    kit: &DrumState,
    rate: u32,
    frames: usize,
) -> Result<Pcm, String> {
    let triggers = hits(state, kit, rate);
    let solo = kit.voices.iter().any(|v| v.solo);
    let rows = (0..kit.voices.len()).filter(|&row| {
        audible(&kit.voices[row], solo) && triggers.iter().any(|hit| hit.row == row)
    });
    let mut engine = Engine::new(kit, rate, rows)?;
    let mut samples = vec![0.0; frames * 2];
    // Warm the voices and bus with the exact same trigger decisions. A
    // one-shot distinguishes a fresh voice from an active restart. Its
    // first attack can lie one frame before the seam, so warm that restart
    // as well before keeping the last pass.
    engine.pass(&triggers, &mut samples);
    if matches!(
        kit.kit,
        DrumKitKind::TwinEngine | DrumKitKind::GrayGhost | DrumKitKind::DustyMosaic
    ) {
        engine.pass(&triggers, &mut samples);
    }
    engine.pass(&triggers, &mut samples);
    Ok(Pcm {
        sample_rate: rate,
        channels: 2,
        samples,
    })
}

pub(super) fn audition(
    kit: &DrumState,
    row: usize,
    rate: u32,
    frames: usize,
) -> Result<Pcm, String> {
    if row >= kit.voices.len() {
        return Err("Choose a voice in the current drum kit.".into());
    }
    let mut engine = Engine::new(kit, rate, std::iter::once(row))?;
    let mut samples = vec![0.0; frames * 2];
    let hit = Hit {
        row,
        frame: 0,
        velocity: 1.0,
        accent: false,
    };
    engine.pass(&[hit], &mut samples);
    Ok(Pcm {
        sample_rate: rate,
        channels: 2,
        samples,
    })
}
