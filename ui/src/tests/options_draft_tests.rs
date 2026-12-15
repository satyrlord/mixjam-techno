//! The Options draft as a plain controller: facts written by hand, actions
//! in, effects out. Files are used for folder validation.

use super::*;
use mixjam_techno::application::options::{
    AppOptions, PartyCadence, PlaybackBufferTarget, STALE_DRAFT, SongFolderMode,
    VisualizerFrameRate, VisualizerMode,
};
use options::labels;
use options::{Action, Effect, OptionsDraft, OptionsFacts, Page};

/// Facts for a session whose active options are the defaults.
fn facts() -> OptionsFacts {
    OptionsFacts {
        revision: 3,
        ..OptionsFacts::default()
    }
}

/// A Workspace draft with one edit.
fn edited(facts: &OptionsFacts) -> OptionsDraft {
    let mut draft = OptionsDraft::new(facts, Page::Workspace);
    draft.values.show_section_bookmarks = !draft.values.show_section_bookmarks;
    draft
}

#[test]
fn a_new_draft_is_clean_and_apply_says_why_it_waits() {
    let facts = facts();
    let draft = OptionsDraft::new(&facts, Page::Files);
    assert_eq!(draft.page, Page::Files);
    assert!(!draft.pending(&facts));
    assert_eq!(draft.changes(&facts), [0, 0, 0, 0]);
    assert_eq!(draft.status(&facts), "");
    assert_eq!(
        draft.apply_blocked(&facts).as_deref(),
        Some(labels::NOTHING_TO_APPLY)
    );
}

#[test]
fn changes_are_counted_on_the_page_that_shows_them() {
    let facts = facts();
    let mut draft = OptionsDraft::new(&facts, Page::Audio);
    draft.values.preview_muted = true;
    draft.values.preview_level_db = -12.0;
    draft.values.show_tooltips = false;
    draft.values.song_folder_mode = SongFolderMode::Fixed;
    draft.values.fixed_song_folder = Some(std::env::temp_dir());
    draft.values.visualizer.frame_rate = VisualizerFrameRate::Fps30;
    draft.values.visualizer.film_grain = true;
    draft.values.visualizer.fps_counter = true;
    assert_eq!(draft.changes(&facts), [2, 1, 2, 3]);
    assert_eq!(draft.status(&facts), labels::unapplied(8));
    assert_eq!(labels::unapplied(1), "1 unapplied change");
    assert_eq!(draft.apply_blocked(&facts), None);
}

#[test]
fn semantic_visualizer_cadence_counts_as_one_change_and_can_be_reverted() {
    let mut facts = facts();
    facts
        .active
        .visualizer
        .set_party_auto_advance_cadence(PartyCadence::Fixed(12));
    let mut draft = OptionsDraft::new(&facts, Page::Visualizer);
    draft
        .values
        .visualizer
        .set_party_auto_advance_cadence(PartyCadence::Semantic);
    assert!(draft.pending(&facts));
    assert_eq!(draft.changes(&facts), [0, 0, 0, 1]);
    let merged = facts
        .active
        .visualizer
        .with_page_settings(&draft.values.visualizer);
    assert_eq!(merged.party_auto_advance_cadence(), PartyCadence::Semantic);
    assert_eq!(merged.party_voyage, facts.active.visualizer.party_voyage);
    draft
        .values
        .visualizer
        .set_party_auto_advance_cadence(PartyCadence::Fixed(12));
    assert!(!draft.pending(&facts));
    assert_eq!(draft.changes(&facts), [0; 4]);
}

#[test]
fn reverting_a_non_canonical_saved_cadence_leaves_the_draft_clean() {
    for (semantic, sections, expected) in [
        (false, true, PartyCadence::Sections),
        (true, true, PartyCadence::Semantic),
    ] {
        let mut facts = facts();
        facts.active.visualizer.party_auto_advance_semantic = semantic;
        facts.active.visualizer.party_auto_advance_sections = sections;
        facts.active.visualizer.party_auto_advance_bars = 12;
        assert_eq!(
            facts.active.visualizer.party_auto_advance_cadence(),
            expected
        );
        let mut draft = OptionsDraft::new(&facts, Page::Visualizer);
        draft
            .values
            .visualizer
            .set_party_auto_advance_cadence(PartyCadence::Fixed(8));
        assert!(draft.pending(&facts));
        assert_eq!(draft.changes(&facts), [0, 0, 0, 1]);
        draft
            .values
            .visualizer
            .set_party_auto_advance_cadence(expected);
        assert!(!draft.pending(&facts));
        assert_eq!(draft.changes(&facts), [0; 4]);
        assert!(draft.status(&facts).is_empty());
        assert!(
            !facts
                .active
                .visualizer
                .page_settings_differ(&draft.values.visualizer)
        );
    }
}

#[test]
fn the_visualizer_windows_own_values_never_make_a_draft_pending() {
    let mut facts = facts();
    let draft = OptionsDraft::new(&facts, Page::Visualizer);
    // Auto-advance, the mode tabs, and a moved window change these while
    // the draft is open.
    facts.active.visualizer.party_preset = 5;
    facts.active.visualizer.mode = VisualizerMode::Party;
    facts.active.visualizer.window_rect = Some([10.0, 10.0, 800.0, 600.0]);
    assert!(!draft.pending(&facts));
    assert_eq!(draft.changes(&facts), [0; 4]);

    let mut edited = draft.clone();
    edited.values.visualizer.frame_blend = true;
    assert!(edited.pending(&facts));
    assert_eq!(edited.changes(&facts), [0, 0, 0, 1]);
}

#[test]
fn apply_is_blocked_by_a_stale_draft_an_invalid_value_and_a_busy_device() {
    let mut facts = facts();
    let mut draft = edited(&facts);
    // An invalid folder blocks Apply with the same words the page shows.
    draft.values.song_folder_mode = SongFolderMode::Fixed;
    draft.values.fixed_song_folder = Some(PathBuf::from("relative"));
    let invalid = draft.values.validate().unwrap_err();
    assert_eq!(draft.invalid(&facts).as_ref(), Some(&invalid));
    assert_eq!(draft.apply_blocked(&facts), Some(invalid));
    assert_eq!(draft.update(Action::Apply, &facts), None);
    // Audio settings wait while the device is busy, others do not.
    draft.values = facts.active.clone();
    draft.values.show_tooltips = false;
    facts.audio_blocked = Some("An export is running.".into());
    assert_eq!(draft.audio_blocked(&facts), None);
    assert_eq!(draft.apply_blocked(&facts), None);
    draft.values.preview_muted = true;
    assert_eq!(draft.audio_blocked(&facts), Some("An export is running."));
    assert_eq!(
        draft.apply_blocked(&facts).as_deref(),
        Some("An export is running.")
    );
    // A newer active revision makes the draft stale before anything else.
    facts.revision += 1;
    assert!(draft.stale(&facts));
    assert_eq!(draft.apply_blocked(&facts).as_deref(), Some(STALE_DRAFT));
}

#[test]
fn apply_hands_the_values_to_the_session_and_applied_reloads_them() {
    let mut facts = facts();
    let mut draft = edited(&facts);
    let values = draft.values.clone();
    assert_eq!(
        draft.update(Action::Apply, &facts),
        Some(Effect::Apply {
            values: values.clone(),
            revision: 3,
            restored: false,
            close: false,
        })
    );
    // Nothing changes until the Session says so.
    assert!(draft.pending(&facts));
    facts.active = values;
    facts.revision = 4;
    draft.applied(&facts);
    assert!(!draft.pending(&facts) && !draft.stale(&facts));
    assert_eq!(draft.page, Page::Workspace);
    assert_eq!(draft.status(&facts), labels::APPLIED);
    draft.failed("The disk is full.".into());
    assert_eq!(draft.error.as_deref(), Some("The disk is full."));
}

#[test]
fn close_asks_first_only_when_there_is_something_to_lose() {
    let facts = facts();
    let mut clean = OptionsDraft::new(&facts, Page::Audio);
    assert_eq!(clean.update(Action::Close, &facts), Some(Effect::Close));
    let mut draft = edited(&facts);
    assert_eq!(draft.update(Action::Close, &facts), None);
    assert!(draft.confirm_discard);
    assert_eq!(draft.update(Action::KeepEditing, &facts), None);
    assert!(!draft.confirm_discard && draft.pending(&facts));
    draft.update(Action::Close, &facts);
    assert_eq!(draft.update(Action::Discard, &facts), Some(Effect::Close));
    assert!(!draft.confirm_discard);
    // Apply changes from the prompt applies, then closes.
    draft.update(Action::Close, &facts);
    assert!(matches!(
        draft.update(Action::ApplyAndClose, &facts),
        Some(Effect::Apply { close: true, .. })
    ));
    assert!(!draft.confirm_discard);
}

#[test]
fn a_prompt_goes_when_its_draft_becomes_clean() {
    let facts = facts();
    let mut draft = edited(&facts);
    draft.update(Action::Close, &facts);
    draft.settle(&facts);
    assert!(draft.confirm_discard, "a dirty draft keeps its prompt");
    draft.values = facts.active.clone();
    draft.settle(&facts);
    assert!(!draft.confirm_discard);
}

#[test]
fn restore_reload_and_page_actions_stay_in_the_draft() {
    let mut facts = facts();
    facts.active.show_tooltips = false;
    let mut draft = OptionsDraft::new(&facts, Page::Audio);
    assert_eq!(draft.update(Action::Show(Page::Files), &facts), None);
    assert_eq!(draft.page, Page::Files);
    draft.update(Action::Restore, &facts);
    assert_eq!(draft.values, AppOptions::default());
    assert!(draft.restored && draft.pending(&facts));
    assert_eq!(draft.changes(&facts), [0, 1, 0, 0]);
    draft.update(Action::Reload, &facts);
    assert!(!draft.restored && !draft.pending(&facts));
    assert_eq!(draft.page, Page::Files, "Reload keeps the page");
    for (action, effect) in [
        (Action::PickFolder, Effect::PickFolder),
        (Action::SaveCapture, Effect::SaveCapture),
        (Action::OpenLibraries, Effect::OpenLibraries),
    ] {
        assert_eq!(draft.update(action, &facts), Some(effect));
    }
    assert!(!draft.pending(&facts));
}

#[test]
fn restored_defaults_stay_pending_while_they_replace_an_invalid_file() {
    let facts = OptionsFacts {
        invalid: true,
        ..facts()
    };
    let mut draft = OptionsDraft::new(&facts, Page::Audio);
    assert!(!draft.pending(&facts));
    draft.update(Action::Restore, &facts);
    assert!(draft.pending(&facts));
    assert_eq!(draft.changes(&facts), [0; 4]);
    assert_eq!(draft.status(&facts), labels::DEFAULTS_PENDING);
    assert!(matches!(
        draft.update(Action::Apply, &facts),
        Some(Effect::Apply { restored: true, .. })
    ));
}

#[test]
fn a_buffer_target_error_belongs_to_its_target() {
    let facts = OptionsFacts {
        buffer_errors: vec![(PlaybackBufferTarget::Ms20, "Too short.".into())],
        ..facts()
    };
    assert_eq!(
        facts.buffer_error(PlaybackBufferTarget::Ms20),
        Some("Too short.")
    );
    assert_eq!(facts.buffer_error(PlaybackBufferTarget::Ms40), None);
}

#[test]
fn a_new_unavailable_fixed_folder_blocks_apply_but_an_accepted_one_keeps_its_fallback() {
    let mut facts = facts();
    let missing = std::env::temp_dir().join(format!(
        "mixjam-missing-options-folder-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    assert!(!missing.exists());
    let mut draft = OptionsDraft::new(&facts, Page::Files);
    draft.values.song_folder_mode = SongFolderMode::Fixed;
    draft.values.fixed_song_folder = Some(missing);
    let reason = draft.values.validate_apply().unwrap_err();
    assert_eq!(draft.apply_blocked(&facts), Some(reason));
    assert_eq!(draft.update(Action::Apply, &facts), None);
    // An accepted folder can disappear. Its unchanged path must not block
    // unrelated edits, since the Session keeps its dialog-folder fallback.
    facts.active = draft.values.clone();
    draft.values.show_tooltips = !facts.active.show_tooltips;
    assert_eq!(draft.apply_blocked(&facts), None);
    assert!(matches!(
        draft.update(Action::Apply, &facts),
        Some(Effect::Apply { .. })
    ));
}

#[test]
fn a_fixed_folder_is_checked_once_a_second_and_again_at_apply() {
    let facts = facts();
    let root = reserve_settings_folder();
    let folder = root.join("songs");
    let mut draft = OptionsDraft::new(&facts, Page::Files);
    draft.values.song_folder_mode = SongFolderMode::Fixed;
    draft.values.fixed_song_folder = Some(folder.clone());
    let missing = draft.invalid(&facts).expect("The folder does not exist.");
    // The window asks every frame. The answer holds, so a slow folder is not
    // asked about each time.
    std::fs::create_dir(&folder).unwrap();
    assert_eq!(draft.invalid(&facts), Some(missing));
    assert!(draft.apply_blocked(&facts).is_some());
    // Apply asks the file system again, and finds the folder.
    assert!(matches!(
        draft.update(Action::Apply, &facts),
        Some(Effect::Apply { .. })
    ));
    assert_eq!(draft.invalid(&facts), None);
}

#[test]
fn applying_a_missing_fixed_folder_records_the_error_and_closes_the_prompt() {
    let facts = facts();
    let root = reserve_settings_folder();
    let folder = root.join("songs");
    std::fs::create_dir(&folder).unwrap();
    let mut draft = OptionsDraft::new(&facts, Page::Files);
    draft.values.song_folder_mode = SongFolderMode::Fixed;
    draft.values.fixed_song_folder = Some(folder.clone());
    assert_eq!(draft.apply_blocked(&facts), None);
    draft.update(Action::Close, &facts);
    assert!(draft.confirm_discard);
    std::fs::remove_dir(&folder).unwrap();
    assert_eq!(draft.update(Action::ApplyAndClose, &facts), None);
    assert!(!draft.confirm_discard);
    assert!(draft.error.is_some());
}
