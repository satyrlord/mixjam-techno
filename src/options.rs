//! Application preferences. These values are independent of songs and exports.
use crate::playback_quality::PlaybackQuality;
pub use crate::playback_quality::{DriveOversampling, Oversampling, SampleQuality};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
};

mod cadence;
pub use cadence::{PARTY_AUTO_ADVANCE_CHOICES, PartyCadence};

pub const SCHEMA_VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlaybackBufferTarget {
    #[serde(rename = "automatic")]
    Automatic,
    #[serde(rename = "20ms")]
    Ms20,
    #[default]
    #[serde(rename = "40ms")]
    Ms40,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MeterDisplayRate {
    #[default]
    Normal,
    Reduced,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StartingModule {
    #[default]
    Sounds,
    Mixer,
    Mastering,
    Effects,
}

/// The application's visual theme. Every theme keeps the same layout,
/// controls, and features; only appearance and typography change.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Theme {
    #[default]
    Studio,
    Aero,
    Vintage,
}

impl Theme {
    pub const ALL: [Self; 3] = [Self::Studio, Self::Aero, Self::Vintage];
}

/// The height of an arrangement row in points.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LaneHeight {
    #[serde(rename = "20px")]
    Px20,
    #[default]
    #[serde(rename = "30px")]
    Px30,
    #[serde(rename = "40px")]
    Px40,
}

impl LaneHeight {
    pub const ALL: [Self; 3] = [Self::Px20, Self::Px30, Self::Px40];

    pub fn points(self) -> f32 {
        match self {
            Self::Px20 => 20.0,
            Self::Px30 => 30.0,
            Self::Px40 => 40.0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VisualizerMode {
    #[default]
    Analyzer,
    Sample,
    Party,
}

impl VisualizerMode {
    pub const ALL: [Self; 3] = [Self::Analyzer, Self::Sample, Self::Party];

    pub fn label(self) -> &'static str {
        match self {
            Self::Analyzer => "Analyzer",
            Self::Sample => "Sample",
            Self::Party => "Party",
        }
    }
}

/// The most frames a second that the Visualizer draws.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum VisualizerFrameRate {
    #[serde(rename = "30fps")]
    Fps30,
    #[default]
    #[serde(rename = "60fps")]
    Fps60,
}

impl VisualizerFrameRate {
    pub const ALL: [Self; 2] = [Self::Fps30, Self::Fps60];

    pub fn fps(self) -> u32 {
        match self {
            Self::Fps30 => 30,
            Self::Fps60 => 60,
        }
    }

    /// The time between two frames, in seconds.
    pub fn interval(self) -> f32 {
        1.0 / self.fps() as f32
    }
}

/// The corner of the Visualizer that shows the frame counter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ScreenCorner {
    TopLeft,
    #[default]
    TopRight,
    BottomLeft,
    BottomRight,
}

impl ScreenCorner {
    pub const ALL: [Self; 4] = [
        Self::TopLeft,
        Self::TopRight,
        Self::BottomLeft,
        Self::BottomRight,
    ];
}

/// The shaders that Sample and Party modes can show.
pub const VISUALIZER_PRESETS: usize = 105;

/// Thematic scene voyage for Party auto-advance and preset filtering.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PartyVoyage {
    #[default]
    All,
    Semantic,
    Abstract3d,
    WildEarth,
    AncientRealms,
    Arctic,
    NeonFuture,
}

impl PartyVoyage {
    pub const ALL: [Self; 7] = [
        Self::All,
        Self::Semantic,
        Self::Abstract3d,
        Self::WildEarth,
        Self::AncientRealms,
        Self::Arctic,
        Self::NeonFuture,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::All => "All scenes",
            Self::Semantic => "Semantic",
            Self::Abstract3d => "Abstract & 3D",
            Self::WildEarth => "Wild Earth",
            Self::AncientRealms => "Ancient Realms",
            Self::Arctic => "Arctic",
            Self::NeonFuture => "Neon Future",
        }
    }
}

/// Thematic voyage choices shared by the Visualizer toolbar, Export MP4, and Options page.
pub const PARTY_VOYAGE_CHOICES: [(PartyVoyage, &str); 7] = [
    (PartyVoyage::All, PartyVoyage::All.label()),
    (PartyVoyage::Semantic, PartyVoyage::Semantic.label()),
    (PartyVoyage::Abstract3d, PartyVoyage::Abstract3d.label()),
    (PartyVoyage::WildEarth, PartyVoyage::WildEarth.label()),
    (
        PartyVoyage::AncientRealms,
        PartyVoyage::AncientRealms.label(),
    ),
    (PartyVoyage::Arctic, PartyVoyage::Arctic.label()),
    (PartyVoyage::NeonFuture, PartyVoyage::NeonFuture.label()),
];

/// The film grain's opacity when the options file does not give one.
pub const DEFAULT_GRAIN_OPACITY: f32 = 0.35;
/// The minimum song time (in seconds) before Auto-advance repeats a landscape
/// or passage when the options file does not give one.
pub const DEFAULT_REPEAT_COOLDOWN_SECONDS: u32 = 180;
/// The shortest configurable scene repeat cooldown (in seconds).
pub const MIN_REPEAT_COOLDOWN_SECONDS: u32 = 60;
/// The longest configurable scene repeat cooldown (in seconds).
pub const MAX_REPEAT_COOLDOWN_SECONDS: u32 = 1200;
/// The step size (in seconds) for the scene repeat cooldown slider.
pub const REPEAT_COOLDOWN_STEP_SECONDS: u32 = 30;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct VisualizerOptions {
    pub mode: VisualizerMode,
    pub window_rect: Option<[f32; 4]>,
    pub smoothing: crate::analysis::SpectrumSmoothing,
    pub tilt: crate::analysis::DisplayTilt,
    pub reference_slope_db_per_oct: f32,
    pub channel_mode: crate::analysis::ChannelMode,
    pub reset_on_play: bool,
    /// A preset past the last, from a build with more of them, loads as the
    /// first.
    #[serde(deserialize_with = "preset_in_range")]
    pub party_preset: usize,
    /// Keep a saved setup from before automatic tours on its manual scene.
    #[serde(default)]
    pub party_auto_advance: bool,
    /// Only an explicit timing choice delegates the cadence to the director.
    #[serde(default)]
    pub party_auto_advance_semantic: bool,
    /// Saved Visualizer settings before Sections mode used a fixed cadence.
    #[serde(default)]
    pub party_auto_advance_sections: bool,
    pub party_auto_advance_bars: u32,
    /// Saved settings without a Voyage use the original All scenes order.
    #[serde(default)]
    pub party_voyage: PartyVoyage,
    /// Minimum song time (in seconds) before Auto-advance repeats a landscape or
    /// passage.
    pub party_repeat_cooldown_seconds: u32,
    pub frame_rate: VisualizerFrameRate,
    pub film_grain: bool,
    /// How strong the film grain is, from 0 to 1.
    pub grain_opacity: f32,
    pub frame_blend: bool,
    pub fps_counter: bool,
    pub fps_counter_corner: ScreenCorner,
}

fn preset_in_range<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<usize, D::Error> {
    let preset = usize::deserialize(deserializer)?;
    Ok(if preset < VISUALIZER_PRESETS {
        preset
    } else {
        0
    })
}

impl Default for VisualizerOptions {
    fn default() -> Self {
        let analyzer = crate::analysis::AnalyzerConfig::default();
        Self {
            mode: VisualizerMode::Analyzer,
            window_rect: None,
            smoothing: analyzer.smoothing,
            tilt: analyzer.tilt,
            reference_slope_db_per_oct: analyzer.reference_slope_db_per_oct,
            channel_mode: analyzer.channel_mode,
            reset_on_play: analyzer.reset_on_play,
            party_preset: 0,
            party_auto_advance: true,
            party_auto_advance_semantic: false,
            party_auto_advance_sections: true,
            party_auto_advance_bars: 16,
            party_voyage: PartyVoyage::Semantic,
            party_repeat_cooldown_seconds: DEFAULT_REPEAT_COOLDOWN_SECONDS,
            frame_rate: VisualizerFrameRate::Fps60,
            film_grain: false,
            grain_opacity: DEFAULT_GRAIN_OPACITY,
            frame_blend: false,
            fps_counter: false,
            fps_counter_corner: ScreenCorner::TopRight,
        }
    }
}

impl VisualizerOptions {
    pub fn analyzer_config(&self) -> crate::analysis::AnalyzerConfig {
        crate::analysis::AnalyzerConfig {
            smoothing: self.smoothing,
            tilt: self.tilt,
            reference_slope_db_per_oct: self.reference_slope_db_per_oct,
            channel_mode: self.channel_mode,
            reset_on_play: self.reset_on_play,
        }
    }

    /// These values, with the settings of the Options window's Visualizer page
    /// taken from `page`. The values that only the Visualizer window sets
    /// (mode, geometry, the Analyzer's display, and the preset) stay.
    pub fn with_page_settings(&self, page: &Self) -> Self {
        let mut merged = Self {
            reset_on_play: page.reset_on_play,
            party_auto_advance: page.party_auto_advance,
            party_voyage: page.party_voyage,
            party_repeat_cooldown_seconds: page.party_repeat_cooldown_seconds,
            frame_rate: page.frame_rate,
            film_grain: page.film_grain,
            grain_opacity: page.grain_opacity,
            frame_blend: page.frame_blend,
            fps_counter: page.fps_counter,
            fps_counter_corner: page.fps_counter_corner,
            ..self.clone()
        };
        let cadence = page.party_auto_advance_cadence();
        if self.party_auto_advance_cadence() != cadence {
            merged.set_party_auto_advance_cadence(cadence);
        }
        merged
    }

    /// The Visualizer page's settings differ.
    pub fn page_settings_differ(&self, other: &Self) -> bool {
        self.with_page_settings(other) != *self
    }

    pub fn validate(&self) -> Result<(), String> {
        validate_window_rect(self.window_rect)?;
        if !self.reference_slope_db_per_oct.is_finite()
            || !(-12.0..=6.0).contains(&self.reference_slope_db_per_oct)
        {
            return Err("Reference slope must be from -12 to +6 dB/oct.".into());
        }
        if !(1..=256).contains(&self.party_auto_advance_bars) {
            return Err("Party auto-advance bars must be from 1 to 256.".into());
        }
        if !(MIN_REPEAT_COOLDOWN_SECONDS..=MAX_REPEAT_COOLDOWN_SECONDS)
            .contains(&self.party_repeat_cooldown_seconds)
        {
            return Err("Repeat cooldown must be from 1 to 20 minutes.".into());
        }
        if !(0.0..=1.0).contains(&self.grain_opacity) {
            return Err("Grain opacity must be from 0 to 100%.".into());
        }
        validate_preset(self.party_preset)?;
        Ok(())
    }
}

fn validate_window_rect(rect: Option<[f32; 4]>) -> Result<(), String> {
    if let Some(rect) = rect {
        let valid = rect.into_iter().all(f32::is_finite) && rect[2] >= 480.0 && rect[3] >= 320.0;
        if !valid {
            return Err("Visualizer window geometry must be finite and at least 480x320.".into());
        }
    }
    Ok(())
}

fn validate_preset(preset: usize) -> Result<(), String> {
    if preset >= VISUALIZER_PRESETS {
        return Err(format!(
            "The Visualizer scene must be from 0 to {}.",
            VISUALIZER_PRESETS - 1
        ));
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SongFolderMode {
    #[default]
    LastUsed,
    Fixed,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppOptions {
    pub schema_version: u32,
    pub drive_playback_oversampling: DriveOversampling,
    pub master_playback_oversampling: Oversampling,
    /// Added after schema 1 was released, so a file without it loads at High.
    #[serde(default)]
    pub sample_playback_quality: SampleQuality,
    pub preview_level_db: f64,
    pub preview_muted: bool,
    pub playback_buffer_target: PlaybackBufferTarget,
    pub meter_display_rate: MeterDisplayRate,
    pub follow_on_startup: bool,
    pub show_section_bookmarks: bool,
    pub starting_module: StartingModule,
    pub show_tooltips: bool,
    /// Added after schema 1 was released, so a file without it loads Studio.
    #[serde(default)]
    pub theme: Theme,
    /// Added after schema 1 was released, so a file without it loads at 30 px.
    #[serde(default)]
    pub lane_height: LaneHeight,
    pub song_folder_mode: SongFolderMode,
    pub fixed_song_folder: Option<PathBuf>,
    /// Added after schema 1 was released, so an older file checks on startup.
    #[serde(default = "default_true")]
    pub check_updates_on_startup: bool,
    /// Added after schema 1 was released, so an older file loads Visualizer defaults.
    #[serde(default)]
    pub visualizer: VisualizerOptions,
}

fn default_true() -> bool {
    true
}

impl Default for AppOptions {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            drive_playback_oversampling: DriveOversampling::TwoX,
            master_playback_oversampling: Oversampling::FourX,
            sample_playback_quality: SampleQuality::High,
            preview_level_db: 0.0,
            preview_muted: false,
            playback_buffer_target: PlaybackBufferTarget::Ms40,
            meter_display_rate: MeterDisplayRate::Normal,
            follow_on_startup: true,
            show_section_bookmarks: true,
            starting_module: StartingModule::Sounds,
            show_tooltips: true,
            theme: Theme::Studio,
            lane_height: LaneHeight::Px30,
            song_folder_mode: SongFolderMode::LastUsed,
            fixed_song_folder: None,
            check_updates_on_startup: true,
            visualizer: VisualizerOptions::default(),
        }
    }
}

impl AppOptions {
    pub fn playback_quality(&self) -> PlaybackQuality {
        PlaybackQuality {
            drive: self.drive_playback_oversampling,
            master: self.master_playback_oversampling,
            samples: self.sample_playback_quality,
        }
    }

    pub fn quality_reduced(&self) -> bool {
        self.playback_quality() != PlaybackQuality::FULL
    }

    pub fn preview_gain(&self) -> f32 {
        if self.preview_muted {
            0.0
        } else {
            crate::engine::db_to_amplitude(self.preview_level_db as f32)
        }
    }

    /// Only fields that affect sound or the output stream require a stopped transport.
    pub fn audio_changed(&self, other: &Self) -> bool {
        self.playback_quality() != other.playback_quality()
            || self.preview_level_db != other.preview_level_db
            || self.preview_muted != other.preview_muted
            || self.playback_buffer_target != other.playback_buffer_target
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version != SCHEMA_VERSION {
            return Err("The options schema version is not supported.".into());
        }
        if !self.preview_level_db.is_finite() || !(-30.0..=0.0).contains(&self.preview_level_db) {
            return Err("Preview level must be from -30 to 0 dB.".into());
        }
        if self
            .fixed_song_folder
            .as_ref()
            .is_some_and(|path| !path.is_absolute())
        {
            return Err("Select an absolute fixed song folder.".into());
        }
        if self.song_folder_mode == SongFolderMode::Fixed && self.fixed_song_folder.is_none() {
            return Err("Select a fixed song folder.".into());
        }
        self.visualizer.validate()?;
        Ok(())
    }

    pub fn validate_apply(&self) -> Result<(), String> {
        self.validate()?;
        if self.song_folder_mode == SongFolderMode::Fixed
            && !self
                .fixed_song_folder
                .as_ref()
                .is_some_and(|path| path.is_dir())
        {
            return Err("The fixed song folder is unavailable. Select an existing folder.".into());
        }
        Ok(())
    }
}

pub(crate) struct LoadedOptions {
    pub values: AppOptions,
    pub error: Option<String>,
    pub invalid: bool,
    pub future: bool,
}

pub(crate) fn load(root: &Path) -> LoadedOptions {
    let mut loaded = LoadedOptions {
        values: AppOptions::default(),
        error: None,
        invalid: false,
        future: false,
    };
    let file = match fs::File::open(root.join("options.json")) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            loaded.values.show_section_bookmarks = crate::project_io::load_section_bookmarks(root);
            return loaded;
        }
        Err(error) => {
            loaded.invalid = true;
            loaded.error = Some(format!(
                "Cannot read options: {error}. Safe defaults are active."
            ));
            return loaded;
        }
    };
    let parsed: Result<AppOptions, String> = (|| {
        let mut bytes = Vec::new();
        file.take(64 * 1024 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        if bytes.len() > 64 * 1024 {
            return Err("The options file is too large.".into());
        }
        let raw: serde_json::Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        if raw
            .get("schemaVersion")
            .and_then(|v| v.as_u64())
            .is_some_and(|v| v > u64::from(SCHEMA_VERSION))
        {
            loaded.future = true;
            return Err(
                "This options file needs a newer application. Persistent writes are blocked."
                    .into(),
            );
        }
        // Parse the original bytes so duplicate keys are rejected by the typed reader.
        let values: AppOptions = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        values.validate()?;
        Ok(values)
    })();
    match parsed {
        Ok(values) => {
            if values.song_folder_mode == SongFolderMode::Fixed
                && !values
                    .fixed_song_folder
                    .as_ref()
                    .is_some_and(|path| path.is_dir())
            {
                loaded.error = Some(
                    "The fixed song folder is unavailable. Song dialogs use the last used folder."
                        .into(),
                );
            }
            loaded.values = values;
        }
        Err(error) => {
            loaded.invalid = !loaded.future;
            loaded.error = Some(format!(
                "Cannot load options: {error} Safe defaults are active."
            ));
        }
    }
    loaded
}

pub(crate) fn save(root: &Path, values: &AppOptions) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(values).map_err(|e| e.to_string())?;
    fs::create_dir_all(root).map_err(|e| format!("Cannot create the settings folder: {e}"))?;
    crate::atomic_file::write(&root.join("options.json"), &bytes)
        .map_err(|e| format!("Cannot save options: {e}"))
}

/// Which workspace panels are open. The panel switches change it directly,
/// without the Options window, so it lives in its own file beside
/// `options.json` and never makes an Options draft stale.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WorkspaceLayout {
    /// The tool rail prints each tool's name under its icon; off, it shows icons only.
    pub tool_names: bool,
    /// The lower panel shows its board; off, the whole lower panel folds away.
    pub boards: bool,
    /// The score fills the window: the tool rail, the Sounds panel, the
    /// Inspector, and the lower panel hide, and their own settings above are
    /// kept for when it is restored.
    pub maximised: bool,
    /// The Sounds panel below the score is open; off, it folds to a named
    /// bar.
    pub sounds: bool,
    /// The song overview shows above the score; off, it folds to a named bar.
    pub overview: bool,
    /// The Inspector at the right of the score is open; off, it folds to a
    /// named strip.
    pub inspector: bool,
}

impl Default for WorkspaceLayout {
    fn default() -> Self {
        Self {
            tool_names: true,
            boards: true,
            maximised: false,
            sounds: false,
            overview: true,
            inspector: true,
        }
    }
}

const LAYOUT_FILE: &str = "layout.json";

/// The saved layout. A missing or unreadable file gives the default layout;
/// fields that a later version adds or drops are ignored.
pub(crate) fn load_layout(root: &Path) -> WorkspaceLayout {
    let Ok(file) = fs::File::open(root.join(LAYOUT_FILE)) else {
        return WorkspaceLayout::default();
    };
    let mut bytes = Vec::new();
    if file.take(64 * 1024).read_to_end(&mut bytes).is_err() {
        return WorkspaceLayout::default();
    }
    serde_json::from_slice(&bytes).unwrap_or_default()
}

pub(crate) fn save_layout(root: &Path, layout: WorkspaceLayout) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(&layout).map_err(|e| e.to_string())?;
    fs::create_dir_all(root).map_err(|e| format!("Cannot create the settings folder: {e}"))?;
    crate::atomic_file::write(&root.join(LAYOUT_FILE), &bytes)
        .map_err(|e| format!("Cannot save the panel layout: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn root() -> crate::test_folder::TestFolder {
        crate::test_folder::TestFolder::new("mixjam-options")
    }
    #[test]
    fn migrates_sections_only_until_options_exist() {
        let root = root();
        crate::project_io::save_section_bookmarks(&root, false).unwrap();
        assert!(!load(&root).values.show_section_bookmarks);
        save(&root, &AppOptions::default()).unwrap();
        assert!(load(&root).values.show_section_bookmarks);
        assert_eq!(
            fs::read(root.join("section-bookmarks.json")).unwrap(),
            b"false"
        );
    }
    #[test]
    fn sample_playback_quality_persists_and_older_files_load_at_high() {
        let root = root();
        let low = AppOptions {
            sample_playback_quality: SampleQuality::Low,
            ..AppOptions::default()
        };
        save(&root, &low).unwrap();
        let loaded = load(&root);
        assert_eq!(loaded.values, low);
        assert!(loaded.values.quality_reduced());
        assert_eq!(loaded.values.playback_quality().samples, SampleQuality::Low);
        // A schema 1 file saved before the setting existed.
        let mut raw = serde_json::to_value(AppOptions::default()).unwrap();
        raw.as_object_mut()
            .unwrap()
            .remove("samplePlaybackQuality")
            .unwrap();
        fs::write(root.join("options.json"), serde_json::to_vec(&raw).unwrap()).unwrap();
        let loaded = load(&root);
        assert!(loaded.error.is_none());
        assert_eq!(loaded.values, AppOptions::default());
        assert_eq!(loaded.values.sample_playback_quality, SampleQuality::High);
        assert!(!loaded.values.quality_reduced());
        assert!(AppOptions::default().audio_changed(&low));
    }

    struct EnumOptionCase<'a, T> {
        field: &'a str,
        default_val: T,
        all: &'a [T],
        build: fn(T) -> AppOptions,
        read: fn(&AppOptions) -> T,
        expected_json_fragment: &'a str,
        bad_values: [serde_json::Value; 2],
    }

    fn assert_enum_option_roundtrip<T>(root: &Path, case: EnumOptionCase<'_, T>)
    where
        T: Copy + Eq + std::fmt::Debug,
    {
        let mut raw = serde_json::to_value(AppOptions::default()).unwrap();
        raw.as_object_mut().unwrap().remove(case.field).unwrap();
        fs::write(root.join("options.json"), serde_json::to_vec(&raw).unwrap()).unwrap();
        let loaded = load(root);
        assert!(loaded.error.is_none() && !loaded.invalid && !loaded.future);
        assert_eq!((case.read)(&loaded.values), case.default_val);
        for &val in case.all {
            let values = (case.build)(val);
            save(root, &values).unwrap();
            let loaded = load(root);
            assert!(loaded.error.is_none());
            assert_eq!(loaded.values, values);
            assert!(!AppOptions::default().audio_changed(&values));
        }
        let text = String::from_utf8(fs::read(root.join("options.json")).unwrap()).unwrap();
        assert!(text.contains(case.expected_json_fragment), "{text}");
        for value in case.bad_values {
            let mut raw = serde_json::to_value(AppOptions::default()).unwrap();
            raw[case.field] = value;
            fs::write(root.join("options.json"), serde_json::to_vec(&raw).unwrap()).unwrap();
            let loaded = load(root);
            assert!(loaded.invalid);
            assert_eq!(loaded.values, AppOptions::default());
        }
    }

    #[test]
    fn theme_persists_older_files_load_studio_and_it_is_not_an_audio_change() {
        let root = root();
        assert_eq!(AppOptions::default().theme, Theme::Studio);
        assert_enum_option_roundtrip(
            &root,
            EnumOptionCase {
                field: "theme",
                default_val: Theme::Studio,
                all: &Theme::ALL,
                build: |theme| AppOptions {
                    theme,
                    ..AppOptions::default()
                },
                read: |opts| opts.theme,
                expected_json_fragment: "\"theme\": \"vintage\"",
                bad_values: [serde_json::json!("Aero"), serde_json::json!(1)],
            },
        );
        // A future schema stays blocked even with a theme this version knows.
        let mut raw = serde_json::to_value(AppOptions::default()).unwrap();
        raw["schemaVersion"] = serde_json::json!(2);
        raw["theme"] = serde_json::json!("aero");
        let bytes = serde_json::to_vec(&raw).unwrap();
        fs::write(root.join("options.json"), &bytes).unwrap();
        let loaded = load(&root);
        assert!(loaded.future);
        assert_eq!(loaded.values.theme, Theme::Studio);
        assert_eq!(fs::read(root.join("options.json")).unwrap(), bytes);
    }

    #[test]
    fn lane_height_persists_older_files_load_30px_and_it_is_not_an_audio_change() {
        let root = root();
        assert_eq!(AppOptions::default().lane_height, LaneHeight::Px30);
        assert_enum_option_roundtrip(
            &root,
            EnumOptionCase {
                field: "laneHeight",
                default_val: LaneHeight::Px30,
                all: &LaneHeight::ALL,
                build: |lane_height| AppOptions {
                    lane_height,
                    ..AppOptions::default()
                },
                read: |opts| opts.lane_height,
                expected_json_fragment: "\"laneHeight\": \"40px\"",
                bad_values: [serde_json::json!("36px"), serde_json::json!(30)],
            },
        );
        assert_eq!(LaneHeight::ALL.map(LaneHeight::points), [20.0, 30.0, 40.0]);
    }

    #[test]
    fn corrupt_and_future_files_remain_intact() {
        let root = root();
        for bytes in [
            b"broken".as_slice(),
            b"{\"schemaVersion\":999,\"futureField\":true}".as_slice(),
        ] {
            fs::write(root.join("options.json"), bytes).unwrap();
            let result = load(&root);
            assert_eq!(result.values, AppOptions::default());
            assert!(result.error.is_some());
            assert_eq!(fs::read(root.join("options.json")).unwrap(), bytes);
        }
        assert!(load(&root).future);
    }
    #[test]
    fn rejects_invalid_types_ranges_versions_and_duplicate_keys() {
        let root = root();
        for (key, value) in [
            ("previewLevelDb", serde_json::json!(-31)),
            ("previewLevelDb", serde_json::json!(-30.00000001)),
            ("previewLevelDb", serde_json::json!(1)),
            ("previewMuted", serde_json::json!("false")),
            ("drivePlaybackOversampling", serde_json::json!("8x")),
            ("samplePlaybackQuality", serde_json::json!("medium")),
            ("schemaVersion", serde_json::json!(0)),
        ] {
            let mut raw = serde_json::to_value(AppOptions::default()).unwrap();
            raw[key] = value;
            fs::write(root.join("options.json"), serde_json::to_vec(&raw).unwrap()).unwrap();
            assert!(load(&root).invalid);
        }
        let text = serde_json::to_string(&AppOptions::default())
            .unwrap()
            .replacen("{", "{\"previewMuted\":true,", 1);
        fs::write(root.join("options.json"), text).unwrap();
        assert!(load(&root).invalid);
        let options = AppOptions {
            preview_level_db: f64::NAN,
            ..AppOptions::default()
        };
        assert!(options.validate().is_err());
    }

    #[test]
    fn prerelease_drive_quality_loads_without_discarding_other_options() {
        let root = root();
        let options = AppOptions {
            theme: Theme::Vintage,
            ..AppOptions::default()
        };
        let mut draft = serde_json::to_value(&options).unwrap();
        draft["drivePlaybackOversampling"] = serde_json::json!("4x");
        fs::write(
            root.join("options.json"),
            serde_json::to_vec(&draft).unwrap(),
        )
        .unwrap();
        let migrated = load(&root);
        assert!(!migrated.invalid);
        assert_eq!(migrated.values, options);
        let resaved = serde_json::to_value(&migrated.values).unwrap();
        assert_eq!(resaved["drivePlaybackOversampling"], "2x");
    }
    #[test]
    fn layout_round_trips_and_a_bad_file_gives_the_default_layout() {
        let root = root();
        assert_eq!(load_layout(&root), WorkspaceLayout::default());
        let layout = WorkspaceLayout {
            tool_names: false,
            boards: false,
            maximised: true,
            sounds: true,
            overview: false,
            inspector: false,
        };
        save_layout(&root, layout).unwrap();
        assert_eq!(load_layout(&root), layout);
        fs::write(
            root.join(LAYOUT_FILE),
            br#"{"toolNames":false,"dock":true}"#,
        )
        .unwrap();
        assert_eq!(
            load_layout(&root),
            WorkspaceLayout {
                tool_names: false,
                ..WorkspaceLayout::default()
            }
        );
        fs::write(root.join(LAYOUT_FILE), b"not json").unwrap();
        assert_eq!(load_layout(&root), WorkspaceLayout::default());
    }

    #[test]
    fn new_visualizers_match_by_section_without_replacing_saved_choices() {
        let fresh = VisualizerOptions::default();
        assert!(fresh.party_auto_advance);
        assert_eq!(fresh.party_voyage, PartyVoyage::Semantic);
        assert_eq!(fresh.party_auto_advance_cadence(), PartyCadence::Sections);

        let legacy: VisualizerOptions = serde_json::from_str(r#"{"partyPreset":3}"#).unwrap();
        assert!(!legacy.party_auto_advance);
        assert_eq!(legacy.party_voyage, PartyVoyage::All);
        assert_eq!(legacy.party_preset, 3);

        let manual = VisualizerOptions {
            party_auto_advance: false,
            party_voyage: PartyVoyage::Abstract3d,
            ..fresh
        };
        let saved = serde_json::to_value(&manual).unwrap();
        assert_eq!(
            serde_json::from_value::<VisualizerOptions>(saved).unwrap(),
            manual
        );
    }

    #[test]
    fn visualizer_options_persist_and_older_files_load_defaults() {
        let root = root();
        let mut raw = serde_json::to_value(AppOptions::default()).unwrap();
        raw.as_object_mut().unwrap().remove("visualizer").unwrap();
        fs::write(root.join("options.json"), serde_json::to_vec(&raw).unwrap()).unwrap();
        let loaded = load(&root);
        assert!(loaded.error.is_none() && !loaded.invalid);
        assert_eq!(loaded.values.visualizer, VisualizerOptions::default());

        let custom = AppOptions {
            visualizer: VisualizerOptions {
                mode: VisualizerMode::Party,
                window_rect: Some([120.0, 80.0, 960.0, 640.0]),
                smoothing: crate::analysis::SpectrumSmoothing::Twelfth,
                tilt: crate::analysis::DisplayTilt::Three,
                reference_slope_db_per_oct: -3.0,
                channel_mode: crate::analysis::ChannelMode::Side,
                reset_on_play: false,
                party_preset: 3,
                party_auto_advance: true,
                party_auto_advance_semantic: false,
                party_auto_advance_sections: false,
                party_auto_advance_bars: 32,
                party_voyage: PartyVoyage::Arctic,
                party_repeat_cooldown_seconds: 600,
                frame_rate: VisualizerFrameRate::Fps30,
                film_grain: true,
                grain_opacity: 0.5,
                frame_blend: true,
                fps_counter: true,
                fps_counter_corner: ScreenCorner::BottomLeft,
            },
            ..AppOptions::default()
        };
        assert!(!AppOptions::default().audio_changed(&custom));
        save(&root, &custom).unwrap();
        let reloaded = load(&root);
        assert_eq!(reloaded.values, custom);

        let mut semantic_opts = custom.clone();
        semantic_opts.visualizer.party_voyage = PartyVoyage::Semantic;
        save(&root, &semantic_opts).unwrap();
        assert_eq!(
            load(&root).values.visualizer.party_voyage,
            PartyVoyage::Semantic
        );

        let mut legacy_val = serde_json::to_value(&custom).unwrap();
        legacy_val["visualizer"]
            .as_object_mut()
            .unwrap()
            .remove("partyAutoAdvanceSemantic");
        legacy_val["visualizer"]
            .as_object_mut()
            .unwrap()
            .remove("partyAutoAdvanceSections");
        legacy_val["visualizer"]
            .as_object_mut()
            .unwrap()
            .remove("partyVoyage");
        legacy_val["visualizer"]
            .as_object_mut()
            .unwrap()
            .remove("partyRepeatCooldownSeconds");
        legacy_val["visualizer"]["samplePreset"] = serde_json::json!(7);
        fs::write(
            root.join("options.json"),
            serde_json::to_vec(&legacy_val).unwrap(),
        )
        .unwrap();
        let legacy_loaded = load(&root);
        assert!(legacy_loaded.error.is_none() && !legacy_loaded.invalid);
        let expected_legacy = AppOptions {
            visualizer: VisualizerOptions {
                party_voyage: PartyVoyage::All,
                party_repeat_cooldown_seconds: DEFAULT_REPEAT_COOLDOWN_SECONDS,
                ..custom.visualizer.clone()
            },
            ..custom.clone()
        };
        assert_eq!(legacy_loaded.values, expected_legacy);

        let mut bad = custom.clone();
        bad.visualizer.window_rect = Some([0.0, 0.0, 100.0, 100.0]);
        assert!(bad.validate().is_err());
        bad.visualizer.window_rect = None;
        bad.visualizer.party_auto_advance_bars = 0;
        assert!(bad.validate().is_err());
        bad.visualizer.party_auto_advance_bars = 16;
        bad.visualizer.party_preset = VISUALIZER_PRESETS;
        assert!(bad.validate().is_err());
        bad.visualizer.party_preset = 0;
        for opacity in [-0.1, 1.5, f32::NAN] {
            bad.visualizer.grain_opacity = opacity;
            assert!(bad.validate().is_err(), "{opacity}");
        }

        // A preset that an older build had, past the last of this one, loads
        // as the first; the Flash limit and Shutter blur of older builds are gone.
        let mut older = serde_json::to_value(&custom).unwrap();
        older["visualizer"]["partyPreset"] = serde_json::json!(VISUALIZER_PRESETS + 1);
        older["visualizer"]["flashLimit"] = serde_json::json!(true);
        older["visualizer"]["shutterBlur"] = serde_json::json!(true);
        fs::write(
            root.join("options.json"),
            serde_json::to_vec(&older).unwrap(),
        )
        .unwrap();
        let older = load(&root);
        assert!(older.error.is_none() && !older.invalid);
        assert_eq!(older.values.visualizer.party_preset, 0);

        // A value that is not valid is an invalid file, as for other options.
        for (key, value) in [
            ("mode", serde_json::json!("unknown")),
            ("partyVoyage", serde_json::json!("mars")),
            ("frameRate", serde_json::json!("120fps")),
            ("fpsCounterCorner", serde_json::json!("middle")),
            ("grainOpacity", serde_json::json!(2.0)),
            (
                "partyRepeatCooldownSeconds",
                serde_json::json!(MIN_REPEAT_COOLDOWN_SECONDS - 1),
            ),
            (
                "partyRepeatCooldownSeconds",
                serde_json::json!(MAX_REPEAT_COOLDOWN_SECONDS + 1),
            ),
        ] {
            let mut raw = serde_json::to_value(&custom).unwrap();
            raw["visualizer"][key] = value;
            fs::write(root.join("options.json"), serde_json::to_vec(&raw).unwrap()).unwrap();
            let loaded = load(&root);
            assert!(loaded.invalid && loaded.error.is_some());
            assert_eq!(loaded.values, AppOptions::default());
        }
    }
}
