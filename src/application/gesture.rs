//! Continuous control gestures: quick edits of one control form one undo step.
use super::groups::changed_group_gain_index;
use super::{ClipSound, EditCommand, Knob, LaneGroup, Project, Session, TRACK_COUNT};

/// One continuously adjustable control. Edits of the same control in quick
/// succession, such as the frames of a slider drag, form one undo step.
#[derive(PartialEq)]
pub(super) enum Gesture {
    Tempo,
    Master,
    Track(usize, TrackControl),
    Clip(u64, ClipControl),
    /// One control of several clips at once, identified by their sorted IDs.
    Clips(Vec<u64>, ClipControl),
    /// One automation lane, such as the frames of a point drag.
    Automation(usize, crate::automation::Lane),
    /// One FX bus's return lane.
    Return(usize),
    /// The trim or one knob of the master pedalboard.
    Pedal(Knob),
    Fx(usize, FxControl),
    /// The gain fader of one role-based lane group.
    LaneGroupGain(usize),
}
#[derive(Clone, Copy, PartialEq)]
pub(super) enum TrackControl {
    Gain,
    Pan,
    Send(usize),
    Eq(crate::eq::EqParam),
    Drive(crate::drive::DriveParam),
    Compressor(crate::compressor::CompressorParam),
    Width,
    MonoBelow,
    FilterResonance,
    Ducker(crate::ducker::DuckerParam),
    DuckerKey,
}
#[derive(Clone, Copy, PartialEq)]
pub(super) enum FxControl {
    Return,
    Delay(crate::fx::DelayParam),
    /// A synced note length, on either side or both when linked.
    DelayDivision,
    Reverb(crate::fx::ReverbParam),
    Drive(crate::fx::DistortionParam),
}
#[derive(Clone, Copy, PartialEq)]
pub(super) enum ClipControl {
    Start,
    Gain,
    Trim,
    Length,
    FadeIn,
    FadeOut,
    Pitch,
}
pub(super) const GESTURE_GAP: std::time::Duration = std::time::Duration::from_millis(400);

impl Gesture {
    /// The control a command adjusts, when it adjusts exactly one.
    pub(super) fn of(command: &EditCommand, project: &Project) -> Option<Self> {
        match command {
            EditCommand::SetTempo(_) => Some(Self::Tempo),
            EditCommand::SetClip {
                id,
                start_tick,
                gain,
                offset_frames,
                length_ticks,
                fades,
                pitch_cents,
                reverse,
            } => Self::clip_edit(
                project,
                *id,
                (*start_tick, *gain, *offset_frames, *length_ticks),
                *fades,
                *pitch_cents,
                *reverse,
            ),
            EditCommand::SetMixer {
                tracks,
                master_gain,
            } => Self::mixer_edit(project, tracks, *master_gain),
            EditCommand::SetTrack { index, track } => Self::track_edit(project, *index, track),
            EditCommand::SetMaster(chain) => project.master.changed_knob(chain).map(Self::Pedal),
            EditCommand::SetEffects(buses) => Self::fx(&project.fx, buses),
            EditCommand::SetLaneGroups(groups) => Self::lane_group_edit(project, groups),
            _ => None,
        }
    }

    fn clip_edit(
        project: &Project,
        id: u64,
        scalars: (u32, f32, u32, u32),
        fades: crate::engine::Fades,
        pitch_cents: i32,
        reverse: bool,
    ) -> Option<Self> {
        let (start_tick, gain, offset_frames, length_ticks) = scalars;
        let clip = project.clips.iter().find(|clip| clip.id == id)?;
        if clip.reverse != reverse {
            return None;
        }
        let mut controls = Vec::new();
        let (before, after) = if clip.length_ticks == length_ticks {
            (clip.fades, fades)
        } else {
            (clip.fades.fit(length_ticks), fades.fit(length_ticks))
        };
        let checks = [
            (clip.start_tick != start_tick, ClipControl::Start),
            (before.fade_in != after.fade_in, ClipControl::FadeIn),
            (before.fade_out != after.fade_out, ClipControl::FadeOut),
            (clip.pitch_cents != pitch_cents, ClipControl::Pitch),
            (clip.gain != gain, ClipControl::Gain),
            (clip.offset_frames != offset_frames, ClipControl::Trim),
            (clip.length_ticks != length_ticks, ClipControl::Length),
        ];
        for (differs, control) in checks {
            if differs {
                controls.push(control);
            }
        }
        match controls[..] {
            [control] => Some(Self::Clip(id, control)),
            _ => None,
        }
    }

    fn mixer_edit(
        project: &Project,
        tracks: &[crate::engine::Track],
        master_gain: f32,
    ) -> Option<Self> {
        if tracks.len() != project.tracks.len() {
            return None;
        }
        let mut controls = Vec::new();
        for (index, (old, new)) in project.tracks.iter().zip(tracks).enumerate() {
            Self::track_controls(index, old, new, &mut controls)?;
        }
        if project.master_gain != master_gain {
            controls.push(Self::Master);
        }
        (controls.len() == 1).then(|| controls.pop()).flatten()
    }

    fn track_edit(project: &Project, index: usize, track: &crate::engine::Track) -> Option<Self> {
        let mut controls = Vec::new();
        Self::track_controls(index, project.tracks.get(index)?, track, &mut controls)?;
        (controls.len() == 1).then(|| controls.pop()).flatten()
    }

    fn lane_group_edit(project: &Project, groups: &[LaneGroup]) -> Option<Self> {
        changed_group_gain_index(&project.lane_groups, groups).map(Self::LaneGroupGain)
    }

    /// The requested control, before fitting the fades to each clip.
    pub(super) fn clips(
        sounds: &[ClipSound],
        indices: &[usize],
        project: &Project,
    ) -> Option<Self> {
        let mut changed = None;
        for (sound, &index) in sounds.iter().zip(indices) {
            let clip = &project.clips[index];
            if clip.reverse != sound.reverse {
                return None;
            }
            let controls = [
                (clip.gain != sound.gain, ClipControl::Gain),
                (
                    clip.fades.fade_in != sound.fades.fade_in,
                    ClipControl::FadeIn,
                ),
                (
                    clip.fades.fade_out != sound.fades.fade_out,
                    ClipControl::FadeOut,
                ),
                (clip.pitch_cents != sound.pitch_cents, ClipControl::Pitch),
            ];
            for (differs, control) in controls {
                if differs {
                    if changed.is_some_and(|other| other != control) {
                        return None;
                    }
                    changed = Some(control);
                }
            }
        }
        let control = changed?;
        let mut ids: Vec<_> = sounds.iter().map(|sound| sound.id).collect();
        ids.sort_unstable();
        Some(Self::Clips(ids, control))
    }

    /// Whether `old` and `new` differ in any discrete switch or automation lane.
    fn track_switches_differ(old: &crate::engine::Track, new: &crate::engine::Track) -> bool {
        // Name every field so a new discrete switch cannot be missed.
        let crate::engine::Track {
            gain: _,
            polarity_inverted,
            pan: _,
            left_enabled,
            right_enabled,
            muted,
            solo,
            sends: _,
            automation,
            eq,
            drive,
            compressor,
            width: _,
            mono_below_hz: _,
            filter_resonance: _,
            filter_slope,
            ducker,
        } = old;
        (
            *polarity_inverted,
            *left_enabled,
            *right_enabled,
            *muted,
            *solo,
            eq.on,
            eq.cut_slope,
            drive.on,
            compressor.on,
            ducker.on,
            *filter_slope,
        ) != (
            new.polarity_inverted,
            new.left_enabled,
            new.right_enabled,
            new.muted,
            new.solo,
            new.eq.on,
            new.eq.cut_slope,
            new.drive.on,
            new.compressor.on,
            new.ducker.on,
            new.filter_slope,
        ) || automation != &new.automation
    }

    /// Adds the continuous controls that differ between `old` and `new`, the
    /// track at `index`. A switch is a step of its own, so it gives `None`.
    fn track_controls(
        index: usize,
        old: &crate::engine::Track,
        new: &crate::engine::Track,
        controls: &mut Vec<Self>,
    ) -> Option<()> {
        if Self::track_switches_differ(old, new) {
            return None;
        }
        let scalars = [
            (old.gain != new.gain, TrackControl::Gain),
            (old.pan != new.pan, TrackControl::Pan),
            (old.width != new.width, TrackControl::Width),
            (
                old.mono_below_hz != new.mono_below_hz,
                TrackControl::MonoBelow,
            ),
            (
                old.filter_resonance != new.filter_resonance,
                TrackControl::FilterResonance,
            ),
            (old.ducker.key != new.ducker.key, TrackControl::DuckerKey),
        ];
        for (differs, control) in scalars {
            if differs {
                controls.push(Self::Track(index, control));
            }
        }
        for (bus, (old, new)) in old.sends.iter().zip(new.sends).enumerate() {
            if *old != new {
                controls.push(Self::Track(index, TrackControl::Send(bus)));
            }
        }
        Self::track_processing_controls(index, old, new, controls);
        Some(())
    }

    fn track_processing_controls(
        index: usize,
        old: &crate::engine::Track,
        new: &crate::engine::Track,
        controls: &mut Vec<Self>,
    ) {
        for param in crate::eq::EqParam::ALL {
            if param.get(&old.eq) != param.get(&new.eq) {
                controls.push(Self::Track(index, TrackControl::Eq(param)));
            }
        }
        for param in crate::drive::DriveParam::ALL {
            if param.get(&old.drive) != param.get(&new.drive) {
                controls.push(Self::Track(index, TrackControl::Drive(param)));
            }
        }
        for param in crate::compressor::CompressorParam::ALL {
            if param.get(&old.compressor) != param.get(&new.compressor) {
                controls.push(Self::Track(index, TrackControl::Compressor(param)));
            }
        }
        for param in crate::ducker::DuckerParam::ALL {
            if param.get(&old.ducker) != param.get(&new.ducker) {
                controls.push(Self::Track(index, TrackControl::Ducker(param)));
            }
        }
    }

    /// Only one continuous FX control can continue a drag. A switch, module
    /// choice, preset, or multiple controls form a separate history step.
    fn fx(before: &crate::fx::FxBuses, after: &crate::fx::FxBuses) -> Option<Self> {
        use crate::fx::{DelayParam, DistortionParam, Module, ReverbParam};
        let mut changed = before
            .buses
            .iter()
            .zip(&after.buses)
            .enumerate()
            .filter(|(_, (old, new))| old != new);
        let (index, (old, new)) = changed.next()?;
        if changed.next().is_some() || old.powered != new.powered || old.limiter != new.limiter {
            return None;
        }
        if old.return_level != new.return_level {
            return (old.module == new.module).then_some(Self::Fx(index, FxControl::Return));
        }
        match (old.module, new.module) {
            (Module::EchoformDelay(old), Module::EchoformDelay(new)) => {
                let mut divisions = old;
                divisions.division_l = new.division_l;
                divisions.division_r = new.division_r;
                if old != new && divisions == new {
                    return Some(Self::Fx(index, FxControl::DelayDivision));
                }
                DelayParam::ALL.into_iter().find_map(|param| {
                    let mut candidate = old;
                    param.set(&mut candidate, param.get(&new));
                    (candidate == new).then_some(Self::Fx(index, FxControl::Delay(param)))
                })
            }
            (Module::AetherformReverb(old), Module::AetherformReverb(new)) => {
                ReverbParam::ALL.into_iter().find_map(|param| {
                    let mut candidate = old;
                    param.set(&mut candidate, param.get(&new));
                    (candidate == new).then_some(Self::Fx(index, FxControl::Reverb(param)))
                })
            }
            (Module::EmberformDrive(old), Module::EmberformDrive(new)) => {
                DistortionParam::ALL.into_iter().find_map(|param| {
                    let mut candidate = old;
                    param.set(&mut candidate, param.get(&new));
                    (candidate == new).then_some(Self::Fx(index, FxControl::Drive(param)))
                })
            }
            _ => None,
        }
    }
}

impl Session {
    /// Let a gesture continue through any pause. Gestures end after a pause in
    /// wall-clock time, and test frames under load can take longer than one.
    #[cfg(any(test, feature = "test-support"))]
    #[doc(hidden)]
    pub fn hold_gestures(&mut self) {
        self.gesture_gap = std::time::Duration::MAX;
    }
    /// Follow the pointer for control gestures. A press starts a new undo
    /// step, so a button such as Unity never joins the drag before it. While
    /// a button is held, the gesture continues through any pause, so a drag
    /// held still stays one step. Call it once per frame, before the controls.
    pub fn pointer_gesture(&mut self, pressed: bool, held: bool) {
        if pressed && self.automation_gesture.is_none() && self.return_gesture.is_none() {
            self.gesture = None;
        } else if held && let Some((_, at)) = &mut self.gesture {
            *at = std::time::Instant::now();
        }
    }
    /// Begin one undo step for a point drag, including a point added by the drag.
    pub fn begin_automation_gesture(
        &mut self,
        track: usize,
        lane: crate::automation::Lane,
    ) -> Result<(), String> {
        // A refused drag also ends the drag before it.
        self.end_automation_gesture();
        if track >= TRACK_COUNT {
            return Err("The track is outside the project.".into());
        }
        if matches!(lane, crate::automation::Lane::Send(bus) if bus >= crate::fx::BUSES) {
            return Err("The FX bus does not exist.".into());
        }
        self.gesture = None;
        self.automation_gesture = Some((track, lane));
        Ok(())
    }
    /// Begin one undo step for a point drag on an FX bus's return lane.
    pub fn begin_return_gesture(&mut self, bus: usize) -> Result<(), String> {
        self.end_automation_gesture();
        if bus >= crate::fx::BUSES {
            return Err("The FX bus does not exist.".into());
        }
        self.gesture = None;
        self.return_gesture = Some(bus);
        Ok(())
    }
    /// End a point drag so the next drag or click has its own undo step.
    pub fn end_automation_gesture(&mut self) {
        let track = self.automation_gesture.take().is_some();
        if self.return_gesture.take().is_some() || track {
            self.gesture = None;
        }
    }
}
