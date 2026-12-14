//! The Inspector's clip pages: one clip, and several clips together.
use super::cards::{card, row, row_label, sound_cards, values};
use super::sound::{Fields, Sound};
use super::*;
use crate::controls::{NumberField, number_field};
use mixjam_techno::application::{MAX_TICKS, TICKS_PER_BEAT};

impl MixJamApp {
    pub(in super::super) fn clip_page(&mut self, ui: &mut egui::Ui, id: u64) {
        let project = self.session.project();
        let Some(clip) = project.clips.iter().find(|clip| clip.id == id).cloned() else {
            return;
        };
        let sample = self.session.library().sample_by_id(clip.sample_id).cloned();
        let place = format!(
            "{}  ·  Track {}",
            bars_text(clip.start_tick, clip.start_tick + clip.length_ticks),
            clip.track + 1
        );
        let Some(sample) = sample else {
            let name = self
                .session
                .missing_sample(clip.sample_id)
                .map(|missing| missing.name.clone());
            title(
                ui,
                name.as_deref().unwrap_or("Missing sound"),
                &["Missing sound", &place],
            );
            note(
                ui,
                "The sound's file is not in the libraries, so the clip plays silence. Locate \
                 the file to hear it again; every clip of the sound follows.",
            );
            let response = ui.button("Locate the sound…");
            if name_control(response, &format!("{CLIP} locate sound"))
                .hover_hint(
                    "Choose the sound's audio file. Import details in the status bar list \
                     every missing sound.",
                )
                .clicked()
            {
                self.resolve_missing_sample(clip.sample_id);
            }
            return;
        };
        title(ui, &sample.name, &[group_label(&sample.group_name), &place]);
        let bpm = self
            .session
            .project()
            .sample_playback_bpm(sample.id, sample.source_bpm);
        let mut next = clip.clone();
        self.clip_picture(ui, &clip, &sample, bpm, &mut next.fades);

        let mut sound = Sound::of(&next);
        let rooms = [
            clip.length_ticks.saturating_sub(next.fades.fade_out.ticks),
            clip.length_ticks.saturating_sub(next.fades.fade_in.ticks),
        ];
        let (touched, mut discrete) = sound_cards(ui, &mut sound, Fields::default(), rooms);
        let edited = sound.for_clip(&next, touched);
        next.gain = edited.gain;
        next.fades = edited.fades;
        next.pitch_cents = edited.pitch_cents;
        next.reverse = edited.reverse;
        position_card(ui, &mut next, &sample, bpm, &mut discrete);

        if next != clip {
            let command = EditCommand::SetClip {
                id,
                start_tick: next.start_tick,
                gain: next.gain,
                offset_frames: next.offset_frames,
                length_ticks: next.length_ticks,
                fades: next.fades,
                pitch_cents: next.pitch_cents,
                reverse: next.reverse,
            };
            self.apply_clip_edit(ui, command, discrete);
        }
    }

    pub(in super::super) fn clips_page(&mut self, ui: &mut egui::Ui, count: usize) {
        let clips: Vec<_> = self
            .session
            .project()
            .clips
            .iter()
            .filter(|clip| self.selection.clips.contains(&clip.id))
            .collect();
        let Some(first) = clips.first() else {
            return;
        };
        let mut sound = Sound::of(first);
        let mut mixed = Fields::default();
        let mut start = first.start_tick;
        let mut end = 0;
        let mut longest = 0;
        let mut tracks = BTreeSet::new();
        for clip in &clips {
            start = start.min(clip.start_tick);
            end = end.max(clip.start_tick + clip.length_ticks);
            longest = longest.max(clip.length_ticks);
            tracks.insert(clip.track);
            mixed.observe(sound, Sound::of(clip));
        }
        title(
            ui,
            &format!("{count} clips"),
            &[&format!(
                "{}  ·  {} {}",
                bars_text(start, end),
                tracks.len(),
                if tracks.len() == 1 { "track" } else { "tracks" }
            )],
        );
        // A shared edit can use the longest clip. The backend fits each fade.
        let (touched, discrete) = sound_cards(ui, &mut sound, mixed, [longest, longest]);
        let command = (touched != Fields::default()).then(|| {
            EditCommand::SetClipSounds(
                clips
                    .iter()
                    .map(|clip| sound.for_clip(clip, touched))
                    .collect(),
            )
        });
        self.category_counts(ui, clips);
        if let Some(command) = command {
            self.apply_clip_edit(ui, command, discrete);
        }
        note(
            ui,
            "A change above sets every selected clip, as one undo step; a dash marks a value \
             that differs between them. Drag any clip to move them together; Delete removes \
             them all.",
        );
    }

    fn apply_clip_edit(&mut self, ui: &egui::Ui, command: EditCommand, discrete: bool) {
        let result = if discrete {
            self.session.edit_discrete(command)
        } else {
            self.session.edit(command)
        };
        self.apply(result);
        ui.ctx().request_repaint();
    }
}

fn position_card(
    ui: &mut egui::Ui,
    next: &mut Clip,
    sample: &Sample,
    bpm: f64,
    discrete: &mut bool,
) {
    section_heading(ui, "Position");
    let rows = card(ui, 3);
    let at = row(rows, 0);
    row_label(ui, at, "Start");
    let mut bar = f64::from(next.start_tick) / f64::from(TICKS_PER_BAR) + 1.0;
    if number_field(
        ui,
        values(at),
        NumberField {
            name: &format!("{CLIP} start (bar)"),
            range: 1.0..=(f64::from(MAX_TICKS - next.length_ticks) / f64::from(TICKS_PER_BAR)
                + 1.0),
            speed: 1.0 / 16.0,
            affixes: ("bar ", ""),
            mixed: false,
            hint: "The bar the clip starts on; 1.5 is halfway through bar 1. Its lane stays \
                   the same.",
        },
        &mut bar,
        discrete,
    ) {
        next.start_tick = ((bar - 1.0) * f64::from(TICKS_PER_BAR)).round().max(0.0) as u32;
    }
    let at = row(rows, 1);
    row_label(ui, at, "Length");
    let mut bars = f64::from(next.length_ticks) / f64::from(TICKS_PER_BAR);
    let unit = if bars == 1.0 { " bar" } else { " bars" };
    if number_field(
        ui,
        values(at),
        NumberField {
            name: &format!("{CLIP} length (bars)"),
            range: 1.0 / f64::from(TICKS_PER_BAR)
                ..=f64::from(MAX_TICKS - next.start_tick) / f64::from(TICKS_PER_BAR),
            speed: 1.0 / 16.0,
            affixes: ("", unit),
            mixed: false,
            hint: "The clip's length in bars. A clip longer than its sound plays silence \
                   after it.",
        },
        &mut bars,
        discrete,
    ) {
        next.length_ticks = (bars * f64::from(TICKS_PER_BAR)).round().max(1.0) as u32;
        next.fades = next.fades.fit(next.length_ticks);
    }
    let at = row(rows, 2);
    row_label(ui, at, "Trim start");
    // The trim is a count of source frames; beats at the song's tempo
    // read like the clip's other times.
    let frames_per_beat = view::frames_per_tick(sample, bpm) * f64::from(TICKS_PER_BEAT);
    if frames_per_beat > 0.0 {
        let mut beats = f64::from(next.offset_frames) / frames_per_beat;
        let last = f64::from(sample.frame_count.saturating_sub(1)) / frames_per_beat;
        let unit = if beats == 1.0 { " beat" } else { " beats" };
        if number_field(
            ui,
            values(at),
            NumberField {
                name: &format!("{CLIP} trim start (beats)"),
                range: 0.0..=last,
                speed: 1.0 / 16.0,
                affixes: ("", unit),
                mixed: false,
                hint: "How much of the sound's start the clip skips, in beats at the \
                       song's tempo. The clip stays where it is.",
            },
            &mut beats,
            discrete,
        ) {
            next.offset_frames = ((beats * frames_per_beat).round().max(0.0) as u32)
                .min(sample.frame_count.saturating_sub(1));
        }
    }
}

/// "Bar 3" or "Bars 3 to 6" for a span of ticks.
fn bars_text(start: u32, end: u32) -> String {
    let (first, last) = bar_span(start, end);
    if first == last {
        format!("Bar {first}")
    } else {
        format!("Bars {first} to {last}")
    }
}
