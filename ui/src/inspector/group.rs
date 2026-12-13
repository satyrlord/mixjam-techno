//! Inspector page for one role-based lane group and track group assignment.

use super::{section_heading, title};
use crate::*;
use mixjam_techno::application::{amplitude_to_db, db_to_amplitude};

const GROUP: &str = "Inspector group";

#[derive(Clone, Default)]
struct GroupNameDraft {
    group_index: usize,
    text: String,
    editing: bool,
}

impl MixJamApp {
    pub(super) fn group_page(&mut self, ui: &mut egui::Ui, index: usize) {
        let Some(group) = self.session.project().lane_groups.get(index).cloned() else {
            self.selection.group = None;
            return;
        };
        let subtitle = format!(
            "{}  ·  {} {}",
            group.role.name(),
            group.tracks.len(),
            if group.tracks.len() == 1 {
                "lane"
            } else {
                "lanes"
            }
        );
        title(ui, &group.name, &[&subtitle]);
        let mut groups = self.session.project().lane_groups.clone();
        let mut discrete = false;
        self.group_identity_fields(ui, index, &mut groups, &mut discrete);
        self.group_mix_controls(ui, &mut groups[index], &mut discrete);
        self.group_members_section(ui, index, &mut groups, &mut discrete);
        self.commit_group_page_edit(ui, index, groups, discrete);
    }

    fn group_identity_fields(
        &mut self,
        ui: &mut egui::Ui,
        index: usize,
        groups: &mut [LaneGroup],
        discrete: &mut bool,
    ) {
        section_heading(ui, "Group");
        edit_group_name(ui, index, &mut groups[index], discrete);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Role").size(12.0).color(roles().muted));
            let response = egui::ComboBox::from_id_salt(("inspector-group-role", index))
                .selected_text(groups[index].role.name())
                .show_ui(ui, |ui| {
                    for role in LaneRole::ALL {
                        let picked = groups[index].role == role;
                        if ui.selectable_label(picked, role.name()).clicked() && !picked {
                            groups[index].role = role;
                            *discrete = true;
                        }
                    }
                })
                .response;
            view::named(
                &response,
                egui::WidgetType::ComboBox,
                &format!("{GROUP} role"),
            );
        });
    }

    fn group_mix_controls(&self, ui: &mut egui::Ui, group: &mut LaneGroup, discrete: &mut bool) {
        section_heading(ui, "Mix");
        edit_group_gain(ui, group, discrete);
        ui.add_space(4.0);
        let width = ui.available_width();
        let third = ((width - 12.0) / 3.0).max(40.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 26.0), Sense::hover());
        let switches = [
            ("Mute", "mute", &mut group.muted),
            ("Solo", "solo", &mut group.solo),
            ("Collapse", "collapse", &mut group.collapsed),
        ];
        for (slot, (label, suffix, value)) in switches.into_iter().enumerate() {
            let before = *value;
            let at = Rect::from_min_size(
                rect.min + Vec2::new(slot as f32 * (third + 6.0), 0.0),
                Vec2::new(third, 26.0),
            );
            let control = format!("{GROUP} {suffix}");
            let response = controls::toggle_at(ui, at, &control, label, value);
            name_control(response, &control);
            *discrete |= *value != before;
        }
    }

    fn group_members_section(
        &mut self,
        ui: &mut egui::Ui,
        index: usize,
        groups: &mut Vec<LaneGroup>,
        discrete: &mut bool,
    ) {
        section_heading(ui, "Member lanes");
        let members: Vec<(usize, String)> = {
            let project = self.session.project();
            let first_sounds = lanes::first_sounds(project);
            groups[index]
                .tracks
                .iter()
                .map(|&track| {
                    let name = lanes::lane_name(
                        first_sounds[track],
                        self.session.library(),
                        |id| self.session.missing_sample(id).map(|m| m.name.clone()),
                        track,
                    );
                    (track, name)
                })
                .collect()
        };
        let total = members.len();
        for (pos, (track, name)) in members.into_iter().enumerate() {
            self.member_lane_row(ui, (index, pos, total, track), &name, groups, discrete);
        }
        add_member_track_picker(ui, self.session.project(), index, groups, discrete);
        ui.add_space(6.0);
        let ungroup = ui.button("Ungroup");
        view::named(
            &ungroup,
            egui::WidgetType::Button,
            &format!("{GROUP} ungroup"),
        );
        if ungroup
            .hover_hint("Remove this lane group while keeping all tracks in place.")
            .clicked()
        {
            groups.remove(index);
            self.selection.group = None;
            *discrete = true;
        }
    }

    fn member_lane_row(
        &mut self,
        ui: &mut egui::Ui,
        coords: (usize, usize, usize, usize),
        lane_name: &str,
        groups: &mut [LaneGroup],
        discrete: &mut bool,
    ) {
        let (group_index, pos, total, track) = coords;
        ui.horizontal(|ui| {
            let width = (ui.available_width() - 84.0).max(0.0);
            let jump = ui.add_sized(
                [width, 20.0],
                egui::Button::new(format!("Track {} · {lane_name}", track + 1)).truncate(),
            );
            view::named(
                &jump,
                egui::WidgetType::Button,
                &format!("Inspect track {} in group", track + 1),
            );
            if jump.clicked() {
                self.select_track(track);
            }
            reorder_member_buttons(ui, group_index, pos, total, track, groups, discrete);
        });
    }

    fn commit_group_page_edit(
        &mut self,
        ui: &egui::Ui,
        index: usize,
        groups: Vec<LaneGroup>,
        discrete: bool,
    ) {
        if groups == self.session.project().lane_groups {
            return;
        }
        let selected_name = self
            .selection
            .group
            .as_ref()
            .and_then(|_| groups.get(index))
            .map(|group| group.name.clone());
        let command = EditCommand::SetLaneGroups(groups);
        let result = if discrete {
            self.session.edit_discrete(command)
        } else {
            self.session.edit(command)
        };
        if result.is_ok() {
            self.selection.group = selected_name;
        }
        self.apply(result);
        self.reconcile_selection();
        ui.ctx().request_repaint();
    }
}

fn reorder_member_buttons(
    ui: &mut egui::Ui,
    group_index: usize,
    pos: usize,
    total: usize,
    track: usize,
    groups: &mut [LaneGroup],
    discrete: &mut bool,
) {
    if pos > 0 && member_button(ui, "↑", "Move up", track).clicked() {
        groups[group_index].tracks.swap(pos - 1, pos);
        *discrete = true;
    }
    if pos + 1 < total && member_button(ui, "↓", "Move down", track).clicked() {
        groups[group_index].tracks.swap(pos, pos + 1);
        *discrete = true;
    }
    if total > 1 && member_button(ui, "×", "Remove", track).clicked() {
        groups[group_index].tracks.retain(|&t| t != track);
        *discrete = true;
    }
}

fn member_button(ui: &mut egui::Ui, glyph: &str, action: &str, track: usize) -> Response {
    let response = ui.small_button(glyph);
    let label = format!("{GROUP} {action} track {}", track + 1);
    name_control(response, &label).hover_hint(label)
}

fn load_group_name_draft(
    ui: &egui::Ui,
    draft_id: egui::Id,
    index: usize,
    name: &str,
) -> GroupNameDraft {
    let mut draft = ui
        .data(|data| data.get_temp::<GroupNameDraft>(draft_id))
        .filter(|d| d.group_index == index)
        .unwrap_or_else(|| GroupNameDraft {
            group_index: index,
            text: name.to_owned(),
            editing: false,
        });
    if !draft.editing && draft.text != name {
        draft.text = name.to_owned();
    }
    draft
}

fn edit_group_name(ui: &mut egui::Ui, index: usize, group: &mut LaneGroup, discrete: &mut bool) {
    let draft_id = ui.id().with(("inspector-group-name-draft", index));
    let mut draft = load_group_name_draft(ui, draft_id, index, &group.name);
    let response = name_control(
        ui.add(
            egui::TextEdit::singleline(&mut draft.text)
                .char_limit(MAX_LANE_GROUP_NAME)
                .desired_width(ui.available_width()),
        ),
        &format!("{GROUP} name"),
    );
    if response.gained_focus() {
        draft.editing = true;
    }
    if draft.editing && response.lost_focus() {
        draft.editing = false;
        if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
            draft.text = group.name.clone();
        } else {
            commit_group_name_draft(&mut draft.text, group, discrete);
        }
    }
    ui.data_mut(|data| data.insert_temp(draft_id, draft));
}

fn commit_group_name_draft(text: &mut String, group: &mut LaneGroup, discrete: &mut bool) {
    let trimmed = text.trim();
    if !trimmed.is_empty() && trimmed != group.name {
        group.name = trimmed.to_owned();
        *discrete = true;
    } else {
        *text = group.name.clone();
    }
}

fn edit_group_gain(ui: &mut egui::Ui, group: &mut LaneGroup, discrete: &mut bool) {
    let mut db = if group.gain <= 0.0001 {
        -60.0
    } else {
        amplitude_to_db(group.gain).clamp(-60.0, 12.0)
    };
    let before = db;
    ui.horizontal(|ui| {
        let slider = ui.add(
            egui::Slider::new(&mut db, -60.0..=12.0)
                .step_by(0.1)
                .custom_formatter(|v, _| {
                    if v <= -59.95 {
                        "-∞ dB".into()
                    } else {
                        format!("{v:+.1} dB")
                    }
                }),
        );
        view::named(&slider, egui::WidgetType::Slider, &format!("{GROUP} gain"));
        if (db - before).abs() > f32::EPSILON {
            group.gain = if db <= -59.95 {
                0.0
            } else {
                db_to_amplitude(db)
            };
        }
        let unity = ui.button("0 dB");
        view::named(&unity, egui::WidgetType::Button, &format!("{GROUP} unity"));
        if unity.clicked() && (group.gain - 1.0).abs() > f32::EPSILON {
            group.gain = 1.0;
            *discrete = true;
        }
    });
}

fn add_member_track_picker(
    ui: &mut egui::Ui,
    project: &Project,
    group_index: usize,
    groups: &mut Vec<LaneGroup>,
    discrete: &mut bool,
) {
    let occupied = project.occupied_tracks();
    let candidates: Vec<usize> = occupied
        .as_slice()
        .iter()
        .copied()
        .filter(|&t| project.track_group_index(t).is_none())
        .collect();
    if candidates.is_empty() {
        return;
    }
    let response = egui::ComboBox::from_id_salt(("inspector-group-add-track", group_index))
        .selected_text("Add track...")
        .show_ui(ui, |ui| {
            for track in candidates {
                if ui
                    .selectable_label(false, format!("Track {}", track + 1))
                    .clicked()
                {
                    LaneGroup::move_track(groups, track, Some(group_index));
                    *discrete = true;
                }
            }
        })
        .response;
    view::named(
        &response,
        egui::WidgetType::ComboBox,
        &format!("{GROUP} add track"),
    );
}
