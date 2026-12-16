//! The Sounds panel below the score: the library's sounds as columns of tiles
//! with waveform thumbnails, their search, filters, category chips, and sort,
//! and the sound actions.
use super::*;
use mixjam_techno::application::PeakState;

/// The panel's egui id; the open panel's height goes by it.
pub(super) const SOUNDS_PANEL_ID: &str = "sounds-panel";
/// The open panel's height until it is resized: four rows of tiles.
const SOUNDS_DEFAULT_HEIGHT: f32 = 288.0;
/// The folded bar's height.
const SOUNDS_STRIP_HEIGHT: f32 = 28.0;
/// One sound tile, and the gaps to the tiles below it and beside it.
const TILE_WIDTH: f32 = 200.0;
const ROW_HEIGHT: f32 = 44.0;
const ROW_GAP: f32 = 4.0;
const ROW_PITCH: f32 = ROW_HEIGHT + ROW_GAP;
const COLUMN_PITCH: f32 = TILE_WIDTH + ROW_GAP;
/// The room below the tiles for the scroll bar that floats over the list.
const BAR_ROOM: f32 = 8.0;
/// The waveform thumbnail at a tile's right end.
const THUMBNAIL: Vec2 = Vec2::new(68.0, 30.0);
/// The width of each menu in the header, and the search field's limits.
const MENU_WIDTH: f32 = 108.0;
const SEARCH_WIDTH: std::ops::RangeInclusive<f32> = 100.0..=320.0;
/// The quietest peak a thumbnail scales up to full height; quieter sounds
/// stay small rather than show their noise floor.
const THUMBNAIL_FLOOR: f32 = 0.05;

/// The Sounds panel's search, filters, and sort, and the list they made.
#[derive(Default)]
pub(super) struct SoundsPanel {
    pub(super) group: Option<String>,
    pub(super) product: Option<Product>,
    pub(super) sort: PaletteSort,
    /// The Sounds panel's sort runs from its last item to its first.
    pub(super) descending: bool,
    pub(super) search: String,
    pub(super) cache: Option<PaletteCache>,
    /// The list as it showed in the last frame.
    list_view: Option<ListView>,
    /// The sound whose tile the list scrolls into view in the next frame.
    reveal: Option<u32>,
    /// The height that the divider was last dragged to.
    height: Option<f32>,
}

/// The list's horizontal scroll offset, viewport width, and tiles per column.
#[derive(Clone, Copy)]
struct ListView {
    offset: f32,
    width: f32,
    rows: usize,
}

impl ListView {
    fn contains_tile(self, index: usize) -> bool {
        let left = (index / self.rows) as f32 * COLUMN_PITCH - self.offset;
        left < self.width && left + TILE_WIDTH > 0.0
    }
}

impl MixJamApp {
    /// Whether the open Sounds panel shows: chosen, not maximised, and given
    /// the room it needs.
    pub(super) fn sounds_panel_open(&self) -> bool {
        self.panels.room.sounds
    }

    /// Open the Sounds panel. In a small window the lower panel's board folds
    /// to make room.
    pub(super) fn open_sounds_panel(&mut self) {
        self.set_layout(|layout| {
            layout.sounds = true;
            layout.maximised = false;
        });
        self.claim(super::room::Panel::Sounds);
    }

    /// The Sounds panel below the score, or its folded bar. A maximised score
    /// hides both.
    pub(super) fn sounds_dock(&mut self, ctx: &egui::Context) {
        if self.session.layout().maximised {
            return;
        }
        if !self.sounds_panel_open() {
            if self.sounds_bar_fits() {
                self.sounds_folded(ctx);
            }
            return;
        }
        let id = egui::Id::new(SOUNDS_PANEL_ID);
        let tallest = (ctx.available_rect().height() - super::room::SCORE_MIN_HEIGHT)
            .max(super::room::SOUNDS_MIN_HEIGHT);
        // egui keeps a panel's last height. Drop it, so that a height that the
        // lower panel squeezed comes back when the board folds.
        ctx.data_mut(|data| data.remove::<egui::containers::panel::PanelState>(id));
        let panel = egui::TopBottomPanel::bottom(id)
            .default_height(self.sounds.height.unwrap_or(SOUNDS_DEFAULT_HEIGHT))
            .height_range(super::room::SOUNDS_MIN_HEIGHT..=tallest)
            .resizable(true)
            .frame(
                egui::Frame::new()
                    .fill(roles().panel)
                    .inner_margin(egui::Margin::symmetric(12, 8)),
            )
            .show(ctx, |ui| {
                ui.set_min_height(ui.available_height());
                self.sounds_panel(ui);
            });
        if ctx
            .read_response(id.with("__resize"))
            .is_some_and(|edge| edge.dragged())
        {
            self.sounds.height = Some(panel.response.rect.height());
        }
        Self::paint_panel_grip(ctx, id, panel.response.rect, "Sounds panel height");
    }

    /// Whether the folded bar leaves the score its room above the board. If it
    /// does not, the status bar's Sounds switch still opens the panel.
    fn sounds_bar_fits(&self) -> bool {
        let space = self.panels.space;
        !self.panels.room.boards
            || space.height - space.board - SOUNDS_STRIP_HEIGHT >= super::room::SCORE_MIN_HEIGHT
    }

    fn sounds_folded(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("sounds-folded")
            .exact_height(SOUNDS_STRIP_HEIGHT)
            .resizable(false)
            .frame(egui::Frame::new().fill(roles().panel))
            .show(ctx, |ui| {
                let progress = self
                    .session
                    .editor_progress()
                    .map(|load| format!("SOUNDS    {} · {}", load.title, load.detail));
                if panel_bar(
                    ui,
                    "Show the Sounds panel",
                    progress.as_deref().unwrap_or("SOUNDS"),
                    "Show the Sounds panel. In a small window the lower panel's board folds to \
                     make room.",
                )
                .clicked()
                {
                    self.open_sounds_panel();
                }
            });
    }

    fn sounds_panel(&mut self, ui: &mut egui::Ui) {
        let (samples, groups) = self.palette_view();
        let total = self.session.library().samples.len();
        ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
        // The wheel scrolls the chips and the tiles sideways.
        ui.style_mut().always_scroll_the_only_direction = true;
        self.sounds_header(ui, samples.len(), total, &groups);
        self.sounds_category_chips(ui);
        self.editor_library_progress(ui);
        if samples.is_empty() {
            self.no_sounds(ui);
            return;
        }
        // The list is one Tab stop; tiles stay pointer and assistive targets.
        let list_id = ui.id().with("sound-list");
        let focused = ui.memory(|memory| memory.has_focus(list_id));
        if focused {
            self.handle_sound_list_keys(ui, list_id, &samples);
        }
        self.sound_list_scroll(ui, list_id, &samples, focused);
    }

    /// Keep the current song's tiles available while the rest of the
    /// library loads. This row leaves room for a tile at minimum height.
    fn editor_library_progress(&mut self, ui: &mut egui::Ui) {
        let Some(load) = self.session.editor_progress() else {
            return;
        };
        ui.horizontal(|ui| {
            controls::spinner(ui, 8.0);
            ui.label(heading(&load.title, 13.0));
            controls::progress(ui, &load.detail, load.fraction, 300.0);
            if controls::button(ui, "Cancel scan", controls::ButtonRole::Secondary).clicked() {
                self.libraries.offer_folder_after_load = false;
                self.session.cancel_wave_scan();
                self.sync_notice();
            }
        });
    }

    fn sounds_header(&mut self, ui: &mut egui::Ui, shown: usize, total: usize, groups: &[String]) {
        ui.horizontal(|ui| {
            ui.set_height(26.0);
            // Painted in the heading face, not a label: the status bar's switch
            // is the one control named Sounds.
            let title = ui.painter().layout_no_wrap(
                title_text("Sounds"),
                FontId::new(15.0, theme::heading_family()),
                roles().text,
            );
            let (rect, _) = ui.allocate_exact_size(title.size(), Sense::hover());
            ui.painter().galley(rect.min, title, roles().text);
            ui.allocate_ui_with_layout(
                Vec2::new(86.0, 26.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.set_min_width(86.0);
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(format!("{shown} of {total}"))
                                .size(12.0)
                                .color(roles().muted),
                        )
                        .truncate(),
                    );
                },
            );
            // The search takes what the menus and the two buttons leave.
            let gap = ui.spacing().item_spacing.x;
            let menus = 3.0 * (MENU_WIDTH + 2.0 * ui.spacing().button_padding.x + gap);
            let search = (ui.available_width() - menus - 2.0 * (24.0 + gap) - 12.0)
                .clamp(*SEARCH_WIDTH.start(), *SEARCH_WIDTH.end());
            self.sound_search(ui, search);
            self.library_filter(ui, MENU_WIDTH);
            self.category_filter(ui, MENU_WIDTH, groups);
            self.sort_order(ui, MENU_WIDTH);
            self.sort_direction(ui);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if fold_button(ui, "Fold the Sounds panel", Vec2::DOWN).clicked() {
                    self.set_layout(|layout| layout.sounds = false);
                }
            });
        });
    }

    /// The category chips in one row, which scrolls in a narrow window.
    fn sounds_category_chips(&mut self, ui: &mut egui::Ui) {
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
            egui::ScrollArea::horizontal()
                .id_salt("sounds-panel-categories")
                .show(ui, |ui| ui.horizontal(|ui| self.paint_category_chips(ui)));
            name_scroll_area(ui, "sounds-panel-categories", "Categories");
        });
    }

    fn paint_category_chips(&mut self, ui: &mut egui::Ui) {
        let mut chosen = None;
        if category_chip(ui, "All", None, self.sounds.group.is_none()).clicked() {
            chosen = Some(None);
        }
        for name in GROUPS {
            let active = self.sounds.group.as_deref() == Some(name);
            if category_chip(ui, name, Some(group_color(name)), active).clicked() {
                chosen = Some(Some(name.to_owned()));
            }
        }
        if let Some(group) = chosen {
            self.sounds.group = group;
        }
    }

    fn sample_row_index(&self, samples: &[usize], id: Option<u32>) -> Option<usize> {
        let library = &self.session.library().samples;
        id.and_then(|id| samples.iter().position(|&index| library[index].id == id))
    }

    fn handle_sound_list_keys(&mut self, ui: &egui::Ui, list_id: egui::Id, samples: &[usize]) {
        controls::keep_transport_key(ui.ctx(), list_id);
        let (rows, page) = self.sounds.list_view.map_or((1, 1), |view| {
            let columns = ((view.width / COLUMN_PITCH).floor() as usize).max(1);
            (view.rows, columns * view.rows)
        });
        let current = self.sample_row_index(samples, self.selection.sample);
        if let Some(index) = list_keys(ui, list_id, current, samples.len(), rows, page) {
            let id = self.session.library().samples[samples[index]].id;
            self.selection.sample = Some(id);
            self.sounds.reveal = Some(id);
        }
        if let Some(id) = self.selection.sample
            && current.is_some()
            && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter))
        {
            self.place(id, self.recording.track, self.session.cursor_tick());
        }
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Delete)) {
            self.delete_selection();
        }
    }

    fn configured_sound_scroll(&mut self, samples: &[usize], rows: usize) -> egui::ScrollArea {
        let mut scroll = egui::ScrollArea::horizontal()
            .id_salt("sounds-panel-list")
            .scroll_source(egui::scroll_area::ScrollSource {
                drag: false,
                ..egui::scroll_area::ScrollSource::ALL
            })
            .auto_shrink(false);
        let reveal = self.sounds.reveal.take();
        if let Some(index) = self.sample_row_index(samples, reveal)
            && let Some(view) = self.sounds.list_view
        {
            let left = (index / rows) as f32 * COLUMN_PITCH;
            let right = left + TILE_WIDTH;
            if left < view.offset {
                scroll = scroll.horizontal_scroll_offset(left);
            } else if right > view.offset + view.width {
                scroll = scroll.horizontal_scroll_offset((right - view.width).max(0.0));
            }
        }
        scroll
    }

    /// The tiles, down each column and then to the right. Only the columns on
    /// screen are laid out.
    fn sound_list_scroll(
        &mut self,
        ui: &mut egui::Ui,
        list_id: egui::Id,
        samples: &[usize],
        focused: bool,
    ) {
        let rows =
            (((ui.available_height() - BAR_ROOM + ROW_GAP) / ROW_PITCH).floor() as usize).max(1);
        let columns = samples.len().div_ceil(rows);
        let scroll = self.configured_sound_scroll(samples, rows);
        let output = scroll.show_viewport(ui, |ui, viewport| {
            ui.set_width(columns as f32 * COLUMN_PITCH - ROW_GAP);
            ui.set_height(rows as f32 * ROW_PITCH - ROW_GAP);
            let origin = ui.max_rect().min;
            let first = (viewport.min.x / COLUMN_PITCH).floor().max(0.0) as usize;
            let end = ((viewport.max.x / COLUMN_PITCH).ceil().max(0.0) as usize).min(columns);
            let on_screen = samples.iter().enumerate().take(end * rows);
            for (index, &sample) in on_screen.skip(first * rows) {
                let at = origin
                    + Vec2::new(
                        (index / rows) as f32 * COLUMN_PITCH,
                        (index % rows) as f32 * ROW_PITCH,
                    );
                let tile = egui::UiBuilder::new()
                    .id_salt(sample)
                    .max_rect(Rect::from_min_size(at, Vec2::new(TILE_WIDTH, ROW_HEIGHT)));
                ui.scope_builder(tile, |ui| {
                    self.paint_sound_list_row(ui, list_id, sample, focused);
                });
            }
            viewport.min.x
        });
        name_scroll_area(ui, "sounds-panel-list", "Sound list");
        let view = ListView {
            offset: output.inner,
            width: output.inner_rect.width(),
            rows,
        };
        self.sounds.list_view = Some(view);
        self.sound_list_semantics(ui, list_id, output.inner_rect, samples, view);
    }

    fn paint_sound_list_row(
        &mut self,
        ui: &mut egui::Ui,
        list_id: egui::Id,
        sample_index: usize,
        focused: bool,
    ) {
        let (id, response) = self.render_sound_row(ui, sample_index, focused);
        let requested = ui.input(|input| {
            input.has_accesskit_action_request(response.id, egui::accesskit::Action::Focus)
        });
        if requested || response.clicked() {
            self.selection.sample = Some(id);
            self.sounds.reveal = Some(id);
            ui.memory_mut(|memory| memory.request_focus(list_id));
        }
        self.sound_actions(ui, id, &response);
    }

    fn render_sound_row(
        &self,
        ui: &mut egui::Ui,
        sample_index: usize,
        focused: bool,
    ) -> (u32, Response) {
        let sample = &self.session.library().samples[sample_index];
        let product = self.sample_product(sample.id);
        let peaks = self.session.sample_peaks(sample.id);
        let selected = self.selection.sample == Some(sample.id);
        let response = ui
            .push_id(("sound-row", sample.id), |ui| {
                sound_row(ui, sample, product, &peaks, selected, TILE_WIDTH)
            })
            .inner;
        if focused && selected {
            ui.painter().rect_stroke(
                response.rect.shrink(1.0),
                roles().corner(5.0),
                Stroke::new(2.0_f32, roles().accent),
                egui::StrokeKind::Inside,
            );
        }
        if self.capture_view_is("sample-details") && selected {
            response.show_tooltip_text(sample_details(sample, product));
        }
        (sample.id, response)
    }

    fn sound_list_semantics(
        &mut self,
        ui: &egui::Ui,
        list_id: egui::Id,
        rect: Rect,
        samples: &[usize],
        view: ListView,
    ) {
        let list = ui.interact(rect, list_id, Sense::FOCUSABLE);
        // Only focus and accessibility need the selection's row in this filtered list.
        let current =
            std::cell::LazyCell::new(|| self.sample_row_index(samples, self.selection.sample));
        if list.has_focus() && !current.is_some_and(|index| view.contains_tile(index)) {
            ui.painter().rect_stroke(
                rect,
                roles().corner(5.0),
                Stroke::new(2.0_f32, roles().accent),
                egui::StrokeKind::Inside,
            );
        }
        list.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Other, true, "Sound list"));
        ui.ctx().accesskit_node_builder(list_id, |node| {
            node.set_description(
                "The arrow keys choose a sound, Page Up, Page Down, Home, and End move further, \
                 and Enter places it at the playhead on the recording track.",
            );
            if let Some(index) = *current {
                node.set_value(self.session.library().samples[samples[index]].name.as_str());
            }
        });
        if list.gained_focus() {
            self.sounds.reveal = self.selection.sample;
            ui.ctx().request_repaint();
        }
    }

    /// What a sound row does: a click selects it for placement, a
    /// double-click previews it, and a drag carries it to a track. Enter on
    /// the focused list places the current sound.
    fn sound_actions(&mut self, ui: &egui::Ui, id: u32, response: &Response) {
        if response.clicked() {
            self.selection.sample = Some(id);
            self.selection.place_on_click = true;
        }
        if response.double_clicked() {
            self.preview(id);
        }
        let start = controls::primary_drag_start(ui, response);
        if self.gestures.drag.is_none() && start.is_some() {
            self.selection.sample = Some(id);
            self.selection.place_on_click = true;
            self.gestures.drag = Some(DragItem::Sample(id));
        }
    }

    /// The empty list: no library at all, or no sound that the filters let through.
    fn no_sounds(&mut self, ui: &mut egui::Ui) {
        let empty = self.session.library().samples.is_empty();
        if empty && self.session.editor_loading() {
            return;
        }
        ui.label(heading(
            if empty {
                "No sounds"
            } else {
                "No matching sounds"
            },
            15.0,
        ));
        if empty {
            if action_button(ui, "Open sample libraries", true).clicked() {
                self.open_sample_libraries(ui.ctx());
            }
        } else if action_button(ui, "Clear filters", false).clicked() {
            self.sounds.search.clear();
            self.sounds.group = None;
            self.sounds.product = None;
        }
    }

    fn sound_search(&mut self, ui: &mut egui::Ui, width: f32) {
        name_control(
            ui.add(
                egui::TextEdit::singleline(&mut self.sounds.search)
                    // The workspace overrides text color; a hint needs its own.
                    .hint_text(egui::RichText::new("Find a sound").color(roles().muted))
                    .desired_width(width),
            ),
            "Find a sound",
        )
        .hover_hint("Filter the sound list by name.");
    }

    fn library_filter(&mut self, ui: &mut egui::Ui, width: f32) {
        let libraries = egui::ComboBox::from_id_salt("palette_product")
            .selected_text(self.sounds.product.map_or("All libraries", Product::label))
            .width(width)
            .truncate()
            // The list is short, so it shows all its rows.
            .height(f32::INFINITY)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut self.sounds.product, None, "All libraries");
                for product in Product::ALL {
                    ui.selectable_value(&mut self.sounds.product, Some(product), product.label());
                }
            })
            .response;
        name_control(libraries, "Library filter")
            .hover_hint("Show sounds from all libraries or one library.");
    }

    fn category_filter(&mut self, ui: &mut egui::Ui, width: f32, groups: &[String]) {
        let group_label = self.sounds.group.as_deref().map_or("All sounds", |g| {
            if g.is_empty() { "Uncategorized" } else { g }
        });
        let categories = egui::ComboBox::from_id_salt("palette_category")
            .selected_text(group_label)
            .width(width)
            .truncate()
            .show_ui(ui, |ui| {
                ui.set_max_width(ui.ctx().content_rect().width() * 0.5);
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
                ui.selectable_value(&mut self.sounds.group, None, "All sounds");
                for name in groups {
                    ui.selectable_value(
                        &mut self.sounds.group,
                        Some(name.clone()),
                        if name.is_empty() {
                            "Uncategorized"
                        } else {
                            name
                        },
                    );
                }
            })
            .response;
        name_control(categories, "Category filter").hover_hint("Show all sounds or one category.");
    }

    fn sort_order(&mut self, ui: &mut egui::Ui, width: f32) {
        let sorting = egui::ComboBox::from_id_salt("palette_sort")
            .selected_text(self.sounds.sort.label())
            .width(width)
            .show_ui(ui, |ui| {
                for sort in PaletteSort::ALL {
                    ui.selectable_value(&mut self.sounds.sort, sort, sort.label());
                }
            })
            .response;
        name_control(sorting, "Sort order").hover_hint("Choose how the sound list is ordered.");
    }

    fn sort_direction(&mut self, ui: &mut egui::Ui) {
        let [forward, reversed] = self.sounds.sort.directions();
        let (now, next) = if self.sounds.descending {
            (reversed, forward)
        } else {
            (forward, reversed)
        };
        let direction = ui
            .add(
                egui::Button::new(if self.sounds.descending {
                    "\u{2193}"
                } else {
                    "\u{2191}"
                })
                .min_size(Vec2::new(24.0, 0.0)),
            )
            .hover_hint(format!("{now}. Click for {}.", next.to_lowercase()));
        ui.ctx()
            .accesskit_node_builder(direction.id, |node| node.set_value(now));
        if name_control(direction, "Sort direction").clicked() {
            self.sounds.descending = !self.sounds.descending;
        }
    }
}

/// The focused sound list's keys, over columns of `rows` tiles: Up and Down
/// move one tile, Left and Right one column, Page Up and Page Down `page`
/// tiles, and Home and End go to the ends. Without a current tile, any of them
/// starts at the first except End, which chooses the last.
fn list_keys(
    ui: &egui::Ui,
    id: egui::Id,
    current: Option<usize>,
    count: usize,
    rows: usize,
    page: usize,
) -> Option<usize> {
    ui.memory_mut(|memory| {
        memory.set_focus_lock_filter(
            id,
            egui::EventFilter {
                horizontal_arrows: true,
                vertical_arrows: true,
                ..Default::default()
            },
        )
    });
    let last = count.checked_sub(1)?;
    use egui::Key;
    let at = current.unwrap_or(0);
    let moves = [
        (Key::ArrowUp, at.saturating_sub(1)),
        (Key::ArrowDown, (at + 1).min(last)),
        (Key::ArrowLeft, at.checked_sub(rows).unwrap_or(at)),
        (Key::ArrowRight, next_column(at, rows, last)),
        (Key::PageUp, at.saturating_sub(page)),
        (Key::PageDown, (at + page).min(last)),
        (Key::Home, 0),
    ];
    ui.input_mut(|input| {
        let mut chosen = None;
        for (key, index) in moves {
            if input.consume_key(egui::Modifiers::NONE, key) {
                chosen = Some(current.map_or(0, |_| index));
            }
        }
        if input.consume_key(egui::Modifiers::NONE, Key::End) {
            chosen = Some(last);
        }
        chosen
    })
}

/// Keep the row when possible. A short final column ends at its last tile.
fn next_column(at: usize, rows: usize, last: usize) -> usize {
    if at / rows < last / rows {
        (at + rows).min(last)
    } else {
        at
    }
}

/// A category chip: a small square in the category's colour before its
/// name.
fn category_chip(ui: &mut egui::Ui, label: &str, color: Option<Color32>, active: bool) -> Response {
    let action = format!("Show {label} sounds");
    let text_color = if active { roles().text } else { roles().muted };
    let galley =
        ui.painter()
            .layout_no_wrap(label.to_owned(), FontId::proportional(12.0), text_color);
    let swatch = if color.is_some() { 10.0 } else { 0.0 };
    let size = Vec2::new(galley.size().x + swatch + 14.0, 22.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let painter = ui.painter();
    let radius = roles().corner(4.0);
    let fill = if active || response.hovered() {
        roles().hover
    } else {
        roles().panel
    };
    painter.rect_filled(rect, radius, fill);
    painter.rect_stroke(
        rect,
        radius,
        Stroke::new(1.0_f32, if active { roles().muted } else { roles().hover }),
        egui::StrokeKind::Inside,
    );
    let mut x = rect.left() + 7.0;
    if let Some(color) = color {
        painter.rect_filled(
            Rect::from_center_size(Pos2::new(x + 3.0, rect.center().y), Vec2::splat(6.0)),
            1.0,
            color,
        );
        x += swatch;
    }
    painter.galley(
        Pos2::new(x, rect.center().y - galley.size().y / 2.0),
        galley,
        text_color,
    );
    focus_outline(ui, &response, roles().accent);
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, true, active, &action)
    });
    name_control(response, &action).hover_hint(action)
}

/// One sound in the list: its name, its category and length, and its
/// waveform, on the category's tint. It names itself after the sound, as a
/// tile does.
pub(super) fn sound_row(
    ui: &mut egui::Ui,
    sample: &Sample,
    product: Option<Product>,
    peaks: &PeakState,
    selected: bool,
    width: f32,
) -> Response {
    // Not a Tab stop: the sound list is the one stop for every row.
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(width, ROW_HEIGHT), Sense::CLICK | Sense::DRAG);
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.add_action(egui::accesskit::Action::Focus);
    });
    let color = group_color(&sample.group_name);
    let painter = ui.painter_at(rect);
    let radius = roles().corner(5.0);
    theme::surface(
        &painter,
        rect,
        radius,
        if response.hovered() || selected {
            roles().tile_hover
        } else {
            roles().tile
        },
    );
    painter.rect_filled(rect, radius, tile_tint(color));
    if selected {
        painter.rect_stroke(
            rect.shrink(0.5),
            radius,
            Stroke::new(1.0_f32, color),
            egui::StrokeKind::Inside,
        );
    }
    let thumbnail = Rect::from_min_size(
        Pos2::new(
            rect.right() - 8.0 - THUMBNAIL.x,
            rect.center().y - THUMBNAIL.y / 2.0,
        ),
        THUMBNAIL,
    );
    paint_thumbnail(&painter, thumbnail, peaks, color);
    let text_width = thumbnail.left() - rect.left() - 16.0;
    let name = painter.layout_job(elided(&sample.name, 12.5, roles().text, text_width, 1));
    let text = painter.with_clip_rect(Rect::from_min_max(
        rect.min + Vec2::new(8.0, 3.0),
        Pos2::new(thumbnail.left() - 6.0, rect.bottom() - 3.0),
    ));
    text.galley(rect.min + Vec2::new(8.0, 5.0), name, roles().text);
    let bars = format!(
        "{} bar{}",
        sample.bars,
        if sample.bars == 1 { "" } else { "s" }
    );
    let muted = roles().text.gamma_multiply(TILE_DETAIL_ALPHA);
    let font = FontId::proportional(10.5);
    let mut metadata = painter.layout_no_wrap(
        format!("{} · {bars}", sample.group_name),
        font.clone(),
        muted,
    );
    if metadata.size().x > text_width {
        metadata = painter.layout_no_wrap(bars, font, muted);
    }
    text.galley(rect.min + Vec2::new(8.0, 25.0), metadata, muted);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), &sample.name)
    });
    // Build the details only for the row under the pointer.
    response.hover_details(|ui| {
        ui.label(sample_details(sample, product));
    })
}

/// A sound's waveform in `rect`: one bar per point from its lowest to its
/// highest sample, scaled to the sound's own peak. A sound whose peaks are
/// still on their way, or cannot be read, shows only the centre line.
fn paint_thumbnail(painter: &egui::Painter, rect: Rect, peaks: &PeakState, color: Color32) {
    let line = color.gamma_multiply(0.45);
    painter.line_segment(
        [rect.left_center(), rect.right_center()],
        Stroke::new(1.0_f32, line),
    );
    let PeakState::Ready(peaks) = peaks else {
        return;
    };
    let (columns, scale) = wave_columns(peaks, rect.width(), rect.height() / 2.0);
    let mut mesh = egui::Mesh::default();
    for (index, (low, high)) in columns.into_iter().enumerate() {
        let x = rect.left() + index as f32;
        let top = rect.center().y - high * scale;
        let bottom = (rect.center().y - low * scale).max(top + 1.0);
        mesh.add_colored_rect(
            Rect::from_min_max(Pos2::new(x, top), Pos2::new(x + 1.0, bottom)),
            color,
        );
    }
    painter.add(mesh);
}

/// The peaks of a sound as one (low, high) column per point of `width`, and
/// the scale that fits its loudest column into `half` points. A soft sound
/// keeps its size: it is not scaled up past [`THUMBNAIL_FLOOR`].
pub(super) fn wave_columns(
    peaks: &mixjam_techno::application::Peaks,
    width: f32,
    half: f32,
) -> (Vec<(f32, f32)>, f32) {
    let columns = peaks.columns(width.round().max(1.0) as usize);
    let loudest = columns
        .iter()
        .map(|(low, high)| low.abs().max(high.abs()))
        .fold(0.0_f32, f32::max);
    (columns, half / loudest.max(THUMBNAIL_FLOOR))
}

/// A panel's fold button: a chevron toward its edge (`direction`).
pub(super) fn fold_button(ui: &mut egui::Ui, label: &str, direction: Vec2) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
    let color = controls::fold_surface(ui, rect, &response);
    chevron(ui.painter(), rect.center(), direction, color);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    response.hover_hint(label)
}

/// A folded bottom panel: a bar with an upward chevron and the panel's
/// `title`. The whole bar opens it.
fn panel_bar(ui: &mut egui::Ui, label: &str, title: &str, hint: &str) -> Response {
    let (rect, response, color) = folded_panel_surface(ui, label);
    chevron(
        ui.painter(),
        Pos2::new(rect.left() + 18.0, rect.center().y),
        Vec2::UP,
        color,
    );
    let galley = ui
        .painter()
        .layout_no_wrap(title.to_owned(), FontId::proportional(11.0), color);
    let at = Pos2::new(rect.left() + 32.0, rect.center().y - galley.size().y / 2.0);
    ui.painter().galley(at, galley, color);
    response.hover_hint(hint)
}

/// A folded side panel: a strip with a chevron toward the score (`direction`)
/// and the panel's `title`, read top to bottom. The whole strip opens it.
pub(super) fn panel_strip(
    ui: &mut egui::Ui,
    label: &str,
    title: &str,
    direction: f32,
    hint: &str,
) -> Response {
    let (rect, response, color) = folded_panel_surface(ui, label);
    chevron(
        ui.painter(),
        Pos2::new(rect.center().x, rect.top() + 18.0),
        Vec2::new(direction, 0.0),
        color,
    );
    let galley = ui
        .painter()
        .layout_no_wrap(title.to_owned(), FontId::proportional(11.0), color);
    // A quarter turn clockwise turns the galley's top edge to the right.
    let at = Pos2::new(rect.center().x + galley.size().y / 2.0, rect.top() + 36.0);
    ui.painter().add(
        egui::epaint::TextShape::new(at, galley, color).with_angle(std::f32::consts::FRAC_PI_2),
    );
    response.hover_hint(hint)
}

fn folded_panel_surface(ui: &mut egui::Ui, label: &str) -> (Rect, Response, Color32) {
    let rect = ui.max_rect();
    let response = ui.allocate_rect(rect, Sense::click());
    if response.hovered() || response.has_focus() {
        ui.painter()
            .rect_filled(rect, 0.0, ui.visuals().widgets.hovered.weak_bg_fill);
    }
    focus_outline(ui, &response, roles().accent);
    let color = if response.hovered() {
        roles().text
    } else {
        roles().muted
    };
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    (rect, response, color)
}

/// A chevron centred on `at`, pointing along the unit vector `direction`.
fn chevron(painter: &egui::Painter, at: Pos2, direction: Vec2, color: Color32) {
    let stroke = Stroke::new(1.5_f32, color);
    let tip = at + direction * 2.5;
    let back = tip - direction * 5.0;
    let side = direction.rot90() * 5.0;
    painter.line_segment([back - side, tip], stroke);
    painter.line_segment([back + side, tip], stroke);
}
