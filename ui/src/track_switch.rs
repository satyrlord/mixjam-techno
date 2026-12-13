//! Shared track switch presentation for the arrangement and Mixer.
use mixjam_techno::application::TrackSwitch;

pub(super) trait TrackSwitchLabel: Sized {
    fn label(self) -> (&'static str, &'static str);

    fn letter(self) -> &'static str {
        self.label().0
    }

    fn name(self) -> &'static str {
        self.label().1
    }
}

impl TrackSwitchLabel for TrackSwitch {
    fn label(self) -> (&'static str, &'static str) {
        match self {
            Self::Left => ("L", "left output"),
            Self::Right => ("R", "right output"),
            Self::Mute => ("M", "mute"),
            Self::Solo => ("S", "solo"),
        }
    }
}

/// The tooltip of a track switch; the arrangement and the mixer share it.
pub(super) fn switch_hint(label: &str, switch: TrackSwitch, on: bool) -> String {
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
