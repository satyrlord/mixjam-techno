//! Agent requests that edit the arrangement: placing, moving, deleting, and
//! selecting clips, the playhead, the loop, sections, automation, and one
//! clip's fields.
use super::*;

impl MixJamApp {
    /// Apply an arrangement request through the session.
    pub(super) fn agent_arrangement(&mut self, request: Request) -> Result<Start, String> {
        match request {
            Request::Place { .. }
            | Request::MoveClips { .. }
            | Request::DeleteClips { .. }
            | Request::Select { .. }
            | Request::Clip { .. } => self.agent_clip_arrangement(request),
            Request::Seek { .. } | Request::SetLoop { .. } | Request::SetSections { .. } => {
                self.agent_timeline_arrangement(request)
            }
            Request::SetLaneGroups { .. } | Request::AutoGroupLanes | Request::Automate { .. } => {
                self.agent_lane_arrangement(request)
            }
            _ => Err("That is not an arrangement request.".into()),
        }
    }

    fn agent_timeline_arrangement(&mut self, request: Request) -> Result<Start, String> {
        match request {
            Request::Seek { bar, tick } => self.seek(wire::position_tick(bar, tick)?),
            Request::SetLoop {
                first_bar,
                last_bar,
            } => {
                let region = loop_region(first_bar, last_bar)?;
                self.session.edit(EditCommand::SetLoop(region))?;
            }
            Request::SetSections { sections } => self.agent_set_sections(sections)?,
            _ => unreachable!("non-timeline request"),
        }
        self.sync_notice();
        Ok(Start::run(vec![Step::Idle]))
    }

    fn agent_lane_arrangement(&mut self, request: Request) -> Result<Start, String> {
        match request {
            Request::SetLaneGroups { groups } => self.agent_set_lane_groups(groups)?,
            Request::AutoGroupLanes => self.agent_auto_group_lanes()?,
            Request::Automate {
                track,
                bus,
                lane,
                points,
            } => {
                let command = automation_command(track, bus, &lane, points)?;
                self.session.edit(command)?;
            }
            _ => unreachable!("non-lane request"),
        }
        self.sync_notice();
        Ok(Start::run(vec![Step::Idle]))
    }

    fn agent_auto_group_lanes(&mut self) -> Result<(), String> {
        let groups = self.session.auto_grouped_lanes()?;
        self.session
            .edit_discrete(EditCommand::SetLaneGroups(groups))?;
        self.reconcile_selection();
        Ok(())
    }

    fn agent_clip_arrangement(&mut self, request: Request) -> Result<Start, String> {
        match request {
            Request::Place {
                sample,
                track,
                bar,
                tick,
            } => self.agent_place(&sample, track, bar, tick),
            Request::MoveClips {
                clips,
                tracks,
                bars,
                ticks,
                copy,
            } => self.agent_move_clips(&clips, tracks, bars, ticks, copy),
            Request::DeleteClips { clips } => {
                self.session.edit(EditCommand::DeleteClips(clips))?;
                self.reconcile_selection();
                self.sync_notice();
                Ok(Start::run(vec![Step::Idle]))
            }
            Request::Select { clips, sample } => self.agent_select(clips, sample),
            request @ Request::Clip { clip: id, .. } => self.agent_edit_clip(id, request),
            _ => unreachable!("non-clip request routed to agent_clip_arrangement"),
        }
    }

    fn agent_place(
        &mut self,
        sample: &wire::Value,
        track: usize,
        bar: Option<f64>,
        tick: Option<u32>,
    ) -> Result<Start, String> {
        let sample = self.agent_sample(sample)?;
        if !(1..=TRACK_COUNT).contains(&track) {
            return Err(format!("Tracks are 1 to {TRACK_COUNT}."));
        }
        let id = self.try_place(sample, track - 1, wire::position_tick(bar, tick)?)?;
        Ok(Start::Run {
            steps: vec![Step::Idle],
            clips: vec![id],
            control: None,
            viewport: egui::ViewportId::ROOT,
        })
    }

    fn agent_move_clips(
        &mut self,
        clips: &[u64],
        tracks: i32,
        bars: f64,
        ticks: i64,
        copy: bool,
    ) -> Result<Start, String> {
        let bars = (bars * f64::from(TICKS_PER_BAR)).round();
        if !bars.is_finite() || bars.abs() > f64::from(u32::MAX) {
            return Err("The bar distance is out of range.".into());
        }
        let ticks = ticks
            .checked_add(bars as i64)
            .ok_or("The combined tick distance is out of range.")?;
        let clips = self.try_move_clips(clips, tracks, ticks, copy)?;
        Ok(Start::Run {
            steps: vec![Step::Idle],
            clips,
            control: None,
            viewport: egui::ViewportId::ROOT,
        })
    }

    fn agent_select(
        &mut self,
        clips: Vec<u64>,
        sample: Option<wire::Value>,
    ) -> Result<Start, String> {
        let sample = sample
            .map(|sample| self.agent_sample(&sample))
            .transpose()?;
        let project = self.session.project();
        if let Some(id) = clips
            .iter()
            .find(|id| !project.clips.iter().any(|clip| clip.id == **id))
        {
            return Err(format!("Clip {id} does not exist."));
        }
        let first = clips
            .first()
            .and_then(|id| project.clips.iter().find(|clip| clip.id == *id));
        self.selection.sample = sample.or(first.map(|clip| clip.sample_id));
        self.selection.clip = clips.first().copied();
        self.selection.clips = clips.into_iter().collect();
        self.selection.group = None;
        Ok(Start::run(vec![Step::Idle]))
    }

    fn agent_edit_clip(&mut self, id: u64, request: Request) -> Result<Start, String> {
        let clip = self
            .session
            .project()
            .clips
            .iter()
            .find(|clip| clip.id == id)
            .ok_or(format!("Clip {id} does not exist."))?;
        self.session.edit_discrete(clip_edit(clip, request)?)?;
        self.sync_notice();
        Ok(Start::Run {
            steps: vec![Step::Idle],
            clips: vec![id],
            control: None,
            viewport: egui::ViewportId::ROOT,
        })
    }

    fn agent_set_sections(&mut self, sections: Vec<wire::SectionArgs>) -> Result<(), String> {
        let sections = sections
            .into_iter()
            .map(|section| {
                Ok(mixjam_techno::application::Section {
                    start_tick: wire::position_tick(section.bar, section.tick)?,
                    name: section.name,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        self.session.edit(EditCommand::SetSections(sections))?;
        self.cancel_section_edit();
        Ok(())
    }

    fn agent_set_lane_groups(&mut self, groups: Vec<wire::LaneGroupArgs>) -> Result<(), String> {
        let groups = groups
            .into_iter()
            .map(convert_agent_group)
            .collect::<Result<Vec<_>, String>>()?;
        self.session
            .edit_discrete(EditCommand::SetLaneGroups(groups))?;
        self.reconcile_selection();
        Ok(())
    }
}

fn convert_agent_group(arg: wire::LaneGroupArgs) -> Result<LaneGroup, String> {
    let role = LaneRole::parse(&arg.role)?;
    let tracks = arg
        .tracks
        .into_iter()
        .map(|track| {
            if !(1..=TRACK_COUNT).contains(&track) {
                return Err(format!("Tracks are 1 to {TRACK_COUNT}."));
            }
            Ok(track - 1)
        })
        .collect::<Result<Vec<_>, String>>()?;
    let gain = resolve_agent_group_gain(arg.gain, arg.gain_db)?;
    Ok(LaneGroup {
        name: arg.name,
        role,
        tracks,
        gain,
        muted: arg.muted.unwrap_or(false),
        solo: arg.solo.unwrap_or(false),
        collapsed: arg.collapsed.unwrap_or(false),
    })
}

fn resolve_agent_group_gain(gain: Option<f32>, gain_db: Option<f32>) -> Result<f32, String> {
    if gain.is_some() && gain_db.is_some() {
        return Err("Give gain or gain_db for a lane group, not both.".into());
    }
    if gain_db.is_some_and(|db| !db.is_finite()) {
        return Err("The lane group gain in dB must be finite.".into());
    }
    Ok(match (gain, gain_db) {
        (Some(gain), None) => gain,
        (None, Some(db)) => {
            if db <= -60.0 {
                0.0
            } else {
                mixjam_techno::application::db_to_amplitude(db)
            }
        }
        _ => 1.0,
    })
}

/// The loop region of a `set_loop` request: both bars from 1, or neither for no loop.
fn loop_region(first_bar: Option<u32>, last_bar: Option<u32>) -> Result<Option<[u32; 2]>, String> {
    match (first_bar, last_bar) {
        (None, None) => Ok(None),
        (Some(first), Some(last)) if (1..=last).contains(&first) => Ok(Some([
            (first - 1).saturating_mul(TICKS_PER_BAR),
            last.saturating_mul(TICKS_PER_BAR),
        ])),
        _ => Err("Give first_bar and last_bar from 1, or neither to disable the loop.".into()),
    }
}

/// The edit of an `automate` request, on one track lane or one FX bus return.
fn automation_command(
    track: Option<usize>,
    bus: Option<usize>,
    lane: &str,
    points: Vec<[f64; 2]>,
) -> Result<EditCommand, String> {
    let points = points
        .into_iter()
        .map(|[bar, value]| {
            Ok(automation::Point {
                tick: wire::position_tick(Some(bar), None)?,
                value: value as f32,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(match (track, bus) {
        (Some(track), None) => {
            if !(1..=TRACK_COUNT).contains(&track) {
                return Err(format!("Tracks are 1 to {TRACK_COUNT}."));
            }
            let lane = automation::Lane::from_key(lane).ok_or_else(|| {
                let keys = automation::Lane::ALL.map(automation::Lane::key);
                format!("Track lanes are {}.", keys.join(", "))
            })?;
            EditCommand::SetAutomation {
                track: track - 1,
                lane,
                points,
            }
        }
        (None, Some(bus)) => {
            if !(1..=mixjam_techno::application::fx::BUSES).contains(&bus) {
                return Err(format!(
                    "FX buses are 1 to {}.",
                    mixjam_techno::application::fx::BUSES
                ));
            }
            if lane != "return" {
                return Err("An FX bus has one lane: return.".into());
            }
            EditCommand::SetReturnAutomation {
                bus: bus - 1,
                points,
            }
        }
        _ => return Err("Give either track= or bus=.".into()),
    })
}
