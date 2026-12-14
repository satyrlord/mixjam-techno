//! Selection state and per-clip edits for the Inspector. No widgets or session state.
use mixjam_techno::application::{Clip, ClipSound, Fade, Fades, MAX_PITCH_CENTS};

#[derive(Clone, Copy)]
pub(super) struct Sound {
    pub gain: f32,
    pub fades: Fades,
    pub semitones: i32,
    pub cents: i32,
    pub reverse: bool,
}

impl Sound {
    pub(super) fn of(clip: &Clip) -> Self {
        Self {
            gain: clip.gain,
            fades: clip.fades,
            semitones: clip.pitch_cents / 100,
            cents: clip.pitch_cents % 100,
            reverse: clip.reverse,
        }
    }

    /// Keep each clip's untouched values, even when the displayed value is
    /// the first clip's value. The backend fits the fades to the clip length.
    pub(super) fn for_clip(self, clip: &Clip, touched: Fields) -> ClipSound {
        let original = Self::of(clip);
        let semitones = if touched.semitones {
            self.semitones
        } else {
            original.semitones
        };
        let cents = if touched.cents {
            self.cents
        } else {
            original.cents
        };
        ClipSound {
            id: clip.id,
            gain: if touched.gain {
                self.gain
            } else {
                original.gain
            },
            fades: Fades {
                fade_in: touched
                    .fade_in
                    .merge(original.fades.fade_in, self.fades.fade_in),
                fade_out: touched
                    .fade_out
                    .merge(original.fades.fade_out, self.fades.fade_out),
            },
            pitch_cents: (semitones * 100 + cents).clamp(-MAX_PITCH_CENTS, MAX_PITCH_CENTS),
            reverse: if touched.reverse {
                self.reverse
            } else {
                original.reverse
            },
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct FadeFields {
    pub ticks: bool,
    pub curve: bool,
}

impl FadeFields {
    fn observe(&mut self, first: Fade, other: Fade) {
        self.ticks |= first.ticks != other.ticks;
        self.curve |= first.curve != other.curve;
    }

    fn merge(self, original: Fade, edited: Fade) -> Fade {
        Fade {
            ticks: if self.ticks {
                edited.ticks
            } else {
                original.ticks
            },
            curve: if self.curve {
                edited.curve
            } else {
                original.curve
            },
        }
    }
}

/// One flag per control. A selection marks differing fields and an edit
/// marks the fields the user explicitly changed.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Fields {
    pub gain: bool,
    pub fade_in: FadeFields,
    pub fade_out: FadeFields,
    pub semitones: bool,
    pub cents: bool,
    pub reverse: bool,
}

impl Fields {
    pub(super) fn observe(&mut self, first: Sound, other: Sound) {
        self.gain |= first.gain != other.gain;
        self.fade_in
            .observe(first.fades.fade_in, other.fades.fade_in);
        self.fade_out
            .observe(first.fades.fade_out, other.fades.fade_out);
        self.semitones |= first.semitones != other.semitones;
        self.cents |= first.cents != other.cents;
        self.reverse |= first.reverse != other.reverse;
    }

    /// A curve pick or switch is an undo step of its own.
    pub(super) fn discrete(self) -> bool {
        self.fade_in.curve || self.fade_out.curve || self.reverse
    }
}
