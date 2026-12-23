//! Clip waveforms in the arrangement. A clip shows what it plays: the slice
//! of its sound from its trim start at the song's tempo and the speed of its
//! track's Pitch lane, mirrored when reversed, ending where the sound ends,
//! and shaped by its fades. The columns are read from the sound's peak tables
//! once per clip and zoom; each frame draws only the columns on screen.
use super::*;
use mixjam_techno::application::analysis::{
    ClipClock, ClipEnvelopeKey, WAVE_FLOOR, clip_fade_gain, clip_scaled_peak_range, clip_sound_span,
};
use mixjam_techno::application::{Fades, Peaks};

/// The shortest band below a clip's name that holds its waveform. A shorter
/// clip draws the waveform behind the name in a lighter tone instead.
const WAVE_BAND: f32 = 6.0;

/// What a clip's waveform depends on. Any change reads the columns again.
#[derive(Clone, PartialEq)]
pub(super) struct ClipWaveKey {
    sample_id: u32,
    offset_frames: u32,
    length_ticks: u32,
    reverse: bool,
    fades: Fades,
    /// The Pitch lane under the clip.
    clock: Option<Arc<ClipClock>>,
    /// Points per tick and source frames per tick, as bits.
    tick_width: u32,
    frames_per_tick: u64,
    /// Catalog replacement invalidates a table even if its address is reused.
    catalog_revision: u64,
    /// The peak tables' address within this catalog.
    peaks: usize,
}

impl ClipWaveKey {
    pub(super) fn new(
        clip: &Clip,
        peaks: &Arc<Peaks>,
        catalog_revision: u64,
        tick_width: f32,
        frames_per_tick: f64,
        clock: Option<Arc<ClipClock>>,
    ) -> Self {
        Self {
            sample_id: clip.sample_id,
            offset_frames: clip.offset_frames,
            length_ticks: clip.length_ticks,
            reverse: clip.reverse,
            fades: clip.fades,
            clock,
            tick_width: tick_width.to_bits(),
            frames_per_tick: frames_per_tick.to_bits(),
            catalog_revision,
            peaks: Arc::as_ptr(peaks) as usize,
        }
    }
}

/// One clip's waveform at one zoom.
pub(super) struct ClipWave {
    pub(super) key: ClipWaveKey,
    /// The one-point column, from the clip's left edge, where the sound
    /// starts: after the silence that leads a reversed clip longer than it.
    first: usize,
    /// The lowest and highest sample of each column from `first`, from -1 to
    /// 1 of the sound's own peak, after the fades.
    columns: Vec<[f32; 2]>,
}

impl ClipWave {
    pub(super) fn new(key: ClipWaveKey, peaks: &Peaks) -> Self {
        let tick_width = f64::from(f32::from_bits(key.tick_width));
        let frames_per_tick = f64::from_bits(key.frames_per_tick);
        if !tick_width.is_finite()
            || tick_width <= 0.0
            || !frames_per_tick.is_finite()
            || frames_per_tick <= 0.0
        {
            return Self {
                key,
                first: 0,
                columns: Vec::new(),
            };
        }
        let env_key = ClipEnvelopeKey {
            offset_frames: key.offset_frames,
            length_ticks: key.length_ticks,
            reverse: key.reverse,
            fades: key.fades,
            clock: key.clock.as_deref(),
        };
        let (start, end) = clip_sound_span(env_key, peaks.frames, frames_per_tick);
        if start >= end {
            return Self {
                key,
                first: 0,
                columns: Vec::new(),
            };
        }
        let first = (start * tick_width).floor() as usize;
        let last = (end * tick_width).ceil() as usize;
        let frames_per_point = frames_per_tick / tick_width;
        let scale = 1.0 / peaks.loudest().max(WAVE_FLOOR);
        let columns = (first..last)
            .map(|column| {
                let from = (column as f64 / tick_width).max(start);
                let to = ((column + 1) as f64 / tick_width).min(end);
                // The fade gains at the column's middle, as playback applies
                // them: the fade in from the clip's start, the fade out to the
                // sound's end.
                let gain = clip_fade_gain(key.fades, end, (from + to) / 2.0) * scale;
                clip_scaled_peak_range(
                    env_key,
                    peaks,
                    (from, to),
                    gain,
                    frames_per_tick,
                    frames_per_point,
                )
            })
            .collect();
        Self {
            key,
            first,
            columns,
        }
    }

    /// Paint the columns that `painter` shows inside `area`, one point each
    /// from `left`, centred on the area's middle.
    fn paint(&self, painter: &egui::Painter, area: Rect, left: f32, color: Color32) {
        let visible = painter.clip_rect().intersect(area);
        if !visible.is_positive() || self.columns.is_empty() {
            return;
        }
        let from = ((visible.left() - left).floor().max(0.0) as usize).max(self.first);
        let to = ((visible.right() - left).ceil().max(0.0) as usize)
            .min(self.first + self.columns.len());
        if from >= to {
            return;
        }
        let middle = area.center().y;
        let half = area.height() / 2.0;
        let mut mesh = egui::Mesh::default();
        mesh.reserve_vertices(2 * (to - from + 1));
        mesh.reserve_triangles(2 * (to - from));
        for column in from..to {
            let [low, high] = self.columns[column - self.first];
            let top = middle - high * half;
            let bottom = (middle - low * half).max(top + 1.0);
            // Each column's edges at its middle, with the first and last
            // reaching their outer edges.
            let x = left
                + column as f32
                + if column == self.first {
                    0.0
                } else if column + 1 == self.first + self.columns.len() {
                    1.0
                } else {
                    0.5
                };
            let index = mesh.vertices.len() as u32;
            mesh.colored_vertex(Pos2::new(x, top), color);
            mesh.colored_vertex(Pos2::new(x, bottom), color);
            if column > from {
                mesh.add_triangle(index - 2, index - 1, index);
                mesh.add_triangle(index - 1, index + 1, index);
            }
        }
        if to - from == 1 {
            // A single column still covers its point.
            let [top, bottom] = [mesh.vertices[0].pos, mesh.vertices[1].pos];
            mesh.add_colored_rect(
                Rect::from_min_max(top, Pos2::new(bottom.x + 1.0, bottom.y)),
                color,
            );
        }
        painter.add(mesh);
    }
}

/// What a clip draws below its name: its waveform, or a Step synth clip's
/// notes at `f32` points per tick.
#[derive(Clone, Copy)]
pub(super) enum ClipBody<'a> {
    Wave(&'a ClipWave),
    Notes(&'a ClipNotes, f32),
}

/// A Step synth clip's notes, which it draws instead of a waveform. Save
/// sequence keeps the pattern beside the WAV, so the notes are known: each
/// note lasts through its ties and its gate.
pub(super) struct ClipNotes {
    /// Each note's start and end in ticks from the clip's left edge, and its
    /// pitch in semitones.
    notes: Vec<(f64, f64, i8)>,
    /// The lowest and highest pitch drawn, at least an octave apart.
    low: f32,
    high: f32,
}

impl ClipNotes {
    /// The notes `clip` plays of a sound rendered from `pattern` with
    /// `frames_per_step` source frames per sixteenth and `sound_frames`
    /// frames in all, at `frames_per_tick` source frames per song tick and
    /// the speed of the Pitch lane's `clock`.
    pub(super) fn new(
        clip: &Clip,
        clock: Option<&ClipClock>,
        pattern: &StepSynthState,
        frames_per_step: f64,
        frames_per_tick: f64,
        sound_frames: f64,
    ) -> Self {
        let mut notes = Vec::new();
        if frames_per_step > 0.0 && frames_per_tick > 0.0 {
            let envelope = ClipEnvelopeKey::of(clip, clock);
            let offset = f64::from(clip.offset_frames);
            let sound = (sound_frames - offset).max(0.0) / frames_per_tick;
            let tick = |step: f64| (step * frames_per_step - offset) / frames_per_tick;
            for note in pattern.notes() {
                let (from, to) = (tick(note.start).max(0.0), tick(note.end).min(sound));
                let (from, to) = (envelope.tick_of(from), envelope.tick_of(to));
                // Reversed, the clip ends with the sound.
                let (start, end) = if clip.reverse { (to, from) } else { (from, to) };
                if start < end {
                    notes.push((start, end, note.note));
                }
            }
        }
        let (low, high) = notes.iter().fold((i8::MAX, i8::MIN), |(low, high), note| {
            (low.min(note.2), high.max(note.2))
        });
        let (low, high) = if notes.is_empty() {
            (0.0, 0.0)
        } else {
            (f32::from(low), f32::from(high))
        };
        let middle = (low + high) / 2.0;
        let half = ((high - low) / 2.0).max(6.0);
        Self {
            notes,
            low: middle - half,
            high: middle + half,
        }
    }

    /// Paint the notes below the clip's name, `tick_width` points per tick
    /// from the clip's left edge: higher notes higher up.
    pub(super) fn paint(
        &self,
        painter: &egui::Painter,
        rect: Rect,
        name_bottom: f32,
        tick_width: f32,
        category: Color32,
    ) {
        let (clipped, area, color) = clip_band(painter, rect, name_bottom, category, 1.0);
        let thick = (area.height() / 6.0).clamp(2.0, 4.0);
        for &(start, end, note) in &self.notes {
            let left = rect.left() + start as f32 * tick_width;
            let right = rect.left() + end as f32 * tick_width;
            if right < clipped.clip_rect().left() || left > clipped.clip_rect().right() {
                continue;
            }
            let share = (f32::from(note) - self.low) / (self.high - self.low);
            let y = area.bottom() - thick - share * (area.height() - thick);
            // A gap between notes that follow each other.
            let right = (right - 1.0).max(left + 1.5);
            clipped.rect_filled(
                Rect::from_min_max(Pos2::new(left, y), Pos2::new(right, y + thick)),
                1.0,
                color,
            );
        }
    }
}

/// A darker tone of a category color, for a waveform over its fill.
fn tone(color: Color32, keep: f32) -> Color32 {
    let scale = |channel: u8| (f32::from(channel) * keep).round() as u8;
    Color32::from_rgb(scale(color.r()), scale(color.g()), scale(color.b()))
}

/// Paint a clip's waveform below its name. `name_bottom` is where the name's
/// text ends. A lane too short for a band below the name draws the waveform
/// behind it in a lighter tone, so the name stays readable.
pub(super) fn paint_clip_wave(
    painter: &egui::Painter,
    rect: Rect,
    name_bottom: f32,
    wave: &ClipWave,
    category: Color32,
) {
    let (clipped, area, color) = clip_band(painter, rect, name_bottom, category, 0.0);
    wave.paint(&clipped, area, rect.left(), color);
}

/// Both clip styles share the name clearance and the fallback color.
/// Notes need a one-point inset when drawn below the name.
fn clip_band(
    painter: &egui::Painter,
    rect: Rect,
    name_bottom: f32,
    category: Color32,
    note_inset: f32,
) -> (egui::Painter, Rect, Color32) {
    let inner = rect.shrink2(Vec2::new(2.0, 2.0));
    let band = Rect::from_min_max(Pos2::new(inner.left(), name_bottom), inner.max);
    let (area, color) = if band.height() >= WAVE_BAND {
        (
            band.shrink2(Vec2::new(0.0, note_inset)),
            tone(category, 0.55),
        )
    } else {
        (inner.shrink2(Vec2::new(0.0, 1.0)), tone(category, 0.82))
    };
    let clipped = painter.with_clip_rect(painter.clip_rect().intersect(inner));
    (clipped, area, color)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mixjam_techno::application::{Fade, FadeCurve, Pcm};

    /// One second of a rising ramp: each frame is louder than the one before.
    fn ramp() -> Arc<Peaks> {
        let frames = 44_100;
        Arc::new(Peaks::from_pcm(&Pcm {
            sample_rate: 44_100,
            channels: 1,
            samples: (0..frames).map(|f| f as f32 / frames as f32).collect(),
        }))
    }

    fn clip(length_ticks: u32, offset_frames: u32, reverse: bool) -> Clip {
        Clip {
            id: 1,
            sample_id: 1,
            track: 0,
            start_tick: 0,
            length_ticks,
            offset_frames,
            gain: 1.0,
            fades: Fades::default(),
            pitch_cents: 0,
            reverse,
        }
    }

    /// 100 source frames per tick and two points per tick.
    fn wave(clip: &Clip, peaks: &Arc<Peaks>) -> ClipWave {
        ClipWave::new(ClipWaveKey::new(clip, peaks, 0, 2.0, 100.0, None), peaks)
    }

    #[test]
    fn a_new_catalog_rebuilds_a_waveform_when_the_peak_address_is_reused() {
        let clip = clip(200, 0, false);
        let mut peaks = ramp();
        let address = Arc::as_ptr(&peaks);
        let mut cached = wave(&clip, &peaks);
        // Replace the table in place to model a new catalog whose allocation
        // reuses the old table's address, without relying on allocator behavior.
        *Arc::get_mut(&mut peaks).unwrap() = Peaks::from_pcm(&Pcm {
            sample_rate: 44_100,
            channels: 1,
            samples: vec![-0.5; 44_100],
        });
        assert_eq!(Arc::as_ptr(&peaks), address);
        let key = ClipWaveKey::new(&clip, &peaks, 1, 2.0, 100.0, None);
        if cached.key != key {
            cached = ClipWave::new(key, &peaks);
        }
        assert!(
            cached.columns.iter().all(|[_, high]| *high < 0.0),
            "The new catalog's negative waveform must replace the old positive waveform."
        );
    }

    #[test]
    fn a_waveform_starts_at_the_trim_and_ends_with_the_sound() {
        let peaks = ramp();
        // 441 ticks of sound; the clip is 600 ticks long.
        let whole = wave(&clip(600, 0, false), &peaks);
        assert_eq!(whole.first, 0);
        assert_eq!(whole.columns.len(), 882);
        let trimmed = wave(&clip(600, 22_050, false), &peaks);
        assert_eq!(trimmed.columns.len(), 441);
        // The trimmed clip starts halfway up the ramp.
        assert!((trimmed.columns[0][1] - 0.5).abs() < 0.02);
        assert!(whole.columns[0][1] < 0.02);
    }

    #[test]
    fn a_reversed_waveform_mirrors_the_slice_and_leads_with_silence() {
        let peaks = ramp();
        let forward = wave(&clip(200, 0, false), &peaks);
        let reversed = wave(&clip(200, 0, true), &peaks);
        assert_eq!(forward.columns.len(), reversed.columns.len());
        let count = forward.columns.len();
        for column in [0, 100, count - 1] {
            let mirror = count - 1 - column;
            assert!(
                (forward.columns[column][1] - reversed.columns[mirror][1]).abs() < 0.01,
                "{column}"
            );
        }
        // A reversed clip longer than its sound ends with it.
        let long = wave(&clip(600, 0, true), &peaks);
        assert_eq!(long.first, 2 * (600 - 441));
        assert_eq!(long.first + long.columns.len(), 1200);
        assert!(long.columns[0][1] > 0.95);
    }

    #[test]
    fn fades_shape_the_waveform_to_silence_at_their_ends() {
        let peaks = Arc::new(Peaks::from_pcm(&Pcm {
            sample_rate: 44_100,
            channels: 1,
            samples: vec![0.5; 44_100],
        }));
        let mut faded = clip(400, 0, false);
        faded.fades = Fades {
            fade_in: Fade {
                ticks: 100,
                curve: FadeCurve::Linear,
            },
            fade_out: Fade {
                ticks: 100,
                curve: FadeCurve::Linear,
            },
        };
        let wave = wave(&faded, &peaks);
        let heights: Vec<f32> = wave.columns.iter().map(|[_, high]| *high).collect();
        assert!(heights[0] < 0.01);
        assert!((heights[100] - 0.5).abs() < 0.01, "{}", heights[100]);
        assert!((heights[400] - 1.0).abs() < 0.01);
        assert!(heights[heights.len() - 1] < 0.01);
    }

    /// A one-bar pattern: the source pitch on the first step and a fifth up
    /// on the fifth, read at 100 source frames per step and 10 per tick, so
    /// each step is 10 ticks.
    /// Held, each note is tied through the steps before the next one.
    fn notes(clip: &Clip, held: bool) -> Vec<(f64, f64, i8)> {
        notes_under(clip, None, held)
    }

    fn notes_under(clip: &Clip, clock: Option<&ClipClock>, held: bool) -> Vec<(f64, f64, i8)> {
        let fill = if held { Step::tie() } else { Step::default() };
        let mut steps = vec![fill; 64];
        steps[0] = Step::note(0);
        steps[4] = Step::note(7);
        let pattern = StepSynthState {
            steps,
            ..StepSynthState::default()
        };
        ClipNotes::new(clip, clock, &pattern, 100.0, 10.0, 1600.0).notes
    }

    /// The clock of `clip` under a Pitch lane.
    fn clock(clip: &Clip, pitch: &[(u32, f32)]) -> Option<Arc<ClipClock>> {
        let lane: Vec<_> = pitch
            .iter()
            .map(|&(tick, value)| automation::Point { tick, value })
            .collect();
        ClipClock::new(&lane, clip.start_tick, clip.length_ticks).map(Arc::new)
    }

    #[test]
    fn a_waveform_under_a_pitch_lane_covers_the_ticks_that_the_sound_plays() {
        let peaks = ramp();
        let pitched = |clip: &Clip, pitch: &[(u32, f32)]| {
            let key = ClipWaveKey::new(clip, &peaks, 0, 2.0, 100.0, clock(clip, pitch));
            ClipWave::new(key, &peaks)
        };
        // An octave down, 441 ticks of sound last 882.
        let slowed = pitched(&clip(1000, 0, false), &[(0, -1200.0)]);
        assert_eq!((slowed.first, slowed.columns.len()), (0, 1764));
        assert!((slowed.columns[882][1] - 0.5).abs() < 0.02);
        // Reversed, the silence that leads it is shorter.
        let reversed = pitched(&clip(1000, 0, true), &[(0, -1200.0)]);
        assert_eq!((reversed.first, reversed.columns.len()), (236, 1764));
        assert!(reversed.columns[0][1] > 0.95);
        // An octave up, the sound ends in half the ticks.
        let sped_up = pitched(&clip(1000, 0, false), &[(0, 1200.0)]);
        assert_eq!(sped_up.columns.len(), 441);
        // A lane that rests at 0 under the clip changes nothing.
        let rests = [(0, 0.0), (1000, 0.0), (1001, -1200.0)];
        let flat = pitched(&clip(1000, 0, false), &rests);
        let plain = wave(&clip(1000, 0, false), &peaks);
        assert!(flat.key == plain.key);
        assert_eq!(flat.columns, plain.columns);
    }

    #[test]
    fn step_synth_notes_under_a_pitch_lane_last_as_long_as_they_sound() {
        let long = clip(400, 0, false);
        let slow = clock(&long, &[(0, -1200.0)]);
        let rounded = |clip: &Clip| -> Vec<(i64, i64, i8)> {
            notes_under(clip, slow.as_deref(), true)
                .into_iter()
                .map(|(start, end, note)| (start.round() as i64, end.round() as i64, note))
                .collect()
        };
        assert_eq!(rounded(&long), [(0, 80, 0), (80, 320, 7)]);
        assert_eq!(rounded(&clip(400, 0, true)), [(320, 400, 0), (80, 320, 7)]);
    }

    #[test]
    fn a_step_synth_clip_holds_each_note_through_its_ties_and_mirrors_when_reversed() {
        assert_eq!(
            notes(&clip(160, 0, false), true),
            vec![(0.0, 40.0, 0), (40.0, 160.0, 7)]
        );
        assert_eq!(
            notes(&clip(160, 0, false), false),
            vec![(0.0, 10.0, 0), (40.0, 50.0, 7)],
            "Without ties each note lasts one step."
        );
        assert_eq!(
            notes(&clip(160, 0, true), true),
            vec![(120.0, 160.0, 0), (0.0, 120.0, 7)]
        );
        // A trimmed start moves the notes left; the sound ends before a
        // longer clip does.
        assert_eq!(
            notes(&clip(400, 200, false), true),
            vec![(0.0, 20.0, 0), (20.0, 140.0, 7)]
        );
        // A clip shorter than the pattern shows only what it plays.
        assert_eq!(notes(&clip(30, 0, false), true), vec![(0.0, 30.0, 0)]);
    }

    #[test]
    fn empty_or_invalid_zoom_waveforms_produce_no_columns_forward_or_reversed() {
        let peaks = ramp();
        for reverse in [false, true] {
            let trimmed_past_end = clip(256, 44_100, reverse);
            // A non-integer pixel span (256 * 0.3 = 76.8) must not add a phantom column.
            let key = ClipWaveKey::new(&trimmed_past_end, &peaks, 0, 0.3, 100.0, None);
            assert!(ClipWave::new(key, &peaks).columns.is_empty());
            for bad_width in [0.0, -1.0, f32::NAN, f32::INFINITY] {
                let bad_key =
                    ClipWaveKey::new(&clip(256, 0, reverse), &peaks, 0, bad_width, 100.0, None);
                assert!(ClipWave::new(bad_key, &peaks).columns.is_empty());
            }
        }
    }
}
