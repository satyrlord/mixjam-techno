//! A track's mixer settings and the reading of saved tracks.
use super::{FILTER_RESONANCE, TRACK_MONO_BELOW, TRACK_WIDTH};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Track {
    /// Nonnegative amplitude. Polarity is independent, including at silence.
    pub gain: f32,
    pub polarity_inverted: bool,
    pub pan: f32,
    pub left_enabled: bool,
    pub right_enabled: bool,
    pub muted: bool,
    pub solo: bool,
    /// The share of the track sent to each FX bus, from 0 to 1, after the
    /// fader and pan.
    pub sends: [f32; crate::fx::BUSES],
    /// Lanes that move the volume, sends, filter, and pan over the song.
    pub automation: crate::automation::Automation,
    /// The channel EQ, between the clips and the automation.
    pub eq: crate::eq::ChannelEq,
    /// Adds harmonics to the track, after the EQ.
    pub drive: crate::drive::Drive,
    /// Evens out the track's level, after the drive.
    pub compressor: crate::compressor::Compressor,
    /// The stereo width in percent (`TRACK_WIDTH`), after the compressor
    /// and before the automation, fader, and pan.
    pub width: f32,
    /// Mono-below crossover in Hz (`TRACK_MONO_BELOW`; `<= 20.5` = off).
    pub mono_below_hz: f32,
    /// Automated filter resonance in percent (`FILTER_RESONANCE`; `0.0` = default).
    pub filter_resonance: f32,
    /// Automated filter rolloff slope (`12db` default or `24db`).
    pub filter_slope: crate::automation::FilterSlope,
    /// Lowers the track while its key track sounds, after the level.
    pub ducker: crate::ducker::Ducker,
}

/// The part of a track that a mixer row edits: level, polarity, pan, the
/// switches, and the sends. It is small and `Copy`, so a view can edit it
/// each frame without copying the track's automation and processing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrackMix {
    pub gain: f32,
    pub pan: f32,
    pub polarity_inverted: bool,
    pub muted: bool,
    pub solo: bool,
    pub left_enabled: bool,
    pub right_enabled: bool,
    pub sends: [f32; crate::fx::BUSES],
}

impl TrackMix {
    /// Why the mix cannot hear a track with these settings, if it cannot:
    /// its Mute, then its outputs, then another track's solo. `any_solo` is
    /// whether any track or lane group of the song is soloed.
    pub fn silence(&self, any_solo: bool) -> Option<Silence> {
        self.silence_in_group(any_solo, false, false)
    }

    /// Why the mix cannot hear a track with these settings inside an optional
    /// lane group: track mute, group mute, outputs, then solo elsewhere.
    pub fn silence_in_group(
        &self,
        any_solo: bool,
        group_muted: bool,
        group_solo: bool,
    ) -> Option<Silence> {
        if self.muted {
            return Some(Silence::Muted);
        }
        if group_muted {
            return Some(Silence::GroupMuted);
        }
        if !self.left_enabled && !self.right_enabled {
            return Some(Silence::NoOutput);
        }
        if any_solo && !(self.solo || group_solo) {
            return Some(Silence::SoloElsewhere);
        }
        None
    }
}

/// Why the mix cannot hear a track.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Silence {
    Muted,
    /// Its owning lane group is muted.
    GroupMuted,
    /// Both the left and the right output are off.
    NoOutput,
    /// Another track or lane group is soloed.
    SoloElsewhere,
}

impl Silence {
    /// Whether the cause is a setting of the track itself, not of its group or
    /// another track.
    pub fn is_own(self) -> bool {
        !matches!(self, Self::SoloElsewhere | Self::GroupMuted)
    }
}

impl Default for Track {
    fn default() -> Self {
        Self {
            gain: 1.0,
            polarity_inverted: false,
            pan: 0.0,
            left_enabled: true,
            right_enabled: true,
            muted: false,
            solo: false,
            sends: [0.0; crate::fx::BUSES],
            automation: Default::default(),
            eq: Default::default(),
            drive: Default::default(),
            compressor: Default::default(),
            width: TRACK_WIDTH.default,
            mono_below_hz: TRACK_MONO_BELOW.default,
            filter_resonance: FILTER_RESONANCE.default,
            filter_slope: Default::default(),
            ducker: Default::default(),
        }
    }
}

impl Track {
    pub fn effective_gain(&self) -> f32 {
        if self.polarity_inverted {
            -self.gain
        } else {
            self.gain
        }
    }

    /// Whether Mute and Solo let this track play. While any track is soloed,
    /// only soloed tracks play; Mute wins over Solo, as in the original.
    pub fn audible(&self, any_solo: bool) -> bool {
        !self.muted && (!any_solo || self.solo)
    }

    /// Why the mix cannot hear this track, if it cannot. See
    /// [`TrackMix::silence`].
    pub fn silence(&self, any_solo: bool) -> Option<Silence> {
        self.mix().silence(any_solo)
    }

    /// Whether the mix hears this track: it is audible and has an output.
    /// The render leaves out a track that does not sound, sends included.
    pub fn sounds(&self, any_solo: bool) -> bool {
        self.silence(any_solo).is_none()
    }

    /// Whether the channel EQ, drive, compressor, or ducker is on, or the
    /// width/mono-below or filter resonance/slope differs from neutral.
    pub fn processing_on(&self) -> bool {
        self.eq.on
            || self.drive.on
            || self.compressor.on
            || self.width != TRACK_WIDTH.default
            || self.mono_below_hz > TRACK_MONO_BELOW.low + 0.5
            || self.filter_resonance > 0.0
            || self.filter_slope != crate::automation::FilterSlope::Slope12
            || self.ducker.on
    }

    /// The settings that a mixer row edits.
    pub fn mix(&self) -> TrackMix {
        TrackMix {
            gain: self.gain,
            pan: self.pan,
            polarity_inverted: self.polarity_inverted,
            muted: self.muted,
            solo: self.solo,
            left_enabled: self.left_enabled,
            right_enabled: self.right_enabled,
            sends: self.sends,
        }
    }

    /// Replace the settings that a mixer row edits, and keep the rest.
    pub fn set_mix(&mut self, mix: TrackMix) {
        let TrackMix {
            gain,
            pan,
            polarity_inverted,
            muted,
            solo,
            left_enabled,
            right_enabled,
            sends,
        } = mix;
        self.gain = gain;
        self.pan = pan;
        self.polarity_inverted = polarity_inverted;
        self.muted = muted;
        self.solo = solo;
        self.left_enabled = left_enabled;
        self.right_enabled = right_enabled;
        self.sends = sends;
    }

    /// Preserve the effective amplitude of an older signed gain, including -0.0.
    pub fn set_legacy_gain(&mut self, signed: f32) {
        self.gain = signed.abs();
        self.polarity_inverted = signed.is_sign_negative();
    }

    /// Whether the width or bass mono-below changes the track: both outputs
    /// on and either width != 100% or `mono_below_hz > 20.5`.
    pub fn widens(&self) -> bool {
        (self.width != TRACK_WIDTH.default || self.mono_below_hz > TRACK_MONO_BELOW.low + 0.5)
            && self.left_enabled
            && self.right_enabled
    }
}

fn default_width() -> f32 {
    TRACK_WIDTH.default
}

fn default_mono_below() -> f32 {
    TRACK_MONO_BELOW.default
}

impl<'de> Deserialize<'de> for Track {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct SavedTrack {
            gain: f32,
            #[serde(default, deserialize_with = "optional_bool")]
            polarity_inverted: Option<bool>,
            #[serde(default)]
            pan: f32,
            left_enabled: bool,
            right_enabled: bool,
            // Projects saved before Mute and Solo existed have neither.
            #[serde(default)]
            muted: bool,
            #[serde(default)]
            solo: bool,
            // Projects saved before the FX buses existed send nothing.
            #[serde(default)]
            sends: [f32; crate::fx::BUSES],
            #[serde(default)]
            automation: crate::automation::Automation,
            // Projects saved before the channel EQ existed have it off.
            #[serde(default)]
            eq: crate::eq::ChannelEq,
            // Projects saved before the drive existed have it off.
            #[serde(default)]
            drive: crate::drive::Drive,
            // Projects saved before the compressor and width existed have
            // the compressor off and the track as wide as its clips.
            #[serde(default)]
            compressor: crate::compressor::Compressor,
            #[serde(default = "default_width")]
            width: f32,
            #[serde(default = "default_mono_below")]
            mono_below_hz: f32,
            #[serde(default)]
            filter_resonance: f32,
            #[serde(default)]
            filter_slope: crate::automation::FilterSlope,
            // Projects saved before the ducker existed have it off.
            #[serde(default)]
            ducker: crate::ducker::Ducker,
        }
        let saved = SavedTrack::deserialize(deserializer)?;
        let mut track = Self {
            gain: saved.gain,
            polarity_inverted: saved.polarity_inverted.unwrap_or(false),
            pan: saved.pan,
            left_enabled: saved.left_enabled,
            right_enabled: saved.right_enabled,
            muted: saved.muted,
            solo: saved.solo,
            sends: saved.sends,
            automation: saved.automation,
            eq: saved.eq,
            drive: saved.drive,
            compressor: saved.compressor,
            width: saved.width,
            mono_below_hz: saved.mono_below_hz,
            filter_resonance: saved.filter_resonance,
            filter_slope: saved.filter_slope,
            ducker: saved.ducker,
        };
        if saved.polarity_inverted.is_none() {
            if !saved.gain.is_finite() || !(-2.0..=4.0).contains(&saved.gain) {
                return Err(serde::de::Error::custom(
                    "Legacy track gain must be from -2 to 4.",
                ));
            }
            track.set_legacy_gain(saved.gain);
        }
        Ok(track)
    }
}

/// A field that may be absent but, when present, must be a boolean, not null.
pub(crate) fn optional_bool<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<bool>, D::Error> {
    bool::deserialize(deserializer).map(Some)
}
