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
}

impl Default for BeatClock {
    fn default() -> Self {
        Self::from_tick(0, crate::engine::SOURCE_BPM, &[])
    }
}

impl BeatClock {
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
        Self {
            tick,
            bpm,
            bar_index,
            beat_in_bar,
            beat_phase,
            bar_phase,
            section_index,
            section_name,
        }
    }
}
