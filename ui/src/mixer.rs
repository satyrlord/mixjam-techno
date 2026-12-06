//! Compact mixer presentation. Gain magnitude and polarity remain separate project edits.
//! Each track strip also sends to the four FX buses, whose return strips follow the tracks,
//! and opens its channel EQ. The Master strip meters the output and can bypass
//! the master pedalboard.
use super::view::switch_hint;
use super::*;
use mixjam_techno::application::fx::{BUSES, FxBus, FxBuses};
use mixjam_techno::application::{
    MAX_MIXER_GAIN_DB, Silence, TrackMix, amplitude_to_db, db_to_amplitude,
};
#[path = "mixer/buttons.rs"]
mod buttons;
#[path = "mixer/gain.rs"]
mod gain;
#[path = "mixer/group_strip.rs"]
mod group_strip;
#[path = "mixer/material.rs"]
mod material;
#[path = "mixer/strips.rs"]
mod strips;
pub(super) use self::material::card_surface;
use self::material::*;
#[cfg(test)]
pub(super) use buttons::pan_slider;
use buttons::*;
pub(super) use buttons::{LIMITER_HINT, Look, bus_solo, bus_switches};
use gain::*;
pub(super) use gain::{FaderRange, fader_pointer, gain_keys, gain_semantics};
#[cfg(test)]
pub(super) use gain::{GAIN_FINE_STEP_DB, GAIN_STEP_DB, gain_rail, useful_taper_span};
#[cfg(test)]
pub(super) use strips::FADER_MAJOR_TICK_ALPHA;
pub(super) use strips::{MasterState, show};

/// What the mixer changed: the mix of each edited track with its index,
/// whether the master level moved, the FX buses, the master pedalboard's
/// bypass, the bus whose return strip asked to open it on the FX returns
/// board, and the track whose EQ button was pressed. A view edits a track's
/// mix, not a copy of the whole track.
#[derive(Default)]
pub(super) struct Changes {
    pub tracks: Vec<(usize, TrackMix)>,
    pub lane_groups: Option<Vec<LaneGroup>>,
    pub select_group: Option<usize>,
    pub master: bool,
    pub fx: bool,
    pub bypass: bool,
    pub open: Option<usize>,
    pub eq: Option<usize>,
}
