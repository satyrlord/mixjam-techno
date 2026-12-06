//! The lane header's own parts: the derived lane name and the small pan knob.
//! The song stores no lane names, so a lane is named after the sound family of
//! its first clip.
use super::mixer::{FaderRange, fader_pointer, gain_keys, gain_semantics};
use super::*;

/// One visual row in the arrangement timeline and lane header column.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ArrangementRow {
    GroupHeader(usize),
    Track(usize),
}

/// Ordered visual rows, visible track slots, and `track -> visual_row` lookup
/// for the arrangement. Ungrouped songs emit only `Track` rows in ascending
/// slot order.
pub(super) struct ArrangementLayout {
    pub(super) rows: Vec<ArrangementRow>,
    pub(super) visible_tracks: Vec<usize>,
    pub(super) row_by_track: [Option<usize>; TRACK_COUNT],
    pub(super) occupied_visible_count: usize,
}

impl ArrangementLayout {
    pub(super) fn build(
        project: &Project,
        occupied: &OccupiedTracks,
        add_track: Option<usize>,
    ) -> Self {
        let mut rows = Vec::with_capacity(occupied.len() + project.lane_groups.len() + 1);
        let mut visible_tracks = Vec::with_capacity(occupied.len() + 1);
        let mut row_by_track = [None; TRACK_COUNT];
        for track in project.ordered_occupied_tracks(occupied) {
            push_occupied_row(
                project,
                track,
                &mut rows,
                &mut visible_tracks,
                &mut row_by_track,
            );
        }
        let occupied_visible_count = visible_tracks.len();
        if let Some(add) = add_track {
            row_by_track[add] = Some(rows.len());
            rows.push(ArrangementRow::Track(add));
            visible_tracks.push(add);
        }
        Self {
            rows,
            visible_tracks,
            row_by_track,
            occupied_visible_count,
        }
    }
}

fn push_occupied_row(
    project: &Project,
    track: usize,
    rows: &mut Vec<ArrangementRow>,
    visible_tracks: &mut Vec<usize>,
    row_by_track: &mut [Option<usize>; TRACK_COUNT],
) {
    if let Some(status) = project.group_status(track) {
        if status.first_in_group {
            rows.push(ArrangementRow::GroupHeader(status.index));
        }
        if project.lane_groups[status.index].collapsed {
            return;
        }
    }
    row_by_track[track] = Some(rows.len());
    rows.push(ArrangementRow::Track(track));
    visible_tracks.push(track);
}

/// The lane header's width.
pub(super) const LANE_HEADER_WIDTH: f32 = 196.0;
/// Where each part of the header sits, from its left edge: the track number,
/// the name's span, the M and S switches' centres, and the pan knob's centre.
pub(super) const NUMBER_X: f32 = 17.0;
pub(super) const NAME_SPAN: (f32, f32) = (34.0, 114.0);
pub(super) const SWITCH_X: [f32; 2] = [128.0, 152.0];
pub(super) const PAN_X: f32 = 178.0;

/// A sound's family: its name without the number that tells it from its
/// siblings, so "deep chord 3" and "deep chord 12" are both "deep chord".
pub(super) use mixjam_techno::application::analysis::sound_family;

/// The sound of each track's first clip, the earliest and then the oldest,
/// in one pass over the song.
pub(super) fn first_sounds(project: &Project) -> [Option<u32>; TRACK_COUNT] {
    let mut first: [Option<(u32, u64, u32)>; TRACK_COUNT] = [None; TRACK_COUNT];
    for clip in &project.clips {
        if let Some(slot) = first.get_mut(clip.track)
            && slot.is_none_or(|(tick, id, _)| (clip.start_tick, clip.id) < (tick, id))
        {
            *slot = Some((clip.start_tick, clip.id, clip.sample_id));
        }
    }
    first.map(|slot| slot.map(|(_, _, sample)| sample))
}

pub(super) fn create_unique_role_group(list: &mut Vec<LaneGroup>, track: usize, role: LaneRole) {
    let mut name = role.name().to_string();
    let mut suffix = 2usize;
    while list.iter().any(|g| g.name.eq_ignore_ascii_case(&name)) {
        name = format!("{} {suffix}", role.name());
        suffix += 1;
    }
    list.push(LaneGroup::new(name, role, vec![track]));
}

/// A lane's name: the sound family of its first clip's sound, else "Track N".
pub(super) fn lane_name(
    first_sound: Option<u32>,
    library: LibraryView<'_>,
    missing: impl Fn(u32) -> Option<String>,
    track: usize,
) -> String {
    first_sound
        .and_then(|id| {
            library
                .sample_by_id(id)
                .map(|sample| sample.name.clone())
                .or_else(|| missing(id))
        })
        .map(|name| sound_family(&name).to_owned())
        .unwrap_or_else(|| format!("Track {}", track + 1))
}

/// A small pan knob for an arrangement lane header: drag up/right or down/left,
/// double-click to center, or use arrow keys (Shift for fine steps), Home, and
/// End. An `automated` knob carries an outer ring. The mouse wheel stays
/// free for vertical lane scrolling.
pub(super) fn lane_pan_knob(
    ui: &mut egui::Ui,
    rect: Rect,
    name: &str,
    pan: &mut f32,
    automated: bool,
) -> bool {
    let before = *pan;
    let response = ui.interact(
        rect,
        ui.id().with(("lane-pan", name)),
        Sense::click_and_drag(),
    );
    pan_knob_input(ui, &response, pan);
    paint_pan_knob(ui, &response, rect, *pan, automated);
    pan_knob_semantics(ui, response, name, *pan, automated);
    before != *pan
}

fn pan_knob_input(ui: &egui::Ui, response: &Response, pan: &mut f32) {
    let fine = ui.input(|input| input.modifiers.shift);
    if controls::primary_dragged(ui, response) {
        let delta = ui.input(|input| input.pointer.delta());
        *pan += (delta.x - delta.y) / 90.0 * if fine { 0.1 } else { 1.0 };
    }
    if response.double_clicked() {
        *pan = 0.0;
    }
    if response.has_focus() {
        controls::range_knob_keys(
            ui,
            response.id,
            -1.0..=1.0,
            if fine { 0.01 } else { 0.05 },
            pan,
        );
    }
    controls::apply_numeric_accesskit(ui, response, pan, -1.0..=1.0);
    *pan = pan.clamp(-1.0, 1.0);
}

fn paint_pan_knob(ui: &egui::Ui, response: &Response, rect: Rect, pan: f32, automated: bool) {
    let center = rect.center();
    let radius = rect.width().min(rect.height()) / 2.0 - 1.5;
    let painter = ui.painter();
    painter.circle_filled(center, radius, roles().raised);
    let rim = if response.has_focus() {
        roles().accent
    } else if response.hovered() || response.dragged() {
        roles().muted
    } else {
        roles().line
    };
    painter.circle_stroke(center, radius, Stroke::new(1.0_f32, rim));
    // Mark 12 o'clock center so balanced pan reads immediately.
    painter.line_segment(
        [
            center - Vec2::new(0.0, radius - 0.5),
            center - Vec2::new(0.0, radius - 3.0),
        ],
        Stroke::new(1.0_f32, roles().muted.gamma_multiply(0.7)),
    );
    if pan.abs() > 0.005 {
        let arc: Vec<Pos2> = (0..=16)
            .map(|step| {
                let angle = (-90.0 + 135.0 * pan * step as f32 / 16.0).to_radians();
                center + Vec2::angled(angle) * (radius - 1.5)
            })
            .collect();
        painter.add(egui::Shape::line(arc, Stroke::new(1.5_f32, roles().accent)));
    }
    let angle = (-90.0 + 135.0 * pan).to_radians();
    let dir = Vec2::angled(angle);
    painter.line_segment(
        [center, center + dir * (radius - 2.5)],
        Stroke::new(1.5_f32, roles().text),
    );
    if automated {
        painter.circle_stroke(center, radius + 1.5, Stroke::new(1.0_f32, roles().legend));
    }
}

fn pan_knob_semantics(ui: &egui::Ui, response: Response, name: &str, pan: f32, automated: bool) {
    response.widget_info(|| {
        let mut info = egui::WidgetInfo::slider(response.enabled(), f64::from(pan), name);
        info.current_text_value = Some(view::pan_description(pan));
        info
    });
    controls::knob_accesskit_range(ui, &response, pan, -1.0..=1.0);
    response.hover_hint(format!(
        "{name}: {}. Drag or use arrow keys; Shift for fine steps; double-click to center.{}",
        view::pan_description(pan),
        if automated {
            "\nAutomated: its automation lane sets it while the song plays."
        } else {
            ""
        }
    ));
}

/// A clip gain fader reports explicit edits even at its current value. The
/// displayed value can stand for a selection with different saved gains.
pub(super) fn clip_fader(ui: &mut egui::Ui, rect: Rect, name: &str, gain: &mut f32) -> bool {
    let range = FaderRange::Clip;
    let before = *gain;
    let response = ui.interact(
        rect,
        ui.id().with(("lane-fader", name)),
        Sense::click_and_drag(),
    );
    let rail = rect.shrink2(Vec2::new(4.0, 0.0));
    let dragged = controls::primary_dragged(ui, &response);
    let pointer_edit = fader_pointer(ui, &response, rail, dragged, range, true, gain);
    let adjusted = gain_keys(ui, &response, gain, range);
    paint_clip_fader(ui, rect, rail, *gain, &response, dragged);
    gain_semantics(ui, response, name, before, *gain, range);
    before != *gain || pointer_edit || adjusted
}

fn paint_clip_fader(
    ui: &egui::Ui,
    rect: Rect,
    rail: Rect,
    gain: f32,
    response: &Response,
    dragged: bool,
) {
    let painter = ui.painter();
    let slot = Rect::from_center_size(rail.center(), Vec2::new(rail.width(), 4.0));
    painter.rect_filled(slot, 2.0, roles().strip_well);
    let fraction = FaderRange::Clip.fraction(gain);
    let x = egui::lerp(rail.left()..=rail.right(), fraction);
    painter.rect_filled(
        Rect::from_min_max(slot.min, Pos2::new(x, slot.bottom())),
        2.0,
        if response.hovered() || dragged {
            roles().strip_text
        } else {
            roles().strip_fill
        },
    );
    // Unity gain is marked on the slot.
    let unity = egui::lerp(rail.left()..=rail.right(), FaderRange::Clip.fraction(1.0));
    painter.line_segment(
        [
            Pos2::new(unity, slot.top() - 2.0),
            Pos2::new(unity, slot.bottom() + 2.0),
        ],
        Stroke::new(1.0_f32, roles().line),
    );
    let cap = Rect::from_center_size(
        Pos2::new(x, rail.center().y),
        Vec2::new(6.0, (rect.height() - 6.0).clamp(8.0, 14.0)),
    );
    painter.rect_filled(cap, 2.0, roles().cap);
    painter.rect_stroke(
        cap,
        2.0,
        Stroke::new(1.0_f32, roles().widget_edge),
        egui::StrokeKind::Inside,
    );
    if response.has_focus() {
        painter.rect_stroke(
            rect.shrink(1.0),
            2.0,
            Stroke::new(1.0_f32, roles().accent),
            egui::StrokeKind::Inside,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_family_drops_the_number_that_tells_siblings_apart() {
        assert_eq!(sound_family("warm pulse 2"), "warm pulse");
        assert_eq!(sound_family("deep chord 12"), "deep chord");
        assert_eq!(sound_family("Bass03"), "Bass");
        assert_eq!(sound_family("hat-7"), "hat");
        assert_eq!(sound_family("Kick"), "Kick");
        assert_eq!(sound_family("909"), "909");
    }

    #[test]
    fn a_family_preserves_punctuation_without_a_numeric_suffix() {
        assert_eq!(sound_family("HR16tech."), "HR16tech.");
        assert_eq!(sound_family("Kick-"), "Kick-");
        assert_eq!(sound_family("Snare_"), "Snare_");
        assert_eq!(sound_family("Bass#"), "Bass#");
    }

    #[test]
    fn a_family_ignores_outer_whitespace_before_reading_the_suffix() {
        assert_eq!(sound_family("deep chord 12 "), "deep chord");
        assert_eq!(sound_family("  hat-7\t"), "hat");
        assert_eq!(sound_family(" HR16tech. "), "HR16tech.");
        assert_eq!(sound_family(" 909 "), "909");
    }
}
