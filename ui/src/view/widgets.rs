//! Shared styling and small controls: the egui style, outlines, the action
//! buttons, a sound tile's colors and details, the lane switches' hints and
//! letters, and the controls that the Mixer and the effects windows share.
use super::super::hardware;
use super::*;

/// Cache a theme- and DPI-dependent width measurement in egui temp data.
pub(super) fn cached_theme_width(
    ui: &egui::Ui,
    salt: impl std::hash::Hash,
    measure: impl FnOnce() -> f32,
) -> f32 {
    let key = egui::Id::new((
        salt,
        theme::current(),
        ui.ctx().pixels_per_point().to_bits(),
    ));
    if let Some(width) = ui.ctx().data(|data| data.get_temp::<f32>(key)) {
        return width;
    }
    let width = measure();
    ui.ctx().data_mut(|data| data.insert_temp(key, width));
    width
}

/// A track's pan slider, named "{name} pan". While its pan lane has points,
/// the slider is `automated`: the lane sets the pan while the song plays. The
/// slider leaves the wheel to the view behind it, so a scroll over the strips
/// never moves a pan.
pub(in super::super) fn pan_control(
    ui: &mut egui::Ui,
    name: &str,
    pan: &mut f32,
    automated: bool,
) -> Response {
    let response = ui.add(egui::Slider::new(pan, -1.0..=1.0).show_value(false));
    response.widget_info(|| {
        let mut info =
            egui::WidgetInfo::slider(ui.is_enabled(), f64::from(*pan), format!("{name} pan"));
        info.current_text_value = Some(pan_description(*pan));
        info
    });
    response.hover_hint(format!(
        "{name} pan: {}. Drag or use the arrow keys; the wheel scrolls. Pan does not enable \
         a disabled L/R output.{}",
        pan_description(*pan),
        if automated {
            "\nAutomated: its automation lane sets the pan while the song plays."
        } else {
            ""
        }
    ))
}

pub(in super::super) fn pan_description(pan: f32) -> String {
    if pan == 0.0 {
        "Center".into()
    } else {
        format!(
            "{:.0}% {}",
            pan.abs() * 100.0,
            if pan < 0.0 { "left" } else { "right" }
        )
    }
}

/// The summary of every track, from one pass over the clips: a view that
/// shows many tracks would otherwise scan every clip once per track. Each
/// track's sounds are in the order they first play.
pub(in super::super) fn mixer_sample_summaries(
    project: &Project,
    library: LibraryView<'_>,
) -> Vec<(String, String)> {
    let mut first: Vec<BTreeMap<u32, (u32, u64)>> = vec![BTreeMap::new(); project.tracks.len()];
    for clip in &project.clips {
        if let Some(track) = first.get_mut(clip.track) {
            let at = (clip.start_tick, clip.id);
            track
                .entry(clip.sample_id)
                .and_modify(|first| *first = (*first).min(at))
                .or_insert(at);
        }
    }
    first
        .into_iter()
        .map(|track| {
            let mut ids: Vec<(u32, u64, u32)> = track
                .into_iter()
                .map(|(id, (tick, clip))| (tick, clip, id))
                .collect();
            ids.sort_unstable();
            let ids: Vec<u32> = ids.into_iter().map(|(_, _, id)| id).collect();
            sample_summary(project, library, &ids)
        })
        .collect()
}

/// A track's sounds: the first to play, and how many others follow it.
fn sample_summary(project: &Project, library: LibraryView<'_>, ids: &[u32]) -> (String, String) {
    let names: Vec<String> = ids
        .iter()
        .map(|id| {
            if let Some(missing) = project
                .missing_samples
                .iter()
                .find(|sample| sample.id == *id)
            {
                return format!("Missing: {}", missing.name);
            }
            library.sample_by_id(*id).map_or_else(
                || format!("Missing sound {id}"),
                |sample| sample.name.clone(),
            )
        })
        .collect();
    let summary = match names.as_slice() {
        [] => "No sounds".into(),
        [name] => name.clone(),
        [first, rest @ ..] => format!("{first} +{}", rest.len()),
    };
    (summary, names.join("\n"))
}

/// The compact tempo slider: one notch per supported tempo, value at the end.
pub(in super::super) fn bpm_picker(
    ui: &mut egui::Ui,
    name: &str,
    bpm: &mut f64,
    width: f32,
) -> Response {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 24.0), Sense::hover());
    controls::stepped_slider(ui, rect, bpm, &SUPPORTED_BPMS, name, false, None)
}

pub(in super::super) fn recording_destination(
    ui: &mut egui::Ui,
    selected: &mut usize,
    occupied: &[usize],
) -> Response {
    let response = egui::ComboBox::from_id_salt("record_destination")
        .selected_text(format!("{}", *selected + 1))
        .width(48.0)
        .show_ui(ui, |ui| {
            theme::without_hardware(|| {
                for index in 0..TRACK_COUNT {
                    let label = if occupied.contains(&index) {
                        format!("Track {}", index + 1)
                    } else {
                        format!("New track {}", index + 1)
                    };
                    ui.selectable_value(selected, index, label);
                }
            });
        })
        .response;
    if response.gained_focus() {
        response.scroll_to_me(None);
    }
    name_control(response, "Recording track")
        .hover_hint("Choose a track for recording. Unused tracks appear only when you add a sound.")
}

/// The workspace style, menus, tooltips, and fonts of the current theme.
pub(in super::super) fn configure_style(ctx: &egui::Context) {
    theme::configure_fonts(ctx);
    let roles = roles();
    let mut style = (*ctx.style()).clone();
    style.visuals = egui::Visuals::dark();
    // egui's dark-mode curve (close to gamma 0.5) suits light text on dark
    // fields but bloats dark legends on light button faces; linear thins the
    // light text. One curve serves both in the shared glyph atlas.
    style.visuals.text_alpha_from_coverage = egui::epaint::AlphaFromCoverage::Gamma(0.7);
    style.visuals.override_text_color = Some(roles.text);
    style.visuals.panel_fill = roles.canvas;
    style.visuals.window_fill = roles.panel;
    style.visuals.window_stroke = Stroke::new(1.0_f32, roles.line);
    style.visuals.window_corner_radius = egui::CornerRadius::same(roles.corner(10.0) as u8);
    style.visuals.menu_corner_radius = egui::CornerRadius::same(roles.corner(6.0) as u8);
    style.visuals.faint_bg_color = roles.raised;
    style.visuals.extreme_bg_color = roles.canvas;
    style.visuals.selection.bg_fill = roles.selection;
    style.visuals.selection.stroke = Stroke::new(1.0_f32, roles.accent);
    style.visuals.hyperlink_color = roles.accent;
    style.visuals.warn_fg_color = roles.warning;
    style.visuals.error_fg_color = roles.coral;
    if roles.material == theme::Material::Flat {
        // Studio keeps menus and tooltips flat: an edge, no cast shadow.
        style.visuals.window_shadow = egui::epaint::Shadow::NONE;
        style.visuals.popup_shadow = egui::epaint::Shadow::NONE;
    }
    for widget in [
        &mut style.visuals.widgets.noninteractive,
        &mut style.visuals.widgets.inactive,
        &mut style.visuals.widgets.hovered,
        &mut style.visuals.widgets.active,
        &mut style.visuals.widgets.open,
    ] {
        widget.corner_radius = egui::CornerRadius::same(roles.corner(5.0) as u8);
        widget.fg_stroke = Stroke::new(1.0_f32, roles.text);
        widget.bg_stroke = Stroke::new(1.0_f32, roles.line);
        widget.bg_fill = roles.raised;
        widget.weak_bg_fill = roles.raised;
    }
    style.visuals.widgets.hovered.bg_fill = roles.hover;
    style.visuals.widgets.hovered.weak_bg_fill = roles.hover;
    style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, roles.muted);
    style.visuals.widgets.active.bg_fill = roles.hover;
    style.visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, roles.accent);
    style.visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, roles.muted);
    style.spacing.item_spacing = Vec2::new(8.0, 6.0);
    style.spacing.button_padding = Vec2::new(10.0, 6.0);
    style.spacing.interact_size = Vec2::new(32.0, 28.0);
    style.spacing.slider_width = 84.0;
    // A scroll bar shows whenever its area overflows, also at rest, so a short
    // window tells where more content is. The bars float over the content and
    // take no layout width, so the score's viewport keeps its measurements.
    style.spacing.scroll = egui::style::ScrollStyle {
        floating_width: 4.0,
        dormant_background_opacity: 1.0,
        dormant_handle_opacity: 1.0,
        ..egui::style::ScrollStyle::floating()
    };
    style
        .text_styles
        .insert(egui::TextStyle::Body, FontId::proportional(13.0));
    style
        .text_styles
        .insert(egui::TextStyle::Button, FontId::proportional(13.0));
    style
        .text_styles
        .insert(egui::TextStyle::Small, FontId::proportional(11.0));
    style
        .text_styles
        .insert(egui::TextStyle::Monospace, FontId::proportional(13.0));
    style.text_styles.insert(
        egui::TextStyle::Heading,
        FontId::new(20.0, theme::heading_family()),
    );
    ctx.set_style(style);
}

/// These buttons override egui's fill and stroke, so focus needs its own mark.
pub(in super::super) fn focus_outline(ui: &egui::Ui, response: &Response, color: Color32) {
    if response.has_focus() {
        ui.painter().rect_stroke(
            response.rect.shrink(1.0),
            5.0,
            Stroke::new(2.0_f32, color),
            egui::StrokeKind::Inside,
        );
    }
}

pub(in super::super) fn action_button(ui: &mut egui::Ui, label: &str, active: bool) -> Response {
    let response = ui.add(
        egui::Button::new(egui::RichText::new(label).color(if active {
            roles().on_light
        } else {
            roles().text
        }))
        .fill(if active {
            roles().accent
        } else {
            roles().raised
        })
        .stroke(Stroke::NONE)
        .min_size(Vec2::new(48.0, 30.0)),
    );
    focus_outline(
        ui,
        &response,
        if active {
            roles().on_light
        } else {
            roles().accent
        },
    );
    response
}

pub(super) fn header_action_button(
    ui: &mut egui::Ui,
    icons: Option<&RailIcons>,
    icon: RailIcon,
    label: &str,
    enabled: bool,
    width: f32,
) -> Response {
    let hardware = theme::hardware();
    let (response, face, tint) = if hardware {
        let response = ui
            .add_enabled_ui(enabled, |ui| {
                ui.allocate_exact_size(Vec2::new(width, 30.0), Sense::click())
                    .1
            })
            .inner;
        let painted =
            hardware::key::paint_control(ui.painter(), response.rect.shrink(1.5), &response, None);
        let tint = if enabled {
            painted.ink
        } else {
            theme::HARDWARE_LEGEND_DIM.gamma_multiply(0.55)
        };
        (response, painted.face, tint)
    } else {
        let response = ui.add_enabled(
            enabled,
            egui::Button::new("")
                .fill(roles().raised)
                .stroke(Stroke::NONE)
                .min_size(Vec2::new(width, 30.0)),
        );
        focus_outline(ui, &response, roles().accent);
        let tint = if enabled {
            roles().text
        } else {
            roles().muted.gamma_multiply(0.5)
        };
        let face = response.rect;
        (response, face, tint)
    };
    if let Some(icons) = icons {
        ui.painter().image(
            icons.texture_id(icon),
            icons.icon_rect(ui.ctx(), face.center()),
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            tint,
        );
    } else if hardware {
        hardware::key::label(ui, face, label, 11.5, tint);
    } else {
        ui.painter().text(
            face.center(),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional(11.5),
            tint,
        );
    }
    let hint = icon.hint();
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, label));
    response
        .hover_hint(hint)
        .disabled_hint(format!("{hint}: nothing to {}.", label.to_lowercase()))
}

/// A sound group's category color, from the categories data
/// (`assets/categories`). Each group is matched once and then remembered.
pub(in super::super) fn group_color(group: &str) -> Color32 {
    thread_local! {
        static COLORS: std::cell::RefCell<std::collections::HashMap<String, Color32>> =
            std::cell::RefCell::default();
    }
    COLORS.with_borrow_mut(|colors| {
        if let Some(color) = colors.get(group) {
            return *color;
        }
        if colors.len() >= 4096 {
            colors.clear();
        }
        let [r, g, b] = mixjam_techno::application::categories().color(group);
        let color = Color32::from_rgb(r, g, b);
        colors.insert(group.to_owned(), color);
        color
    })
}

/// A sound row's category tint over its fill.
pub(in super::super) fn tile_tint(category: Color32) -> Color32 {
    Color32::from_rgba_unmultiplied(category.r(), category.g(), category.b(), 51)
}

/// The opacity of a sound row's category and length line.
pub(in super::super) const TILE_DETAIL_ALPHA: f32 = 0.9;

pub(in super::super) fn sample_details(sample: &Sample, product: Option<Product>) -> String {
    let mut rows = vec![
        sample.name.clone(),
        format!(
            "{} / {}",
            product.map_or("User WAV", Product::label),
            sample.group_name
        ),
        format!(
            "{} bar{} · {} BPM",
            sample.bars,
            if sample.bars == 1 { "" } else { "s" },
            sample.source_bpm
        ),
        format!(
            "{} Hz · {} channel{} · {} frames",
            sample.sample_rate,
            sample.channels,
            if sample.channels == 1 { "" } else { "s" },
            sample.frame_count
        ),
    ];
    if sample.sample_rate > 0 {
        rows.push(format!(
            "Audio duration: {:.3} s",
            f64::from(sample.frame_count) / f64::from(sample.sample_rate)
        ));
    }
    if !sample.code.is_empty() {
        rows.push(format!("Code: {}", sample.code));
    }
    rows.push(format!("Project sample ID: {}", sample.id));
    if let Some((_, native_id)) = Product::sample_key(sample.id) {
        rows.push(format!("Native sample ID: {native_id}"));
    }
    if let Some(path) = &sample.wav_path {
        rows.push(format!("WAV: {}", path.display()));
    }
    display_paths(&rows.join("\n"))
}

/// The tooltip of a track switch; the arrangement and the mixer share it.
pub(in super::super) fn switch_hint(label: &str, switch: TrackSwitch, on: bool) -> String {
    let state = if on { "on" } else { "off" };
    match switch {
        TrackSwitch::Left | TrackSwitch::Right => format!(
            "{label}: {state}. With both outputs off this track has no output. Pan stays unchanged."
        ),
        TrackSwitch::Mute => {
            format!("{label}: {state}. A muted track is silent, even when soloed.")
        }
        TrackSwitch::Solo => {
            format!("{label}: {state}. While any track is soloed, only soloed tracks play.")
        }
    }
}
