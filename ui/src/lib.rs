//! The native egui frontend of MixJam Techno. It reaches the backend only
//! through `mixjam_techno::application`; see docs/architecture/boundary.md.
mod capture;
use capture::write_bmp;
mod view;
use view::*;
mod actions;
mod visualizer;
use actions::*;
mod agent;
mod album_review;
mod app;
pub use app::MixJamApp;
use app::*;
mod commands;
mod controls;
mod dialog;
mod downloads;
mod drag;
use drag::*;
mod effects;
mod effects_rack;
mod eq;
mod form;
mod fx;
mod grain;
mod hardware;
mod help;
mod input;
mod inspector;
mod lanes;
mod libraries;
mod master;
mod material;
mod mixer;
mod modals;
mod options;
mod overview;
mod palette;
use palette::*;
mod paths;
use paths::*;
mod player;
pub use player::PLAYER_SIZE;
mod recent_files;
mod room;
mod sample_editor;
mod selection;
mod sounds;
mod source_picker;
mod step_synth;
mod stretch;
mod theme;
mod tool_fields;
mod tools;
use tools::*;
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

mod track_switch;
use track_switch::{TrackSwitchLabel, switch_hint};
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
