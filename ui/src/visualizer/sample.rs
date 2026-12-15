//! Sample mode: audio-reactive GL backdrop with smooth fade-in/out track labels.

use super::super::theme;
use super::VisualizerAction;
use super::party::{self, PartyGlHost, PartyStageState, StageGate};
use eframe::egui::{
    self, Color32, FontId, Galley, Pos2, Rect, Vec2,
    text::{LayoutJob, TextWrapping},
};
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
/// Time constant of the labels' answer to the camera.
const GATE_EASE_SEC: f32 = 0.2;
/// The share of a label's strength that a passage takes away.
const PASSAGE_DIM: f32 = 0.65;
/// Room kept between a label and the gate.
const GATE_MARGIN: f32 = 8.0;
/// Side distance over which a label starts to give way to the gate.
const GATE_SOFT_EDGE: f32 = 24.0;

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
    pub(in super::super) party: PartyStageState<'a>,
    pub(in super::super) track_peaks: &'a [f32; TRACK_COUNT],
    pub(in super::super) sample_map: &'a SampleTrackMap,
    pub(in super::super) overlay: &'a Arc<Mutex<SampleOverlayState>>,
}

#[derive(Clone, Debug, Default)]
struct TrackGate {
    sounding: bool,
    silence_sec: f32,
    name: String,
    category: [char; 2],
    sample_id: Option<u32>,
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
    /// The gate that the labels leave open, and how far they step back, both
    /// eased.
    gate: StageGate,
}

impl Default for SampleOverlayState {
    fn default() -> Self {
        Self {
            tracks: vec![TrackGate::default(); TRACK_COUNT],
            slots: std::array::from_fn(|_| None),
            last_frame: None,
            elapsed_sec: 0.0,
            gate: StageGate::default(),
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
    ) -> f32 {
        let now = Instant::now();
        let dt = self
            .last_frame
            .map_or(0.016, |prev| now.duration_since(prev).as_secs_f32())
            .clamp(0.001, 0.1);
        self.last_frame = Some(now);
        self.step(dt, playing_mix, tick, peaks, map);
        dt
    }

    fn follow_gate(&mut self, dt: f32, gate: StageGate) {
        let ease = 1.0 - (-dt / GATE_EASE_SEC).exp();
        let toward = |from: Pos2, to: Pos2| from + (to - from) * ease;
        self.gate.dim += (gate.dim - self.gate.dim) * ease;
        self.gate.opening = match (self.gate.opening, gate.opening) {
            (Some(old), Some(new)) => Some(Rect::from_min_max(
                toward(old.min, new.min),
                toward(old.max, new.max),
            )),
            (_, new) => new,
        };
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
    let active = playing && audible;
    step_gate_hold(gate, dt, active, clip_now.is_some(), peak);
    sync_gate_metadata(gate, track, clip_now.filter(|_| active));
}

fn sync_gate_metadata(gate: &mut TrackGate, track: usize, clip_now: Option<&SampleClipTag>) {
    if let Some(tag) = clip_now {
        if gate.sample_id != Some(tag.sample_id)
            || gate.name != tag.name
            || gate.category != tag.category
        {
            gate.sample_id = Some(tag.sample_id);
            gate.name = tag.name.clone();
            gate.category = tag.category;
        }
    } else if gate.name.is_empty() || (!gate.sounding && gate.sample_id.is_some()) {
        gate.sample_id = None;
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
    party::draw_backdrop_stage(
        ctx,
        &stage.party,
        host,
        opts,
        opts_changed,
        action,
        |ui, area, gate| draw_overlay_stage(ui, area, stage, gate),
    );
}

fn draw_overlay_stage(ui: &egui::Ui, area: Rect, stage: &SampleStageState<'_>, gate: StageGate) {
    if area.width() < 240.0 || area.height() < 160.0 {
        return;
    }
    let kick_punch = if stage.party.playing_mix {
        stage.party.bands.punch[0].clamp(0.0, 1.0)
    } else {
        0.0
    };
    let mut overlay = super::lock_ok(stage.overlay);
    let dt = overlay.step_now(
        stage.party.playing_mix,
        stage.party.beat.tick,
        stage.track_peaks,
        stage.sample_map,
    );
    overlay.follow_gate(dt, gate);
    let painter = ui.painter_at(area);
    let stage_info = LabelStage {
        area,
        center: area.center(),
        excl_r: area.height().min(area.width()) * 0.268,
        t: overlay.elapsed_sec,
        kick_punch,
        gate: overlay.gate,
    };
    for (slot, anchor) in overlay.slots.iter().zip(&SLOT_ANCHORS) {
        if let Some(label) = slot.as_ref().filter(|label| label.alpha > 0.002) {
            draw_floating_label(&painter, &stage_info, anchor, label);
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
    gate: StageGate,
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
        gate,
    } = stage;
    let fade =
        label.alpha * label.alpha * (3.0 - 2.0 * label.alpha) * (1.0 - PASSAGE_DIM * gate.dim);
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
    let name_galley = layout_label_name(painter, &label.name, name_font, max_name_w);
    let name_alpha = (252.0 * fade) as u8;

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
        paint_kick_chroma_text(painter, text_pos, center, &name_galley, fade, kick_punch);
    }
    paint_name_outline(painter, text_pos, &name_galley, font_size, fade);
    painter.rect_filled(
        chip_rect,
        3.5 * scale,
        Color32::from_rgba_unmultiplied(255, 255, 255, (245.0 * fade) as u8),
    );
    painter.galley(chip_rect.left_top() + chip_pad, chip_galley, Color32::WHITE);
    painter.galley_with_override_text_color(
        text_pos,
        name_galley,
        Color32::from_rgba_unmultiplied(255, 255, 255, name_alpha),
    );
}

/// Set a name off from a bright scene: a dark line close round its letters,
/// in a soft shade. The name stays bare, without a card behind it.
fn paint_name_outline(
    painter: &egui::Painter,
    text_pos: Pos2,
    name: &Arc<Galley>,
    font_size: f32,
    fade: f32,
) {
    let line = (font_size * 0.05).clamp(1.0, 1.7);
    for (reach, alpha) in [(line * 2.4, 46.0), (line, 150.0)] {
        let color = Color32::from_rgba_unmultiplied(6, 3, 12, (alpha * fade) as u8);
        for turn in 0..8_u8 {
            let way = Vec2::angled(f32::from(turn) * std::f32::consts::FRAC_PI_4);
            painter.galley_with_override_text_color(
                text_pos + way * reach,
                Arc::clone(name),
                color,
            );
        }
    }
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

fn layout_label_name(painter: &egui::Painter, name: &str, font: FontId, max_w: f32) -> Arc<Galley> {
    let mut job = LayoutJob::simple_singleline(name.to_owned(), font, Color32::WHITE);
    job.wrap = TextWrapping::truncate_at_width(max_w);
    painter.layout_job(job)
}

fn label_screen_pos(stage: &LabelStage, anchor: &SlotAnchor, total: Vec2, phase: f32) -> Pos2 {
    let &LabelStage {
        area,
        center,
        excl_r,
        t,
        kick_punch,
        ..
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
    let pos = Pos2::new(pushed.x.clamp(x_min, x_max), pushed.y.clamp(y_min, y_max));
    let anchor_y = area.top() + area.height() * anchor.norm_y;
    Pos2::new(pos.x, clear_of_gate(stage, anchor_y, pos, total))
}

/// Where a label's top goes so that it leaves the gate open: above it or
/// below it, on the side of the label's anchor if that side has room. During
/// a passage the labels dim instead of moving.
fn clear_of_gate(stage: &LabelStage, anchor_y: f32, pos: Pos2, total: Vec2) -> f32 {
    let Some(opening) = stage.gate.opening else {
        return pos.y;
    };
    let gate = opening.expand(GATE_MARGIN);
    let margin = 16.0;
    let above = gate.top() - total.y;
    let below = gate.bottom();
    let fits_above = above >= stage.area.top() + margin;
    let fits_below = below <= stage.area.bottom() - margin - total.y;
    let target = if fits_above && (anchor_y < gate.center().y || !fits_below) {
        pos.y.min(above)
    } else if fits_below {
        pos.y.max(below)
    } else {
        pos.y
    };
    let overlap = (pos.x + total.x).min(gate.right()) - pos.x.max(gate.left());
    let weight =
        ((overlap + GATE_SOFT_EDGE) / GATE_SOFT_EDGE).clamp(0.0, 1.0) * (1.0 - stage.gate.dim);
    pos.y + (target - pos.y) * weight
}

fn paint_kick_chroma_text(
    painter: &egui::Painter,
    text_pos: Pos2,
    center: Pos2,
    name: &Arc<Galley>,
    fade: f32,
    kick_punch: f32,
) {
    let dir = (text_pos - center).normalized();
    let offset = dir * (3.2 * kick_punch);
    let ca_alpha = (135.0 * fade * kick_punch) as u8;
    painter.galley_with_override_text_color(
        text_pos - offset,
        Arc::clone(name),
        Color32::from_rgba_unmultiplied(40, 230, 255, ca_alpha),
    );
    painter.galley_with_override_text_color(
        text_pos + offset,
        Arc::clone(name),
        Color32::from_rgba_unmultiplied(255, 46, 166, ca_alpha),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_label_refits_the_same_width_when_its_font_grows() {
        let ctx = egui::Context::default();
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            let painter = ctx.debug_painter();
            let name = "Acid Lead";
            let small = layout_label_name(&painter, name, FontId::proportional(14.0), 80.0);
            let large = layout_label_name(&painter, name, FontId::proportional(30.0), 80.0);
            assert!(!small.elided);
            assert!(large.elided);
            assert!(large.size().x <= 80.0);
        });
    }

    fn test_map(tracks: Vec<Vec<SampleClipTag>>, audible: Vec<bool>) -> SampleTrackMap {
        SampleTrackMap {
            audio: Default::default(),
            title: String::new(),
            tracks,
            audible,
            sections: std::sync::Arc::from([]),
        }
    }

    fn tag(id: u32, start: u32, end: u32, name: &str, cat: [char; 2]) -> SampleClipTag {
        SampleClipTag {
            sample_id: id,
            start_tick: start,
            end_tick: end,
            name: name.into(),
            group: String::new(),
            pack: String::new(),
            category: cat,
        }
    }

    #[test]
    fn labels_leave_the_gate_open_and_stay_put_during_a_passage() {
        let area = Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 600.0));
        let opening = Rect::from_min_max(Pos2::new(200.0, 200.0), Pos2::new(300.0, 360.0));
        let mut stage = LabelStage {
            area,
            center: area.center(),
            excl_r: 160.0,
            t: 0.0,
            kick_punch: 0.0,
            gate: StageGate {
                opening: Some(opening),
                dim: 0.0,
            },
        };
        let total = Vec2::new(120.0, 30.0);
        let over = Pos2::new(190.0, 230.0);
        assert_eq!(
            clear_of_gate(&stage, 230.0, over, total),
            200.0 - 8.0 - 30.0
        );
        let low = Pos2::new(190.0, 330.0);
        assert_eq!(clear_of_gate(&stage, 330.0, low, total), 368.0);
        // Beside the gate, or already clear of it, nothing moves.
        let beside = Pos2::new(600.0, 230.0);
        assert_eq!(clear_of_gate(&stage, 230.0, beside, total), 230.0);
        let clear = Pos2::new(190.0, 90.0);
        assert_eq!(clear_of_gate(&stage, 90.0, clear, total), 90.0);

        stage.gate.dim = 1.0;
        assert_eq!(clear_of_gate(&stage, 230.0, over, total), 230.0);
        stage.gate = StageGate::default();
        assert_eq!(clear_of_gate(&stage, 230.0, over, total), 230.0);
    }

    #[test]
    fn the_labels_answer_to_the_camera_is_eased() {
        let mut overlay = SampleOverlayState::default();
        let small = Rect::from_min_size(Pos2::new(100.0, 100.0), Vec2::new(40.0, 60.0));
        let wanted = StageGate {
            opening: Some(small),
            dim: 1.0,
        };
        overlay.follow_gate(0.016, wanted);
        assert_eq!(overlay.gate.opening, Some(small));
        assert!(overlay.gate.dim > 0.0 && overlay.gate.dim < 0.2);
        let moved = small.translate(Vec2::new(500.0, 0.0));
        for _ in 0..90 {
            overlay.follow_gate(
                0.016,
                StageGate {
                    opening: Some(moved),
                    dim: 1.0,
                },
            );
        }
        assert!(overlay.gate.dim > 0.99);
        assert!(overlay.gate.opening.unwrap().min.distance(moved.min) < 1.0);
        overlay.follow_gate(0.016, StageGate::default());
        assert_eq!(overlay.gate.opening, None);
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

    #[test]
    fn sync_gate_metadata_clears_stale_sample_name_when_clip_is_absent() {
        let mut gate = TrackGate::default();
        let tag = SampleClipTag {
            sample_id: 42,
            name: "Acid Lead".into(),
            group: String::new(),
            pack: String::new(),
            category: ['L', 'D'],
            start_tick: 0,
            end_tick: 960,
        };
        sync_gate_metadata(&mut gate, 0, Some(&tag));
        assert_eq!(gate.name, "Acid Lead");
        sync_gate_metadata(&mut gate, 0, None);
        assert_eq!(gate.sample_id, None);
        assert_eq!(gate.name, "Track 1");
    }

    #[test]
    fn clipless_fade_preserves_the_sample_label_until_the_next_onset() {
        let map = test_map(
            vec![vec![tag(42, 0, 960, "Acid Lead", ['L', 'D'])]],
            vec![true],
        );
        let mut overlay = SampleOverlayState::default();
        let mut peaks = [0.0; TRACK_COUNT];
        peaks[0] = 0.1;
        overlay.step(0.1, true, 0, &peaks, &map);
        overlay.step(0.1, true, 0, &peaks, &map);
        peaks[0] = 0.0;
        for _ in 0..3 {
            overlay.step(0.05, true, 960, &peaks, &map);
            let label = overlay.slots[0].as_ref().unwrap();
            assert_eq!(label.name, "Acid Lead");
            assert_eq!(label.category, ['L', 'D']);
        }
        peaks[0] = 0.1;
        overlay.step(0.05, true, 960, &peaks, &map);
        assert_eq!(overlay.slots[0].as_ref().unwrap().name, "Track 1");
    }
}
