//! Pure beat and bar clock derived from song ticks and section bookmarks.
use crate::engine::{Section, TICKS_PER_BAR, TICKS_PER_BEAT};
use serde::{Deserialize, Serialize};

/// Exact musical position of a timeline tick within its beat, bar, and section.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BeatClock {
    pub tick: u32,
    pub bpm: f64,
    pub bar_index: u32,
    pub beat_in_bar: u8,
    pub beat_phase: f32,
    pub bar_phase: f32,
    pub section_index: Option<usize>,
    pub section_name: Option<String>,
    #[serde(default)]
    pub has_sections: bool,
    #[serde(default)]
    pub section_start_bar: Option<f32>,
    #[serde(default)]
    pub next_section_bar: Option<f32>,
    #[serde(default)]
    pub song_end_bar: Option<f32>,
    #[serde(default)]
    pub opening_fade_bars: f32,
    #[serde(default)]
    pub closing_fade_bars: f32,
}

impl Default for BeatClock {
    fn default() -> Self {
        Self::from_tick(0, crate::engine::SOURCE_BPM, &[])
    }
}

impl BeatClock {
    /// Attach the song's total length and clip fade envelopes, in bars.
    pub fn with_song_bounds(
        mut self,
        song_end_bar: Option<f32>,
        opening_fade_bars: f32,
        closing_fade_bars: f32,
    ) -> Self {
        self.song_end_bar = song_end_bar;
        self.opening_fade_bars = opening_fade_bars.max(0.0);
        self.closing_fade_bars = closing_fade_bars.max(0.0);
        self
    }

    /// The beat clock between ticks: the phases go on smoothly within a tick.
    pub fn from_ticks(ticks: f64, bpm: f64, sections: &[Section]) -> Self {
        let ticks = ticks.clamp(0.0, f64::from(u32::MAX));
        let mut clock = Self::from_tick(ticks as u32, bpm, sections);
        let within_bar = ticks - f64::from(clock.bar_index) * f64::from(TICKS_PER_BAR);
        let within_beat = within_bar.rem_euclid(f64::from(TICKS_PER_BEAT));
        clock.beat_phase = (within_beat / f64::from(TICKS_PER_BEAT)) as f32;
        clock.bar_phase = (within_bar / f64::from(TICKS_PER_BAR)) as f32;
        clock
    }

    /// Compute the beat clock at `tick` for `bpm` and `sections`.
    pub fn from_tick(tick: u32, bpm: f64, sections: &[Section]) -> Self {
        let bar_index = tick / TICKS_PER_BAR;
        let tick_in_bar = tick % TICKS_PER_BAR;
        let beat_in_bar = (tick_in_bar / TICKS_PER_BEAT) as u8;
        let tick_in_beat = tick % TICKS_PER_BEAT;
        let beat_phase = tick_in_beat as f32 / TICKS_PER_BEAT as f32;
        let bar_phase = tick_in_bar as f32 / TICKS_PER_BAR as f32;
        let section_index = sections
            .partition_point(|section| section.start_tick <= tick)
            .checked_sub(1);
        let section_name = section_index.map(|idx| sections[idx].name.clone());
        let to_bars = |t: u32| t as f32 / TICKS_PER_BAR as f32;
        let section_start_bar = section_index.map(|idx| to_bars(sections[idx].start_tick));
        let next_section_bar = match section_index {
            Some(idx) => sections.get(idx + 1).map(|s| to_bars(s.start_tick)),
            None => sections.first().map(|s| to_bars(s.start_tick)),
        };
        Self {
            tick,
            bpm,
            bar_index,
            beat_in_bar,
            beat_phase,
            bar_phase,
            section_index,
            section_name,
            has_sections: !sections.is_empty(),
            section_start_bar,
            next_section_bar,
            song_end_bar: None,
            opening_fade_bars: 0.0,
            closing_fade_bars: 0.0,
        }
    }
}
