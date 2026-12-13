//! Typed commands: validation, atomic rejection, and edits that change nothing.
use super::*;

#[test]
fn new_section_names_stay_on_one_line_without_blocking_older_songs() {
    let legacy = Section {
        start_tick: 0,
        name: "First\u{2028}part".into(),
    };
    let project = Project {
        sections: vec![legacy.clone()],
        ..Project::default()
    };
    let mut session = Session::headless(Arc::new(Library::empty()), project.clone()).unwrap();
    let revision = session.revision;
    for (tick, name) in [(0, "Other\u{2029}part"), (256, "First\u{2028}part")] {
        let changed = Section {
            start_tick: tick,
            name: name.into(),
        };
        assert!(
            session
                .edit(EditCommand::SetSections(vec![changed]))
                .is_err()
        );
        assert_eq!(session.project(), &project);
        assert!(!session.unsaved());
        assert!(!session.has_history_step(false));
    }

    let sections = project.sections_with_new(256).unwrap();
    session.edit(EditCommand::SetSections(sections)).unwrap();
    assert_eq!(session.project().sections[0], legacy);
    let renamed = session.project().sections_renamed(0, "First part").unwrap();
    session.edit(EditCommand::SetSections(renamed)).unwrap();
    assert!(session.history_step(false).unwrap());
    assert_eq!(session.project().sections[0], legacy);
    assert_eq!(session.revision, revision);
}

#[test]
fn constructors_reject_invalid_projects_before_commands_can_index_them() {
    for project in [
        Project {
            tracks: vec![],
            ..Project::default()
        },
        Project {
            bpm: 146.0,
            ..Project::default()
        },
    ] {
        assert!(Session::headless(Arc::new(Library::empty()), project).is_err());
    }
}
#[test]
fn invalid_typed_commands_preserve_project_history_and_dirty_state() {
    let mut session = Session::headless(Arc::new(Library::empty()), Project::default()).unwrap();
    let before = session.project().clone();
    for command in [
        EditCommand::SetTempo(146.0),
        EditCommand::SetLoop(Some([256, 256])),
        EditCommand::SetSwitch {
            track: TRACK_COUNT,
            switch: TrackSwitch::Left,
            on: false,
        },
        EditCommand::SetMixer {
            tracks: vec![],
            master_gain: 1.0,
        },
        EditCommand::SetTrack {
            index: TRACK_COUNT,
            track: Box::default(),
        },
        EditCommand::SetTrackMix {
            index: TRACK_COUNT,
            mix: Track::default().mix(),
        },
        EditCommand::DeleteClips(vec![5]),
    ] {
        assert!(session.edit(command).is_err());
        assert_eq!(session.project(), &before);
        assert!(!session.unsaved());
        assert!(!session.history_step(false).unwrap());
    }
    session.edit(EditCommand::SetTempo(160.0)).unwrap();
    assert_eq!(session.project().bpm, 160.0);
    assert!(session.unsaved());
    assert!(session.history_step(false).unwrap());
    assert_eq!(session.project(), &before);
}
#[test]
fn clip_trim_bounds_reject_silent_out_of_source_edits_atomically() {
    let dir = fixture_dir();
    let wave = dir.join("source.wav");
    Pcm {
        sample_rate: 1000,
        channels: 1,
        samples: vec![0.5; 1000],
    }
    .write_wav(&wave)
    .unwrap();
    let mut session = Session::headless(Arc::new(Library::empty()), Project::default()).unwrap();
    let source = session.register_file(&wave, "Wave", 140.0).unwrap();
    let clip = session.place(source, 0, 0).unwrap();
    session.save(&dir.join("project.mixjam")).unwrap();
    let before = session.project().clone();
    let revision = session.revision;
    let command = |offset| EditCommand::SetClip {
        id: clip,
        start_tick: 0,
        gain: 1.0,
        offset_frames: offset,
        length_ticks: before.clips[0].length_ticks,
        fades: Default::default(),
        pitch_cents: 0,
        reverse: false,
    };
    assert!(session.edit(command(1000)).is_err());
    assert_eq!(session.project(), &before);
    assert!(!session.unsaved());
    assert_eq!(session.revision, revision);
    session.edit(command(999)).unwrap();
    assert_eq!(session.project().clips[0].offset_frames, 999);
    session.history_step(false).unwrap();
    assert_eq!(session.project(), &before);
}
#[test]
fn one_track_edits_join_a_drag_and_a_switch_is_its_own_step() {
    let mut session = Session::headless(Arc::new(Library::empty()), Project::default()).unwrap();
    let before = session.project().clone();
    let with = |session: &Session, change: &dyn Fn(&mut Track)| {
        let mut track = session.project().tracks[3].clone();
        change(&mut track);
        EditCommand::SetTrack {
            index: 3,
            track: Box::new(track),
        }
    };
    for gain in [0.9, 0.8, 0.7] {
        let command = with(&session, &|track| track.gain = gain);
        session.edit(command).unwrap();
    }
    let command = with(&session, &|track| track.muted = true);
    session.edit(command).unwrap();
    assert_eq!(session.project().tracks[3].gain, 0.7);
    assert!(session.project().tracks[3].muted);
    assert_eq!(session.project().tracks[2], before.tracks[2]);
    assert!(session.history_step(false).unwrap());
    assert!(!session.project().tracks[3].muted);
    assert_eq!(session.project().tracks[3].gain, 0.7);
    assert!(session.history_step(false).unwrap());
    assert_eq!(session.project(), &before);
}
#[test]
fn mix_edits_keep_the_track_processing_and_join_a_drag_like_track_edits() {
    let mut project = Project::default();
    project.tracks[3].eq.on = true;
    project.tracks[3].width = 150.0;
    let mut session = Session::headless(Arc::new(Library::empty()), project).unwrap();
    let before = session.project().clone();
    let with = |session: &Session, change: &dyn Fn(&mut TrackMix)| {
        let mut mix = session.project().tracks[3].mix();
        change(&mut mix);
        EditCommand::SetTrackMix { index: 3, mix }
    };
    for gain in [0.9, 0.8, 0.7] {
        let command = with(&session, &|mix| mix.gain = gain);
        session.edit(command).unwrap();
    }
    let command = with(&session, &|mix| mix.sends[1] = 0.5);
    session.edit(command).unwrap();
    let track = &session.project().tracks[3];
    assert_eq!((track.gain, track.sends[1]), (0.7, 0.5));
    assert!(track.eq.on);
    assert_eq!(track.width, 150.0);
    assert!(track.processing_on());
    assert_eq!(session.project().tracks[2], before.tracks[2]);
    let command = with(&session, &|mix| mix.muted = true);
    session.edit(command).unwrap();
    assert_eq!(
        session.project().tracks[3].silence(false),
        Some(Silence::Muted)
    );
    assert!(session.history_step(false).unwrap());
    assert!(!session.project().tracks[3].muted);
    assert!(session.history_step(false).unwrap());
    assert_eq!(session.project().tracks[3].gain, 0.7);
    assert_eq!(session.project().tracks[3].sends[1], 0.0);
    assert!(session.history_step(false).unwrap());
    assert_eq!(session.project(), &before);
}
#[test]
fn a_track_is_silent_for_its_mute_then_its_outputs_then_another_solo() {
    let mix = Track::default().mix();
    assert_eq!(mix.silence(false), None);
    assert_eq!(mix.silence(true), Some(Silence::SoloElsewhere));
    let no_output = TrackMix {
        left_enabled: false,
        right_enabled: false,
        ..mix
    };
    assert_eq!(no_output.silence(true), Some(Silence::NoOutput));
    let one_output = TrackMix {
        left_enabled: false,
        ..mix
    };
    assert_eq!(one_output.silence(false), None);
    let muted = TrackMix {
        muted: true,
        solo: true,
        ..no_output
    };
    assert_eq!(muted.silence(true), Some(Silence::Muted));
    assert!(Silence::Muted.is_own() && Silence::NoOutput.is_own());
    assert!(!Silence::SoloElsewhere.is_own());
    let soloed = TrackMix { solo: true, ..mix };
    assert_eq!(soloed.silence(true), None);
}
#[test]
fn accepted_commands_that_change_nothing_are_not_edits() {
    let dir = fixture_dir();
    let wave = dir.join("source.wav");
    Pcm {
        sample_rate: 1000,
        channels: 1,
        samples: vec![0.5; 1000],
    }
    .write_wav(&wave)
    .unwrap();
    let mut session = Session::headless(Arc::new(Library::empty()), Project::default()).unwrap();
    let source = session.register_file(&wave, "Wave", 140.0).unwrap();
    let clip = session.place(source, 0, 0).unwrap();
    session.place(source, 1, 0).unwrap();
    session.save(&dir.join("project.mixjam")).unwrap();
    let revision = session.revision;
    session.move_clips(&[clip], 0, 0, false).unwrap();
    session
        .edit(EditCommand::SetMixer {
            tracks: session.project().tracks.clone(),
            master_gain: session.project().master_gain,
        })
        .unwrap();
    session
        .edit(EditCommand::SetTempo(session.project().bpm))
        .unwrap();
    assert!(!session.unsaved());
    assert_eq!(session.revision, revision);
}

#[test]
fn set_lane_groups_undoes_redoes_and_rejects_invalid_group() {
    let dir = fixture_dir();
    let bass = dir.join("Sub Bass.wav");
    Pcm {
        sample_rate: 1000,
        channels: 1,
        samples: vec![0.4; 1000],
    }
    .write_wav(&bass)
    .unwrap();
    let mut session = Session::headless(Arc::new(Library::empty()), Project::default()).unwrap();
    let src = session.register_file(&bass, "Sub Bass", 140.0).unwrap();
    session.place(src, 0, 0).unwrap();
    session.place(src, 1, 0).unwrap();

    let groups = vec![LaneGroup::new("Bass", LaneRole::Bass, vec![0, 1])];
    session
        .edit_discrete(EditCommand::SetLaneGroups(groups.clone()))
        .unwrap();
    assert_eq!(session.project().lane_groups, groups);

    let err = session
        .edit_discrete(EditCommand::SetLaneGroups(vec![LaneGroup::new(
            "Invalid",
            LaneRole::Bass,
            vec![0, 2],
        )]))
        .unwrap_err();
    assert!(err.contains("empty"));
    assert_eq!(session.project().lane_groups, groups);

    assert!(session.history_step(false).unwrap());
    assert!(session.project().lane_groups.is_empty());
    assert!(session.history_step(true).unwrap());
    assert_eq!(session.project().lane_groups, groups);
}

#[test]
fn group_collapse_gain_and_solo_respect_live_classification_and_sanitization() {
    let dir = fixture_dir();
    let bass_wav = dir.join("Deep Bassline.wav");
    let drum_wav = dir.join("Kick Hit.wav");
    for path in [&bass_wav, &drum_wav] {
        Pcm {
            sample_rate: 1000,
            channels: 1,
            samples: vec![0.5; 1000],
        }
        .write_wav(path)
        .unwrap();
    }
    let mut session = Session::headless(Arc::new(Library::empty()), Project::default()).unwrap();
    let bass_src = session
        .register_file(&bass_wav, "Synth Bass", 140.0)
        .unwrap();
    let drum_src = session
        .register_file(&drum_wav, "Drum Loops", 140.0)
        .unwrap();
    session.place(bass_src, 0, 0).unwrap();
    session.place(bass_src, 2, 0).unwrap();
    session.place(drum_src, 4, 0).unwrap();
    session.place(drum_src, 5, 0).unwrap();

    assert_eq!(session.infer_track_role(0), Some(LaneRole::Bass));
    assert_eq!(session.infer_track_role(4), Some(LaneRole::Drum));
    let auto = session.auto_grouped_lanes().unwrap();
    assert_eq!(auto.len(), 2);
    session
        .edit_discrete(EditCommand::SetLaneGroups(auto))
        .unwrap();

    // Collapse is UI metadata only: must not dirty audio render across edit, undo, or redo.
    session.render_dirty = false;
    let mut collapsed = session.project().lane_groups.clone();
    collapsed[0].collapsed = true;
    session
        .edit_discrete(EditCommand::SetLaneGroups(collapsed))
        .unwrap();
    assert!(!session.render_dirty);
    assert!(session.history_step(false).unwrap());
    assert!(!session.render_dirty);
    assert!(session.history_step(true).unwrap());
    assert!(!session.render_dirty);

    // Continuous group gain drags coalesce under Gesture::LaneGroupGain without render rebuild.
    let mut gained = session.project().lane_groups.clone();
    gained[0].gain = 0.7;
    session.edit(EditCommand::SetLaneGroups(gained)).unwrap();
    let mut invalid_gain = session.project().lane_groups.clone();
    invalid_gain[0].gain = f32::NAN;
    assert!(
        session
            .edit(EditCommand::SetLaneGroups(invalid_gain))
            .is_err()
    );
    assert_eq!(session.project().lane_groups[0].gain, 0.7);
    let mut gained_more = session.project().lane_groups.clone();
    gained_more[0].gain = 0.5;
    session
        .edit(EditCommand::SetLaneGroups(gained_more))
        .unwrap();
    assert!(!session.render_dirty);
    session.hold_gestures();
    assert!(session.history_step(false).unwrap());
    assert!(!session.render_dirty);
    assert!((session.project().lane_groups[0].gain - 1.0).abs() < 1e-6);
    assert!(session.history_step(true).unwrap());
    assert!(!session.render_dirty);
    assert!((session.project().lane_groups[0].gain - 0.5).abs() < 1e-6);
    assert!(session.history_step(false).unwrap());
    assert!(!session.render_dirty);

    // Group mute/solo changes audibility and marks render_dirty on edit, undo, and redo.
    let mut muted = session.project().lane_groups.clone();
    muted[0].muted = true;
    session
        .edit_discrete(EditCommand::SetLaneGroups(muted))
        .unwrap();
    assert!(session.render_dirty);
    session.render_dirty = false;
    assert!(session.history_step(false).unwrap());
    assert!(session.render_dirty);
    session.render_dirty = false;
    assert!(session.history_step(true).unwrap());
    assert!(session.render_dirty);
    assert!(session.history_step(false).unwrap());

    // place_in_group places a new clip into an empty track appended to the group.
    let before_len = session.project().lane_groups[0].tracks.len();
    session.place_in_group(bass_src, 0, 128).unwrap();
    assert_eq!(
        session.project().lane_groups[0].tracks.len(),
        before_len + 1
    );

    // Unsoloing and deleting all clips from a grouped track keeps lane_groups valid.
    let extra_track = *session.project().lane_groups[0].tracks.last().unwrap();
    session
        .edit_discrete(EditCommand::SetSwitch {
            track: extra_track,
            switch: TrackSwitch::Solo,
            on: true,
        })
        .unwrap();
    let clip_id = session
        .project()
        .clips
        .iter()
        .find(|c| c.track == extra_track)
        .unwrap()
        .id;
    session
        .edit_discrete(EditCommand::DeleteClips(vec![clip_id]))
        .unwrap();
    assert_eq!(session.project().track_group_index(extra_track), Some(0));
    let mut tracks = session.project().tracks.clone();
    tracks[extra_track].solo = false;
    for edit in [
        EditCommand::SetSwitch {
            track: extra_track,
            switch: TrackSwitch::Solo,
            on: false,
        },
        EditCommand::SetTrack {
            index: extra_track,
            track: Box::new(tracks[extra_track].clone()),
        },
        EditCommand::SetMixer {
            tracks,
            master_gain: session.project().master_gain,
        },
    ] {
        session.edit_discrete(edit).unwrap();
        assert!(session.project().track_group_index(extra_track).is_none());
        assert!(session.history_step(false).unwrap());
        assert_eq!(session.project().track_group_index(extra_track), Some(0));
    }
}
