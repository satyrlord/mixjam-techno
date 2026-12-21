//! Every word that the Options window shows or names, in one place. The
//! window and its tests both read these, so a renamed control changes here
//! only. The backend's option values carry no labels.
use super::draft::Page;
use mixjam_techno::application::options::{
    DriveOversampling, LaneHeight, MeterDisplayRate, Oversampling, PlaybackBufferTarget,
    SampleQuality, ScreenCorner, SongFolderMode, StartingModule, Theme, VisualizerFrameRate,
};

/// The window's title and identity.
pub(crate) const WINDOW: &str = "Options";

// Footer and prompt actions.
pub(crate) const APPLY: &str = "Apply";
pub(crate) const CANCEL: &str = "Cancel";
pub(crate) const CLOSE: &str = "Close";
pub(crate) const INSTANT_PAGE_NOTE: &str = "Changes on this page take effect right away.";
/// Restore puts the defaults of every page in the draft, not only the
/// page on show; the name says so.
pub(crate) const RESTORE: &str = "Restore all defaults";
pub(crate) const RELOAD: &str = "Reload active options";
pub(crate) const DISCARD: &str = "Discard changes?";
pub(crate) const APPLY_AND_CLOSE: &str = "Apply changes";
pub(crate) const DISCARD_CHANGES: &str = "Discard changes";
pub(crate) const KEEP_EDITING: &str = "Keep editing";

// Footer status and Apply's reasons.
pub(crate) const NOTHING_TO_APPLY: &str = "No unapplied changes.";
pub(crate) const APPLIED: &str = "Options applied.";
pub(crate) const DEFAULTS_PENDING: &str = "Defaults not applied yet";
pub(crate) const DEFAULTS_PROMPT: &str = "Options defaults are not applied yet.";

/// The footer's count, and the page marker's description.
pub(crate) fn unapplied(count: usize) -> String {
    match count {
        1 => "1 unapplied change".into(),
        _ => format!("{count} unapplied changes"),
    }
}

pub(crate) fn page(page: Page) -> &'static str {
    match page {
        Page::Audio => "Audio",
        Page::Workspace => "Workspace",
        Page::Libraries => "Libraries",
        Page::Visualizer => "Visualizer",
        Page::Updates => "Updates",
    }
}

// Audio page.
pub(crate) const PLAYBACK_QUALITY: &str = "Playback quality";
pub(crate) const DRIVE_OVERSAMPLING: &str = "Drive playback oversampling";
pub(crate) const MASTER_OVERSAMPLING: &str = "Master playback oversampling";
pub(crate) const SAMPLE_QUALITY: &str = "Sample playback quality";
pub(crate) const QUALITY_REDUCED: &str = "Playback quality reduced; exports use full quality";
pub(crate) const BUFFER_TARGET: &str = "Playback buffer target";
pub(crate) const DEVICE_DETAILS: &str = "Device details";
pub(crate) const SAVE_CAPTURE: &str = "Save audio capture";
pub(crate) const MONITORING: &str = "Monitoring";
pub(crate) const PREVIEW_LEVEL: &str = "Preview level";
pub(crate) const MUTE_PREVIEWS: &str = "Mute previews";
pub(crate) const METER_RATE: &str = "Meter display rate";

pub(crate) const DRIVE_OVERSAMPLING_CHOICES: [(DriveOversampling, &str); 2] = [
    (DriveOversampling::TwoX, "2x"),
    (DriveOversampling::Off, "Off"),
];
pub(crate) const OVERSAMPLING: [(Oversampling, &str); 2] =
    [(Oversampling::FourX, "4x"), (Oversampling::Off, "Off")];
pub(crate) const SAMPLE_QUALITIES: [(SampleQuality, &str); 2] =
    [(SampleQuality::High, "High"), (SampleQuality::Low, "Low")];
pub(crate) const BUFFER_TARGETS: [(PlaybackBufferTarget, &str); 3] = [
    (PlaybackBufferTarget::Automatic, "Automatic"),
    (PlaybackBufferTarget::Ms20, "20 ms"),
    (PlaybackBufferTarget::Ms40, "40 ms"),
];
pub(crate) const METER_RATES: [(MeterDisplayRate, &str); 2] = [
    (MeterDisplayRate::Normal, "Normal"),
    (MeterDisplayRate::Reduced, "Reduced"),
];

// Workspace page.
pub(crate) const WORKSPACE: &str = "Workspace";
pub(crate) const THEME: &str = "Theme";
pub(crate) const LANE_HEIGHT: &str = "Lane height";
pub(crate) const FOLLOW_ON_STARTUP: &str = "Follow playhead on startup";
pub(crate) const SECTION_BOOKMARKS: &str = "Show section bookmarks";
pub(crate) const STARTING_MODULE: &str = "Starting module";
pub(crate) const SHOW_TOOLTIPS: &str = "Show tooltips";

pub(crate) fn theme(theme: Theme) -> &'static str {
    match theme {
        Theme::Studio => "Studio",
        Theme::Aero => "Aero",
        Theme::Vintage => "Vintage",
    }
}

pub(crate) fn lane_height(height: LaneHeight) -> &'static str {
    match height {
        LaneHeight::Px20 => "20 px",
        LaneHeight::Px30 => "30 px",
        LaneHeight::Px40 => "40 px",
    }
}

pub(crate) const STARTING_MODULES: [(StartingModule, &str); 4] = [
    (StartingModule::Sounds, "Sounds"),
    (StartingModule::Mixer, "Mixer"),
    (StartingModule::Mastering, "Mastering"),
    (StartingModule::Effects, "FX returns"),
];

// Song folders (Workspace) and Updates/Libraries labels.
pub(crate) const SONG_FOLDERS: &str = "Song folders";
pub(crate) const FOLDER_MODE: &str = "Song dialog folder";
pub(crate) const FIXED_FOLDER: &str = "Fixed song folder";
pub(crate) const CHOOSE_FOLDER: &str = "Choose fixed song folder";
pub(crate) const CHECK_UPDATES_ON_STARTUP: &str = "Check for updates on startup";
pub(crate) const BACKDROPS_SECTION: &str = "4K backdrops";
pub(crate) const MANAGE_IN_UPDATES: &str = "Manage in Updates";

pub(crate) const FOLDER_MODES: [(SongFolderMode, &str); 2] = [
    (SongFolderMode::LastUsed, "Last used"),
    (SongFolderMode::Fixed, "Fixed folder"),
];

// Visualizer page.
pub(crate) const PICTURE: &str = "Picture";
pub(crate) const FRAME_RATE: &str = "Frame rate";
pub(crate) const FILM_GRAIN: &str = "Film grain";
pub(crate) const GRAIN_OPACITY: &str = "Grain opacity";
pub(crate) const FPS_COUNTER: &str = "FPS counter";
pub(crate) const FPS_COUNTER_CORNER: &str = "FPS counter position";
pub(crate) const FRAME_BLEND: &str = "Frame blending";
pub(crate) const PARTY_AND_SAMPLE: &str = "Party and Sample";
pub(crate) const AUTO_ADVANCE: &str = "Auto-advance scenes";
pub(crate) const AUTO_ADVANCE_BARS: &str = "Advance timing";
pub(crate) const PARTY_VOYAGE: &str = "Voyage";
pub(crate) const REPEAT_COOLDOWN: &str = "Repeat cooldown";
pub(crate) const ANALYZER: &str = "Analyzer";
pub(crate) const RESET_ON_PLAY: &str = "Reset on Play";

pub(crate) const FRAME_RATES: [(VisualizerFrameRate, &str); 2] = [
    (VisualizerFrameRate::Fps60, "60 FPS"),
    (VisualizerFrameRate::Fps30, "30 FPS"),
];
pub(crate) const SCREEN_CORNERS: [(ScreenCorner, &str); 4] = [
    (ScreenCorner::TopLeft, "Top left"),
    (ScreenCorner::TopRight, "Top right"),
    (ScreenCorner::BottomLeft, "Bottom left"),
    (ScreenCorner::BottomRight, "Bottom right"),
];
pub(crate) use mixjam_techno::application::options::{
    PARTY_AUTO_ADVANCE_CHOICES as AUTO_ADVANCE_BAR_CHOICES, PARTY_VOYAGE_CHOICES,
};
