//! The Options pages as free functions. Each takes the draft's values and
//! the frame's facts, edits the values in place, and reports any other
//! request as an `Action`. None of them reads the Session or the app, so a
//! page can be drawn and tested on a bare context.
use super::super::form::{self, choice, help, section, switch};
use super::super::*;
use super::draft::{Action, OptionsDraft, OptionsFacts, Page, validation_error};
use super::labels::*;
use mixjam_techno::application::options::{
    AppOptions, MAX_REPEAT_COOLDOWN_SECONDS, MIN_REPEAT_COOLDOWN_SECONDS,
    REPEAT_COOLDOWN_STEP_SECONDS, SongFolderMode, Theme, VisualizerOptions,
};

/// The draft page on show. Instant pages (`Libraries`, `Updates`) are drawn by
/// `MixJamApp` directly.
pub(crate) fn page(
    ui: &mut egui::Ui,
    page: Page,
    values: &mut AppOptions,
    facts: &OptionsFacts,
    actions: &mut Vec<Action>,
) {
    match page {
        Page::Audio => audio(ui, values, facts, actions),
        Page::Workspace => workspace(ui, values, facts, actions),
        Page::Visualizer => visualizer(ui, values, facts, actions),
        Page::Libraries | Page::Updates => {}
    }
}

/// What a page shows above its controls: a stale draft, and why the file or
/// the last Apply failed.
pub(crate) fn notices(
    ui: &mut egui::Ui,
    draft: &OptionsDraft,
    facts: &OptionsFacts,
    actions: &mut Vec<Action>,
) {
    if draft.stale(facts) {
        form::warning(ui, mixjam_techno::application::options::STALE_DRAFT);
        if form::button(ui, RELOAD, controls::ButtonRole::Secondary).clicked() {
            actions.push(Action::Reload);
        }
        ui.separator();
    }
    if let Some(error) = &facts.error {
        form::error(ui, error);
    }
    if let Some(error) = &draft.error {
        form::error(ui, error);
    }
    if let Some(reason) = draft.audio_blocked(facts) {
        form::warning(ui, reason);
    }
}

pub(crate) fn audio(
    ui: &mut egui::Ui,
    values: &mut AppOptions,
    facts: &OptionsFacts,
    actions: &mut Vec<Action>,
) {
    section(ui, PLAYBACK_QUALITY);
    help(
        ui,
        "Lower settings use less CPU during playback. Exports always use full quality.",
    );
    choice(
        ui,
        DRIVE_OVERSAMPLING,
        &mut values.drive_playback_oversampling,
        &DRIVE_OVERSAMPLING_CHOICES,
    );
    help(
        ui,
        "2x keeps track drive saturation clean. Off can sound harsher.",
    );
    choice(
        ui,
        MASTER_OVERSAMPLING,
        &mut values.master_playback_oversampling,
        &OVERSAMPLING,
    );
    help(
        ui,
        "4x keeps Soft clip, Tube, Maximizer, and Tape clean. Off can sound harsher.",
    );
    choice(
        ui,
        SAMPLE_QUALITY,
        &mut values.sample_playback_quality,
        &SAMPLE_QUALITIES,
    );
    help(
        ui,
        "High reduces unwanted tones at changed tempo or rate. Low uses less CPU.",
    );
    if values.quality_reduced() {
        form::warning(ui, QUALITY_REDUCED);
    }
    ui.add_space(8.0);
    buffer_target(ui, values, facts);
    help(
        ui,
        "A larger buffer absorbs processing bursts but adds delay between a control and its sound.",
    );
    // The request and the measured callback, apart from each other (Options
    // spec), out of the way until someone needs them.
    form::disclosure(
        ui,
        controls::disclosure(DEVICE_DETAILS).default_open(false),
        |ui| {
            ui.label(
                egui::RichText::new(&facts.buffer_status)
                    .size(theme::type_size::CLIP)
                    .color(roles().help),
            );
            if form::button(ui, SAVE_CAPTURE, controls::ButtonRole::Secondary).clicked() {
                actions.push(Action::SaveCapture);
            }
            help(
                ui,
                "Saves the last 30 seconds sent to the audio device, with the song's state, \
                 to the diagnostics folder in the data folder. F12 does the same anywhere.",
            );
        },
    );
    ui.separator();
    section(ui, MONITORING);
    ui.horizontal(|ui| {
        ui.label(PREVIEW_LEVEL);
        let level = controls::slider(ui, &mut values.preview_level_db, -30.0..=0.0, PREVIEW_LEVEL);
        form::register(&level);
        ui.ctx().accesskit_node_builder(level.id, |node| {
            node.set_description("Preview output level in dB, from -30 to 0.")
        });
        ui.label(format!("{:.1} dB", values.preview_level_db));
    });
    switch(ui, MUTE_PREVIEWS, &mut values.preview_muted);
    choice(ui, METER_RATE, &mut values.meter_display_rate, &METER_RATES);
    help(
        ui,
        "Reduced draws meters at most 15 times a second. Measurement and peaks stay exact.",
    );
}

/// The buffer target's choice box. A target that the device cannot use is
/// disabled, with its reason under it.
fn buffer_target(ui: &mut egui::Ui, values: &mut AppOptions, facts: &OptionsFacts) {
    ui.label(BUFFER_TARGET);
    let selected = BUFFER_TARGETS
        .iter()
        .find(|(target, _)| *target == values.playback_buffer_target)
        .map_or("", |(_, label)| *label);
    let buffer = egui::ComboBox::from_id_salt("playback-buffer-target")
        .width(form::CHOICE_WIDTH)
        .selected_text(selected)
        .show_ui(ui, |ui| {
            for (target, label) in BUFFER_TARGETS {
                let reason = facts.buffer_error(target);
                let response = ui.add_enabled(
                    reason.is_none(),
                    egui::Button::selectable(values.playback_buffer_target == target, label),
                );
                if response.clicked() {
                    values.playback_buffer_target = target;
                }
                if let Some(reason) = reason {
                    response.disabled_hint(reason);
                    ui.small(reason);
                }
            }
        });
    form::choice_named(&buffer.response, BUFFER_TARGET, selected);
    if let Some(reason) = facts.buffer_error(values.playback_buffer_target) {
        form::error(ui, reason);
    }
}

pub(crate) fn workspace(
    ui: &mut egui::Ui,
    values: &mut AppOptions,
    facts: &OptionsFacts,
    actions: &mut Vec<Action>,
) {
    section(ui, WORKSPACE);
    choice(
        ui,
        THEME,
        &mut values.theme,
        &Theme::ALL.map(|each| (each, theme(each))),
    );
    help(
        ui,
        "Studio pairs a flat workspace with graphite hardware. Aero uses colorful plastic, \
         and Vintage uses brushed metal. Apply switches the theme, even during playback.",
    );
    choice(
        ui,
        LANE_HEIGHT,
        &mut values.lane_height,
        &mixjam_techno::application::options::LaneHeight::ALL
            .map(|height| (height, lane_height(height))),
    );
    help(
        ui,
        "The height of each arrangement row. Apply resizes the rows, even while a song \
         plays.",
    );
    switch(ui, FOLLOW_ON_STARTUP, &mut values.follow_on_startup);
    help(
        ui,
        "From the next launch. The Follow button sets this session.",
    );
    switch(ui, SECTION_BOOKMARKS, &mut values.show_section_bookmarks);
    help(ui, "The same setting as the Sections button.");
    choice(
        ui,
        STARTING_MODULE,
        &mut values.starting_module,
        &STARTING_MODULES,
    );
    help(ui, "At the next launch. Opening a song keeps the module.");
    switch(ui, SHOW_TOOLTIPS, &mut values.show_tooltips);
    help(
        ui,
        "Hover hints only. Names, focus, and errors stay available.",
    );
    song_folders_section(ui, values, facts, actions);
}

fn song_folders_section(
    ui: &mut egui::Ui,
    values: &mut AppOptions,
    facts: &OptionsFacts,
    actions: &mut Vec<Action>,
) {
    ui.separator();
    section(ui, SONG_FOLDERS);
    choice(ui, FOLDER_MODE, &mut values.song_folder_mode, &FOLDER_MODES);
    help(
        ui,
        "Where Open and Save as start. Existing songs stay in place.",
    );
    if values.song_folder_mode == SongFolderMode::Fixed {
        fixed_song_folder_controls(ui, values, facts, actions);
    }
    if let Some(warning) = &facts.folder_warning {
        form::error(ui, warning);
    }
}

fn fixed_song_folder_controls(
    ui: &mut egui::Ui,
    values: &mut AppOptions,
    facts: &OptionsFacts,
    actions: &mut Vec<Action>,
) {
    ui.label(FIXED_FOLDER);
    let mut path = values
        .fixed_song_folder
        .as_ref()
        .map(|path| path.to_string_lossy().into_owned())
        .unwrap_or_default();
    let response =
        ui.add(egui::TextEdit::singleline(&mut path).desired_width(ui.available_width()));
    named(&response, egui::WidgetType::TextEdit, FIXED_FOLDER);
    form::register(&response);
    if response.changed() {
        values.fixed_song_folder = (!path.is_empty()).then(|| PathBuf::from(path));
    }
    if form::button(ui, CHOOSE_FOLDER, controls::ButtonRole::Secondary).clicked() {
        actions.push(Action::PickFolder);
    }
    match validation_error(values, &facts.active) {
        Some(reason) => form::error(ui, reason),
        None => help(ui, "An existing folder, chosen or typed as a full path."),
    }
}

pub(crate) fn visualizer(
    ui: &mut egui::Ui,
    values: &mut AppOptions,
    facts: &OptionsFacts,
    actions: &mut Vec<Action>,
) {
    let values = &mut values.visualizer;
    section(ui, PICTURE);
    choice(ui, FRAME_RATE, &mut values.frame_rate, &FRAME_RATES);
    help(
        ui,
        "The most frames a second in every mode. 30 FPS uses less GPU and gives a filmic \
         motion; the trails last as long at either rate.",
    );
    switch(ui, FILM_GRAIN, &mut values.film_grain);
    help(
        ui,
        "Party and Sample. A fine monochrome grain over the picture.",
    );
    grain_opacity(ui, values);
    switch(ui, FRAME_BLEND, &mut values.frame_blend);
    help(
        ui,
        "Party and Sample. Mixes each frame with the one before it, for soft smears.",
    );
    switch(ui, FPS_COUNTER, &mut values.fps_counter);
    help(ui, "Shows the frames drawn in each second, in every mode.");
    ui.add_enabled_ui(values.fps_counter, |ui| {
        choice(
            ui,
            FPS_COUNTER_CORNER,
            &mut values.fps_counter_corner,
            &SCREEN_CORNERS,
        );
    });
    ui.separator();
    section(ui, PARTY_AND_SAMPLE);
    switch(ui, AUTO_ADVANCE, &mut values.party_auto_advance);
    advance_timing(ui, values);
    choice(
        ui,
        PARTY_VOYAGE,
        &mut values.party_voyage,
        &PARTY_VOYAGE_CHOICES,
    );
    help(
        ui,
        "Semantic timing lets the director choose when scenes change. Each section follows \
         bookmarks, or uses 16 bars without bookmarks. Fixed timing sets the interval. \
         The Semantic Voyage lets the director choose scenes independently of timing.",
    );
    repeat_cooldown(ui, values);
    help(
        ui,
        "Minimum song time before Auto-advance repeats a landscape or travel passage, \
         from 1 to 20 minutes in 30-second steps.",
    );
    ui.separator();
    section(ui, ANALYZER);
    switch(ui, RESET_ON_PLAY, &mut values.reset_on_play);
    help(
        ui,
        "Clears the average and the max hold when playback starts.",
    );
    help(
        ui,
        "The Visualizer window's toolbar sets the same values, and changes there apply \
         at once.",
    );
    if let Some(summary) = &facts.backdrops_summary {
        ui.separator();
        section(ui, BACKDROPS_SECTION);
        help(ui, summary);
        if form::button(ui, MANAGE_IN_UPDATES, controls::ButtonRole::Secondary).clicked() {
            actions.push(Action::Show(Page::Updates));
        }
    }
}

/// Include a valid saved cadence even when it is outside the preset list.
fn advance_timing(ui: &mut egui::Ui, values: &mut VisualizerOptions) {
    let current = values.party_auto_advance_cadence();
    let mut cadence = current;
    if !AUTO_ADVANCE_BAR_CHOICES
        .iter()
        .any(|(key, _)| *key == current)
    {
        let label = current.label();
        let mut choices = AUTO_ADVANCE_BAR_CHOICES.to_vec();
        choices.push((current, &label));
        choice(ui, AUTO_ADVANCE_BARS, &mut cadence, &choices);
    } else {
        choice(
            ui,
            AUTO_ADVANCE_BARS,
            &mut cadence,
            &AUTO_ADVANCE_BAR_CHOICES,
        );
    }
    if cadence != current {
        values.set_party_auto_advance_cadence(cadence);
    }
}

/// The grain's opacity in percent, which only the grain uses.
fn grain_opacity(ui: &mut egui::Ui, values: &mut VisualizerOptions) {
    ui.add_enabled_ui(values.film_grain, |ui| {
        ui.horizontal(|ui| {
            ui.label(GRAIN_OPACITY);
            let mut percent = f64::from(values.grain_opacity) * 100.0;
            let slider = controls::slider(ui, &mut percent, 0.0..=100.0, GRAIN_OPACITY);
            form::register(&slider);
            ui.ctx().accesskit_node_builder(slider.id, |node| {
                node.set_description("Film grain opacity in percent, from 0 to 100.")
            });
            if slider.changed() && percent.is_finite() {
                values.grain_opacity = ((percent.round() / 100.0) as f32).clamp(0.0, 1.0);
            }
            ui.label(format!("{:.0}%", values.grain_opacity * 100.0));
        });
    });
}

/// Minimum song time (in seconds) before Auto-advance repeats a landscape or passage.
fn repeat_cooldown(ui: &mut egui::Ui, values: &mut VisualizerOptions) {
    ui.add_enabled_ui(values.party_auto_advance, |ui| {
        ui.horizontal(|ui| {
            ui.label(REPEAT_COOLDOWN);
            let mut seconds = f64::from(values.party_repeat_cooldown_seconds);
            let slider = controls::slider_step(
                ui,
                &mut seconds,
                f64::from(MIN_REPEAT_COOLDOWN_SECONDS)..=f64::from(MAX_REPEAT_COOLDOWN_SECONDS),
                f64::from(REPEAT_COOLDOWN_STEP_SECONDS),
                REPEAT_COOLDOWN,
            );
            form::register(&slider);
            ui.ctx().accesskit_node_builder(slider.id, |node| {
                node.set_description(
                    "Minimum song time before a landscape or passage repeats, \
                     from 1 to 20 minutes in 30-second steps.",
                )
            });
            if slider.changed() && seconds.is_finite() {
                let step = f64::from(REPEAT_COOLDOWN_STEP_SECONDS);
                let min = f64::from(MIN_REPEAT_COOLDOWN_SECONDS);
                let max = f64::from(MAX_REPEAT_COOLDOWN_SECONDS);
                let snapped =
                    (seconds.clamp(min, max) / step).round() as u32 * REPEAT_COOLDOWN_STEP_SECONDS;
                values.party_repeat_cooldown_seconds =
                    snapped.clamp(MIN_REPEAT_COOLDOWN_SECONDS, MAX_REPEAT_COOLDOWN_SECONDS);
            }
            let total = values.party_repeat_cooldown_seconds;
            let text = match (total / 60, total % 60) {
                (minutes, 0) => format!("{minutes} min"),
                (minutes, rem) => format!("{minutes} min {rem} s"),
            };
            ui.label(text);
        });
    });
}
