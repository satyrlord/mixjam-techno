//! Sample mode: audio-reactive GL backdrop with smooth fade-in/out track labels.

use super::super::theme;
use super::VisualizerAction;
use super::party::{self, PartyGlHost, PartyStageState};
use eframe::egui::{self, Color32, FontId, Pos2, Rect, Vec2};
use mixjam_techno::application::analysis::{BeatClock, VisualizerSnapshot};
use mixjam_techno::application::options::VisualizerOptions;
use mixjam_techno::application::{SampleClipTag, SampleTrackMap, TRACK_COUNT};
use std::sync::{Arc, Mutex};
use std::time::Instant;

const MAX_VISIBLE_LABELS: usize = 8;
const ENTER_PEAK: f32 = 0.004;
const HOLD_PEAK: f32 = 0.0015;
const CLIP_HOLD_SEC: f32 = 0.70;
const RELEASE_HOLD_SEC: f32 = 0.12;
const FADE_IN_SEC: f32 = 0.85;
const FADE_OUT_SEC: f32 = 0.85;

struct SlotAnchor {
    left_flank: bool,
    norm_x: f32,
    norm_y: f32,
}

const SLOT_ANCHORS: [SlotAnchor; MAX_VISIBLE_LABELS] = [
    SlotAnchor {
        left_flank: true,
        norm_x: 0.06,
        norm_y: 0.25,
    },
    SlotAnchor {
        left_flank: false,
        norm_x: 0.70,
        norm_y: 0.28,
    },
    SlotAnchor {
        left_flank: true,
        norm_x: 0.10,
        norm_y: 0.68,
    },
    SlotAnchor {
        left_flank: false,
        norm_x: 0.71,
        norm_y: 0.65,
    },
    SlotAnchor {
        left_flank: true,
        norm_x: 0.05,
        norm_y: 0.47,
    },
    SlotAnchor {
        left_flank: false,
        norm_x: 0.70,
        norm_y: 0.46,
    },
    SlotAnchor {
        left_flank: true,
        norm_x: 0.09,
        norm_y: 0.84,
    },
    SlotAnchor {
        left_flank: false,
        norm_x: 0.69,
        norm_y: 0.83,
    },
];

pub(in super::super) struct SampleStageState<'a> {
    pub(in super::super) snapshot: &'a VisualizerSnapshot,
    pub(in super::super) beat: &'a BeatClock,
    pub(in super::super) track_peaks: &'a [f32; TRACK_COUNT],
    pub(in super::super) sample_map: &'a SampleTrackMap,
    pub(in super::super) overlay: &'a Arc<Mutex<SampleOverlayState>>,
    pub(in super::super) generation: u64,
    pub(in super::super) playing_mix: bool,
    pub(in super::super) fullscreen: bool,
}

#[derive(Clone, Debug, Default)]
struct TrackGate {
    sounding: bool,
    silence_sec: f32,
    name: String,
    category: [char; 2],
    sample_id: u32,
}

#[derive(Clone, Debug)]
struct ActiveLabel {
    track: usize,
    name: String,
    category: [char; 2],
    alpha: f32,
    phase: f32,
}

/// Persistent Sample-mode label gating and fade state across viewport frames.
pub(in super::super) struct SampleOverlayState {
    tracks: Vec<TrackGate>,
    slots: [Option<ActiveLabel>; MAX_VISIBLE_LABELS],
    last_frame: Option<Instant>,
    elapsed_sec: f32,
}

impl Default for SampleOverlayState {
    fn default() -> Self {
        Self {
            tracks: vec![TrackGate::default(); TRACK_COUNT],
            slots: std::array::from_fn(|_| None),
            last_frame: None,
            elapsed_sec: 0.0,
        }
    }
}

impl SampleOverlayState {
    fn step_now(
        &mut self,
        playing_mix: bool,
        tick: u32,
        peaks: &[f32; TRACK_COUNT],
        map: &SampleTrackMap,
    ) {
        let now = Instant::now();
        let dt = self
            .last_frame
            .map_or(0.016, |prev| now.duration_since(prev).as_secs_f32())
            .clamp(0.001, 0.1);
        self.last_frame = Some(now);
        self.step(dt, playing_mix, tick, peaks, map);
    }

    pub(super) fn step(
        &mut self,
        dt: f32,
        playing_mix: bool,
        tick: u32,
        peaks: &[f32; TRACK_COUNT],
        map: &SampleTrackMap,
    ) {
        self.elapsed_sec += dt;
        for (track, gate) in self.tracks.iter_mut().enumerate() {
            let audible = map.audible.get(track).copied().unwrap_or(true);
            let clip_now = map.at(track, tick);
            update_one_gate(
                gate,
                track,
                dt,
                playing_mix,
                audible,
                peaks[track],
                clip_now,
            );
        }
        self.update_existing_slots(dt);
        self.assign_new_slots();
    }

    fn update_existing_slots(&mut self, dt: f32) {
        for slot in &mut self.slots {
            let Some(label) = slot else {
                continue;
            };
            let gate = &self.tracks[label.track];
            if gate.sounding {
                if label.name != gate.name || label.category != gate.category {
                    label.name = gate.name.clone();
                    label.category = gate.category;
                }
                label.alpha = (label.alpha + dt / FADE_IN_SEC).min(1.0);
            } else {
                label.alpha = (label.alpha - dt / FADE_OUT_SEC).max(0.0);
                if label.alpha <= 0.001 {
                    *slot = None;
                }
            }
        }
    }

    fn assign_new_slots(&mut self) {
        for (track, gate) in self.tracks.iter().enumerate() {
            if !gate.sounding {
                continue;
            }
            if self
                .slots
                .iter()
                .flatten()
                .any(|label| label.track == track)
            {
                continue;
            }
            let Some(idx) = self.pick_slot_for_new_label() else {
                break;
            };
            self.slots[idx] = Some(ActiveLabel {
                track,
                name: gate.name.clone(),
                category: gate.category,
                alpha: 0.0,
                phase: track as f32 * 1.37 + idx as f32 * 0.71,
            });
        }
    }

    fn pick_slot_for_new_label(&self) -> Option<usize> {
        if let Some(empty) = self.slots.iter().position(Option::is_none) {
            return Some(empty);
        }
        self.slots
            .iter()
            .enumerate()
            .filter_map(|(idx, slot)| {
                let label = slot.as_ref()?;
                (!self.tracks[label.track].sounding).then_some((idx, label.alpha))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(idx, _)| idx)
    }
}

fn update_one_gate(
    gate: &mut TrackGate,
    track: usize,
    dt: f32,
    playing: bool,
    audible: bool,
    peak: f32,
    clip_now: Option<&SampleClipTag>,
) {
    sync_gate_metadata(gate, track, clip_now);
    let active = playing && audible;
    step_gate_hold(gate, dt, active, clip_now.is_some(), peak);
}

fn sync_gate_metadata(gate: &mut TrackGate, track: usize, clip_now: Option<&SampleClipTag>) {
    if let Some(tag) = clip_now {
        if gate.sample_id != tag.sample_id || gate.name != tag.name {
            gate.sample_id = tag.sample_id;
            gate.name = tag.name.clone();
            gate.category = tag.category;
        }
    } else if gate.name.is_empty() {
        gate.name = format!("Track {}", track + 1);
        gate.category = ['T', 'R'];
    }
}

fn step_gate_hold(gate: &mut TrackGate, dt: f32, active: bool, has_clip: bool, peak: f32) {
    let live_peak = if active { peak } else { 0.0 };
    if live_peak >= ENTER_PEAK || (gate.sounding && live_peak >= HOLD_PEAK) {
        gate.sounding = true;
        gate.silence_sec = 0.0;
        return;
    }
    gate.silence_sec += dt;
    let hold_limit = if active && has_clip {
        CLIP_HOLD_SEC
    } else {
        RELEASE_HOLD_SEC
    };
    if gate.silence_sec >= hold_limit {
        gate.sounding = false;
    }
}

pub(in super::super) fn draw(
    ctx: &egui::Context,
    stage: &SampleStageState<'_>,
    host: &Arc<Mutex<PartyGlHost>>,
    opts: &mut VisualizerOptions,
    opts_changed: &mut bool,
    action: &mut VisualizerAction,
) {
    let party_stage = PartyStageState {
        snapshot: stage.snapshot,
        beat: stage.beat,
        generation: stage.generation,
        playing_mix: stage.playing_mix,
        fullscreen: stage.fullscreen,
    };
    party::draw_backdrop_stage(
        ctx,
        &party_stage,
        host,
        opts,
        opts_changed,
        action,
        |ui, area| draw_overlay_stage(ui, area, stage),
    );
}

fn draw_overlay_stage(ui: &egui::Ui, area: Rect, stage: &SampleStageState<'_>) {
    if area.width() < 240.0 || area.height() < 160.0 {
        return;
    }
    let kick_punch = if stage.playing_mix {
        stage.snapshot.band_features.punch[0].clamp(0.0, 1.0)
    } else {
        0.0
    };
    let mut overlay = stage.overlay.lock().unwrap();
    overlay.step_now(
        stage.playing_mix,
        stage.beat.tick,
        stage.track_peaks,
        stage.sample_map,
    );
    let painter = ui.painter_at(area);
    draw_active_labels(&painter, area, &overlay, kick_punch);
}

fn draw_active_labels(
    painter: &egui::Painter,
    area: Rect,
    overlay: &SampleOverlayState,
    kick_punch: f32,
) {
    let stage = LabelStage {
        area,
        center: area.center(),
        excl_r: area.height().min(area.width()) * 0.268,
        t: overlay.elapsed_sec,
        kick_punch,
    };
    for (slot, anchor) in overlay.slots.iter().zip(&SLOT_ANCHORS) {
        if let Some(label) = slot.as_ref().filter(|label| label.alpha > 0.002) {
            draw_floating_label(painter, &stage, anchor, label);
        }
    }
}

/// What every label of one frame shares.
struct LabelStage {
    area: Rect,
    center: Pos2,
    /// No label comes nearer to the center.
    excl_r: f32,
    t: f32,
    kick_punch: f32,
}

fn draw_floating_label(
    painter: &egui::Painter,
    stage: &LabelStage,
    anchor: &SlotAnchor,
    label: &ActiveLabel,
) {
    let &LabelStage {
        area,
        center,
        excl_r,
        t,
        kick_punch,
    } = stage;
    let fade = label.alpha * label.alpha * (3.0 - 2.0 * label.alpha);
    let depth_wave = (t * 0.55 + label.phase * 1.7).sin();
    let depth_scale = 1.0 + 0.11 * depth_wave;
    let scale = depth_scale * (1.0 + 0.045 * kick_punch);
    let font_size = (area.height() * 0.036).clamp(15.0, 34.0) * scale;
    let chip_font_size = font_size * 0.64;

    let code_str: String = label.category.iter().collect();
    let chip_galley = painter.layout_no_wrap(
        code_str,
        FontId::new(chip_font_size, theme::heading_family()),
        Color32::from_rgba_unmultiplied(18, 9, 30, (255.0 * fade) as u8),
    );
    let chip_pad = Vec2::new(7.0 * scale, 4.0 * scale);
    let chip_size = chip_galley.size() + chip_pad * 2.0;
    let gap = 9.0 * scale;

    let max_name_w =
        flank_max_name_width(area, center, excl_r, anchor.left_flank, chip_size.x + gap);
    let name_font = FontId::new(font_size, egui::FontFamily::Proportional);
    let display_name = fit_name_to_width(painter, &label.name, &name_font, max_name_w);
    let name_alpha = (252.0 * fade) as u8;
    let name_galley = painter.layout_no_wrap(
        display_name.clone(),
        name_font.clone(),
        Color32::from_rgba_unmultiplied(255, 255, 255, name_alpha),
    );

    let total_w = chip_size.x + gap + name_galley.size().x;
    let total_h = chip_size.y.max(name_galley.size().y);
    let total = Vec2::new(total_w, total_h);
    let pos = label_screen_pos(stage, anchor, total, label.phase);

    let chip_rect = Rect::from_min_size(
        Pos2::new(pos.x, pos.y + (total_h - chip_size.y) * 0.5),
        chip_size,
    );
    let text_pos = Pos2::new(
        pos.x + chip_size.x + gap,
        pos.y + (total_h - name_galley.size().y) * 0.5,
    );
    let shadow_alpha = (195.0 * fade) as u8;
    painter.rect_filled(
        chip_rect.translate(Vec2::new(1.5, 2.0)),
        3.5 * scale,
        Color32::from_rgba_unmultiplied(6, 3, 12, shadow_alpha),
    );
    if kick_punch > 0.22 {
        paint_kick_chroma_text(
            painter,
            text_pos,
            center,
            &display_name,
            &name_font,
            fade,
            kick_punch,
        );
    }
    let shadow_galley = painter.layout_no_wrap(
        display_name,
        name_font,
        Color32::from_rgba_unmultiplied(6, 3, 12, shadow_alpha),
    );
    painter.galley(
        text_pos + Vec2::new(1.5, 2.0),
        shadow_galley,
        Color32::WHITE,
    );
    painter.rect_filled(
        chip_rect,
        3.5 * scale,
        Color32::from_rgba_unmultiplied(255, 255, 255, (245.0 * fade) as u8),
    );
    painter.galley(chip_rect.left_top() + chip_pad, chip_galley, Color32::WHITE);
    painter.galley(text_pos, name_galley, Color32::WHITE);
}

fn flank_max_name_width(
    area: Rect,
    center: Pos2,
    excl_r: f32,
    left_flank: bool,
    chip_plus_gap: f32,
) -> f32 {
    let margin = 18.0;
    let span = if left_flank {
        center.x - excl_r - area.left() - margin
    } else {
        area.right() - (center.x + excl_r) - margin
    };
    (span - chip_plus_gap).max(80.0)
}

fn fit_name_to_width(painter: &egui::Painter, name: &str, font: &FontId, max_w: f32) -> String {
    let g = painter.layout_no_wrap(name.to_owned(), font.clone(), Color32::WHITE);
    if g.size().x <= max_w {
        return name.to_owned();
    }
    let mut trimmed = String::from(name);
    while trimmed.chars().count() > 4 {
        trimmed.pop();
        let candidate = format!("{trimmed}...");
        if painter
            .layout_no_wrap(candidate.clone(), font.clone(), Color32::WHITE)
            .size()
            .x
            <= max_w
        {
            return candidate;
        }
    }
    trimmed
}

fn label_screen_pos(stage: &LabelStage, anchor: &SlotAnchor, total: Vec2, phase: f32) -> Pos2 {
    let &LabelStage {
        area,
        center,
        excl_r,
        t,
        kick_punch,
    } = stage;
    let sway_x = (t * 0.42 + phase).sin() * 10.0;
    let sway_y = (t * 0.31 + phase * 1.4).cos() * 7.0;
    let raw = Pos2::new(
        area.left() + area.width() * anchor.norm_x + sway_x,
        area.top() + area.height() * anchor.norm_y + sway_y,
    );
    let pushed = center + (raw - center) * (1.0 + 0.032 * kick_punch);
    let margin = 16.0;
    let (x_min, x_max) = if anchor.left_flank {
        let lo = area.left() + margin;
        let hi = (center.x - excl_r - total.x).max(lo);
        (lo, hi)
    } else {
        let hi = (area.right() - margin - total.x).max(area.left() + margin);
        let lo = (center.x + excl_r).min(hi);
        (lo, hi)
    };
    let y_min = area.top() + margin;
    let y_max = (area.bottom() - margin - total.y).max(y_min);
    Pos2::new(pushed.x.clamp(x_min, x_max), pushed.y.clamp(y_min, y_max))
}

fn paint_kick_chroma_text(
    painter: &egui::Painter,
    text_pos: Pos2,
    center: Pos2,
    text: &str,
    font: &FontId,
    fade: f32,
    kick_punch: f32,
) {
    let dir = (text_pos - center).normalized();
    let offset = dir * (3.2 * kick_punch);
    let ca_alpha = (135.0 * fade * kick_punch) as u8;
    let cyan = painter.layout_no_wrap(
        text.to_owned(),
        font.clone(),
        Color32::from_rgba_unmultiplied(40, 230, 255, ca_alpha),
    );
    let magenta = painter.layout_no_wrap(
        text.to_owned(),
        font.clone(),
        Color32::from_rgba_unmultiplied(255, 46, 166, ca_alpha),
    );
    painter.galley(text_pos - offset, cyan, Color32::WHITE);
    painter.galley(text_pos + offset, magenta, Color32::WHITE);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_map(tracks: Vec<Vec<SampleClipTag>>, audible: Vec<bool>) -> SampleTrackMap {
        SampleTrackMap { tracks, audible }
    }

    fn tag(id: u32, start: u32, end: u32, name: &str, cat: [char; 2]) -> SampleClipTag {
        SampleClipTag {
            sample_id: id,
            start_tick: start,
            end_tick: end,
            name: name.into(),
            category: cat,
        }
    }

    #[test]
    fn sample_overlay_fades_in_holds_across_rhythmic_gaps_and_fades_out_cleanly() {
        let mut track_clips = vec![Vec::new(); TRACK_COUNT];
        track_clips[0].push(tag(1, 0, 128, "Rolling Bassline 1", ['B', 'A']));
        track_clips[1].push(tag(2, 0, 128, "Butter and Bread 1", ['L', 'D']));
        let mut audible = vec![true; TRACK_COUNT];
        let map = test_map(track_clips.clone(), audible.clone());

        let mut overlay = SampleOverlayState::default();
        let mut peaks = [0.0_f32; TRACK_COUNT];
        peaks[0] = 0.45;
        peaks[1] = 0.0;

        // Track 0 fades in smoothly over ~0.85s while silent track 1 stays absent.
        for _ in 0..55 {
            overlay.step(0.016, true, 16, &peaks, &map);
        }
        let slot0 = overlay.slots[0].as_ref().expect("track 0 occupies slot 0");
        assert_eq!(slot0.name, "Rolling Bassline 1");
        assert!(
            slot0.alpha > 0.99,
            "expected full fade-in, got {}",
            slot0.alpha
        );
        assert!(overlay.slots.iter().flatten().all(|l| l.track != 1));

        // 0.45s gap inside an active clip keeps label steady at 100% alpha.
        peaks[0] = 0.0;
        for _ in 0..28 {
            overlay.step(0.016, true, 32, &peaks, &map);
        }
        let held = overlay.slots[0].as_ref().unwrap();
        assert_eq!(held.alpha, 1.0);

        // New track 1 enters at slot 1 without shifting track 0 in slot 0.
        peaks[0] = 0.3;
        peaks[1] = 0.5;
        overlay.step(0.016, true, 48, &peaks, &map);
        for _ in 0..55 {
            overlay.step(0.016, true, 56, &peaks, &map);
        }
        assert_eq!(overlay.slots[0].as_ref().unwrap().track, 0);
        assert_eq!(overlay.slots[1].as_ref().unwrap().track, 1);

        // Clip ends / track becomes silent -> fades out cleanly without shifting slot 1.
        audible[0] = false;
        let solo_map = test_map(track_clips, audible);
        peaks[0] = 0.0;
        for _ in 0..70 {
            overlay.step(0.016, true, 140, &peaks, &solo_map);
        }
        assert!(overlay.slots[0].is_none());
        assert_eq!(overlay.slots[1].as_ref().unwrap().track, 1);
    }
}
