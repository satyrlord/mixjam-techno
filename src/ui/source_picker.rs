//! The source sound picker that the Time Stretcher and the Sample editor
//! share: a combo box in a well across the top of the tool, with a search
//! field and a scrolling list of every sound in the library.
use super::*;

/// What the picker shows and offers.
pub(super) struct Picker<'a> {
    /// The selected sound's name, or the prompt to select one.
    pub name: &'a str,
    pub id: Option<u32>,
    pub samples: &'a [Sample],
    pub catalog_revision: u64,
}

/// Draw the picker in `well` and return the sound the user chose this frame.
/// `salt` keeps the popups of the two tools apart.
pub(super) fn show(ui: &mut egui::Ui, well: Rect, salt: &str, picker: &Picker<'_>) -> Option<u32> {
    controls::well(ui, well);
    let inner = well.shrink2(Vec2::new(6.0, 5.0));
    let mut chosen = None;
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(inner)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
        |ui| {
            let selected_color = if theme::hardware() {
                theme::HARDWARE_VALUE
            } else {
                roles().legend
            };
            let sounds = egui::ComboBox::from_id_salt(salt)
                .width(inner.width() - 4.0)
                .truncate()
                .height(320.0)
                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                .selected_text(
                    egui::RichText::new(picker.name)
                        .font(controls::value_font(12.0))
                        .color(selected_color),
                )
                .show_ui(ui, |ui| {
                    theme::without_hardware(|| {
                        ui.set_width(inner.width() - 24.0);
                        let query = search_query(ui);
                        let indices = matching_indices(ui, picker, &query);
                        let matches: Vec<_> = indices
                            .iter()
                            .map(|&index| &picker.samples[index])
                            .collect();
                        chosen = draw_rows(ui, &query, &matches, picker.id);
                    });
                })
                .response;
            name_control(sounds, "Source sound").hover_hint(picker.name);
        },
    );
    chosen
}

fn search_query(ui: &mut egui::Ui) -> String {
    let search_id = ui.id().with("source-search");
    let seen_id = ui.id().with("source-search-seen");
    let frame = ui.ctx().cumulative_frame_nr();
    let opened = ui
        .ctx()
        .data(|data| data.get_temp::<u64>(seen_id))
        .is_none_or(|seen| frame > seen + 1);
    ui.ctx().data_mut(|data| data.insert_temp(seen_id, frame));
    let mut search = if opened {
        String::new()
    } else {
        ui.ctx()
            .data(|data| data.get_temp::<String>(search_id))
            .unwrap_or_default()
    };
    let search_response = ui.add(
        egui::TextEdit::singleline(&mut search)
            .hint_text("Find source sound")
            .desired_width(ui.available_width()),
    );
    if opened {
        search_response.request_focus();
    }
    name_control(search_response, "Find source sound");
    ui.ctx()
        .data_mut(|data| data.insert_temp(search_id, search.clone()));
    search.trim().to_lowercase()
}

fn matching_indices(ui: &egui::Ui, picker: &Picker<'_>, query: &str) -> Vec<usize> {
    let matches_id = ui.id().with("source-matches");
    let count = picker.samples.len();
    let cached = ui
        .ctx()
        .data(|data| data.get_temp::<(String, u64, usize, Vec<usize>)>(matches_id))
        .filter(|(seen, revision, seen_count, _)| {
            seen == query && *revision == picker.catalog_revision && *seen_count == count
        });
    if let Some((_, _, _, indices)) = cached {
        return indices;
    }
    let indices = compute_matching_indices(picker.samples, query);
    ui.ctx().data_mut(|data| {
        data.insert_temp(
            matches_id,
            (
                query.to_owned(),
                picker.catalog_revision,
                count,
                indices.clone(),
            ),
        );
    });
    indices
}

pub(super) fn compute_matching_indices(samples: &[Sample], query: &str) -> Vec<usize> {
    samples
        .iter()
        .enumerate()
        .filter(|(_, sample)| query.is_empty() || sample.name.to_lowercase().contains(query))
        .map(|(index, _)| index)
        .collect()
}

fn draw_rows(
    ui: &mut egui::Ui,
    query: &str,
    matches: &[&Sample],
    selected: Option<u32>,
) -> Option<u32> {
    if matches.is_empty() {
        ui.label("No matching sounds. Clear the search or enter another name.");
        return None;
    }
    let mut chosen = None;
    let row_height = ui.spacing().interact_size.y.max(28.0);
    egui::ScrollArea::vertical()
        .id_salt(("filtered-sources", query))
        .max_height(260.0)
        .show_rows(ui, row_height, matches.len(), |ui, rows| {
            for index in rows {
                let sample = matches[index];
                let (row, _) = ui.allocate_exact_size(
                    Vec2::new(ui.available_width(), row_height),
                    Sense::hover(),
                );
                let role = if selected == Some(sample.id) {
                    controls::ButtonRole::Primary
                } else {
                    controls::ButtonRole::Secondary
                };
                if controls::button_at(
                    ui,
                    row,
                    &format!("source-{}", sample.id),
                    &sample.name,
                    role,
                    true,
                )
                .hover_hint(&sample.name)
                .clicked()
                {
                    chosen = Some(sample.id);
                    ui.close();
                }
            }
        });
    view::name_scroll_area(ui, ("filtered-sources", query), "Source sounds");
    chosen
}
