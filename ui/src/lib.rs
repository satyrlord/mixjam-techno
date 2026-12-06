//! The native egui frontend of MixJam Techno. It reaches the backend only
//! through `mixjam_techno::application`; see docs/architecture/boundary.md.
#[path = "capture.rs"]
mod capture;
use capture::write_bmp;
#[path = "view.rs"]
mod view;
use view::*;
#[path = "actions.rs"]
mod actions;
#[path = "visualizer.rs"]
mod visualizer;
use actions::*;
#[path = "agent.rs"]
mod agent;
#[path = "album_review.rs"]
mod album_review;
#[path = "app.rs"]
mod app;
pub use app::MixJamApp;
use app::*;
#[path = "commands.rs"]
mod commands;
#[path = "controls.rs"]
mod controls;
#[path = "dialog.rs"]
mod dialog;
#[path = "drag.rs"]
mod drag;
use drag::*;
#[path = "effects.rs"]
mod effects;
#[path = "effects_rack.rs"]
mod effects_rack;
#[path = "eq.rs"]
mod eq;
#[path = "form.rs"]
mod form;
#[path = "fx.rs"]
mod fx;
#[path = "grain.rs"]
mod grain;
#[path = "hardware.rs"]
mod hardware;
#[path = "help.rs"]
mod help;
#[path = "input.rs"]
mod input;
#[path = "inspector.rs"]
mod inspector;
#[path = "lanes.rs"]
mod lanes;
#[path = "libraries.rs"]
mod libraries;
#[path = "master.rs"]
mod master;
#[path = "material.rs"]
mod material;
#[path = "mixer.rs"]
mod mixer;
#[path = "modals.rs"]
mod modals;
#[path = "options.rs"]
mod options;
#[path = "overview.rs"]
mod overview;
#[path = "palette.rs"]
mod palette;
use palette::*;
#[path = "paths.rs"]
mod paths;
use paths::*;
#[path = "recent_files.rs"]
mod recent_files;
#[path = "room.rs"]
mod room;
#[path = "sample_editor.rs"]
mod sample_editor;
#[path = "selection.rs"]
mod selection;
#[path = "sounds.rs"]
mod sounds;
#[path = "source_picker.rs"]
mod source_picker;
#[path = "step_synth.rs"]
mod step_synth;
#[path = "stretch.rs"]
mod stretch;
#[path = "theme.rs"]
mod theme;
#[path = "tool_fields.rs"]
mod tool_fields;
#[path = "tools.rs"]
mod tools;
use tools::*;
#[path = "waveform.rs"]
mod waveform;
use theme::roles;

use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    rc::Rc,
    sync::Arc,
    time::Duration,
};

use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Response, Sense, Stroke, Vec2};

mod ui_icons;
use crate::ui_icons::{RailIcon, RailIcons};
use mixjam_techno::application::{
    Clip, EQ_BAND_MAX, EQ_FREQUENCIES, EditCommand, EffectsState, GroupStatus, LaneGroup, LaneRole,
    LibraryView, MAX_LANE_GROUP_NAME, MAX_LIBRARY_FOLDERS, MasterChain, MeterReading,
    MissingReference, MissingSample, OccupiedTracks, Pcm, PedalKind, Product, Project, SOURCE_BPM,
    SUPPORTED_BPMS, Sample, Session, Step, StepSynthState, StretchSettings, TEMPO_RANGE,
    TICKS_PER_BAR, TRACK_COUNT, TrackMix, TrackSwitch, Trig, automation,
};

#[cfg(test)]
mod album_review_tests;
#[cfg(test)]
mod boundary_tests;
#[cfg(test)]
mod name_parity_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod window_lifecycle_tests;
