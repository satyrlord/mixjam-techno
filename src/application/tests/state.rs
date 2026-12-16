//! Session state: library changes, change tokens, the render worker, and playback captures.
use super::*;
use crate::application::render_worker::{RenderRequest, RenderResult};
use std::sync::mpsc;

#[test]
fn group_placement_uses_the_same_clip_and_validation_as_normal_placement() {
    let mut session = fixture();
    let mut project = session.project().clone();
    project
        .lane_groups
        .push(LaneGroup::new("Loops", LaneRole::Loop, vec![0]));
    session.replace_project(project.clone());
    let plain_id = session.place(1, 2, 128).unwrap();
    let plain = session.project().clips.last().unwrap().clone();
    assert!(session.history_step(false).unwrap());
    assert_eq!(session.place_in_group(1, 0, 128).unwrap(), (2, plain_id));
    assert_eq!(session.project().clips.last(), Some(&plain));
    assert_eq!(session.project().lane_groups[0].tracks, [0, 2]);
    assert!(session.history_step(false).unwrap());
    assert_eq!(session.project(), &project);
    assert!(!session.has_history_step(false));

    for (tick, id) in [(MAX_TICKS, 1), (0, u64::MAX)] {
        project.clips[0].id = id;
        session.replace_project(project.clone());
        let error = session.place(1, 2, tick).unwrap_err();
        assert_eq!(session.place_in_group(1, 0, tick).unwrap_err(), error);
        assert_eq!(session.project(), &project);
        assert!(!session.has_history_step(false));
    }
}

#[test]
fn a_section_change_cannot_hide_group_routing_in_a_history_step() {
    let mut session = fixture();
    session
        .editor
        .transact(|p| {
            p.sections = p.sections_with_new(0).unwrap();
            let mut group = LaneGroup::new("Loops", LaneRole::Loop, vec![0]);
            group.muted = true;
            p.lane_groups.push(group);
        })
        .unwrap();
    for redo in [false, true] {
        session.render_dirty = false;
        assert!(session.history_step(redo).unwrap());
        assert!(session.render_dirty);
    }
}

#[test]
fn fx_meters_are_idle_without_mix_playback() {
    let app = fixture();
    app.master.publish_fx_meter(
        0,
        FxBusMeterReading {
            peak_l: 0.5,
            tail_active: true,
            ..Default::default()
        },
    );
    assert_eq!(
        app.fx_meters(),
        [FxBusMeterReading::default(); crate::fx::BUSES]
    );
}

#[test]
fn another_song_starts_with_the_fx_monitoring_solo_off() {
    let mut app = fixture();
    let mut project = app.project().clone();
    project.fx.buses[0].module = crate::fx::Module::EchoformDelay(crate::fx::Echoform::default());
    app.replace_project(project.clone());
    app.toggle_fx_solo(0);
    assert!(app.fx_solo(0));

    project.title = "Another song".into();
    app.replace_project(project);
    assert!(!app.fx_solo(0));
}

fn clip_sound(clip: &Clip) -> ClipSound {
    ClipSound {
        id: clip.id,
        gain: clip.gain,
        fades: clip.fades,
        pitch_cents: clip.pitch_cents,
        reverse: clip.reverse,
    }
}

#[test]
fn clip_sound_fade_in_gesture_includes_the_reduction_of_fade_out() {
    let mut app = fixture();
    app.gesture_gap = std::time::Duration::MAX;
    app.editor
        .transact(|project| {
            for clip in &mut project.clips {
                clip.length_ticks = 16;
                clip.fades.fade_out.ticks = 8;
            }
        })
        .unwrap();
    let before = app.project().clone();
    for ticks in [10, 12] {
        let sounds = app
            .project()
            .clips
            .iter()
            .map(|clip| {
                let mut sound = clip_sound(clip);
                sound.fades.fade_in.ticks = ticks;
                sound
            })
            .collect();
        app.edit(EditCommand::SetClipSounds(sounds)).unwrap();
    }
    assert!(
        app.project()
            .clips
            .iter()
            .all(|clip| { clip.fades.fade_in.ticks == 12 && clip.fades.fade_out.ticks == 4 })
    );
    let after = app.project().clone();
    assert!(app.history_step(false).unwrap());
    assert_eq!(app.project(), &before);
    assert!(app.history_step(true).unwrap());
    assert_eq!(app.project(), &after);
}

#[test]
fn clip_sound_gestures_use_the_exact_set_of_targets() {
    let mut app = fixture();
    app.gesture_gap = std::time::Duration::MAX;
    app.place(1, 2, 0).unwrap();
    let before = app.project().clone();
    let edit_gain = |app: &mut Session, order: [usize; 2], gain: f32| {
        let sounds = order
            .into_iter()
            .map(|index| ClipSound {
                gain,
                ..clip_sound(&app.project().clips[index])
            })
            .collect();
        app.edit(EditCommand::SetClipSounds(sounds)).unwrap();
    };
    edit_gain(&mut app, [1, 0], 0.8);
    edit_gain(&mut app, [0, 1], 0.6);
    let first_selection = app.project().clone();
    edit_gain(&mut app, [0, 2], 0.4);
    assert!(app.history_step(false).unwrap());
    assert_eq!(app.project(), &first_selection);
    assert!(app.history_step(false).unwrap());
    assert_eq!(app.project(), &before);
}

#[test]
fn clip_sound_edit_rejects_duplicate_targets_atomically() {
    let mut app = fixture();
    let before = app.project().clone();
    let sound = clip_sound(&before.clips[0]);
    let command = EditCommand::SetClipSounds(vec![ClipSound { gain: 0.5, ..sound }, sound]);
    assert_eq!(
        app.edit(command).unwrap_err(),
        "A selected clip appears more than once."
    );
    assert_eq!(app.project(), &before);
    assert!(!app.has_history_step(false));
}

#[test]
fn clip_length_gesture_includes_fades_already_shortened_to_fit() {
    let mut app = fixture();
    app.gesture_gap = std::time::Duration::MAX;
    app.editor
        .transact(|project| project.clips[0].fades.fade_out.ticks = TICKS_PER_BAR)
        .unwrap();
    let before = app.project().clone();
    for length_ticks in [TICKS_PER_BAR / 2, TICKS_PER_BAR / 4] {
        let clip = &app.project().clips[0];
        app.edit(EditCommand::SetClip {
            id: clip.id,
            start_tick: clip.start_tick,
            gain: clip.gain,
            offset_frames: clip.offset_frames,
            length_ticks,
            fades: clip.fades.fit(length_ticks),
            pitch_cents: clip.pitch_cents,
            reverse: clip.reverse,
        })
        .unwrap();
    }
    assert_eq!(
        app.project().clips[0].fades.fade_out.ticks,
        TICKS_PER_BAR / 4
    );
    assert!(app.history_step(false).unwrap());
    assert_eq!(app.project(), &before);
}

#[test]
fn poll_delay_covers_busy_transport_and_idle_audio_polling() {
    let mut session = fixture();
    assert_eq!(session.poll(), None);
    // Idle open player still polls every 250 ms for capture notices.
    assert_eq!(poll_delay_ms(false, false, false, false, None), None);
    assert_eq!(poll_delay_ms(false, false, false, true, None), Some(250));
    assert_eq!(poll_delay_ms(false, false, true, true, None), Some(40));
    assert_eq!(poll_delay_ms(false, true, true, true, None), Some(30));
    assert_eq!(poll_delay_ms(true, true, true, true, None), Some(20));
    assert_eq!(
        poll_delay_ms(false, false, false, true, Some(100)),
        Some(100)
    );
    assert_eq!(poll_delay_ms(true, false, false, true, Some(100)), Some(20));
    assert_eq!(
        poll_delay_ms(false, false, false, false, Some(100)),
        Some(100)
    );
}

#[test]
fn a_capture_without_audio_output_says_why_and_describes_the_transport() {
    let mut session = fixture();
    session.cursor_tick = 64 * 256 + 17;
    let error = session.save_playback_capture("test").unwrap_err();
    assert!(error.contains("Audio output is unavailable"), "{error}");
    assert_eq!(
        session.take_notice(),
        Some((format!("Cannot save an audio capture: {error}"), true))
    );
    let context = session.capture_context();
    assert_eq!(context["transport"]["bar"], 65);
    assert_eq!(context["transport"]["tick_in_bar"], 17);
    assert_eq!(context["transport"]["playing_mix"], false);
    assert!(context["master"].is_object() && context["options"].is_object());
}

#[test]
fn recording_overflow_keeps_the_take_and_reports_why_it_stopped() {
    for poll in [false, true] {
        let mut app = fixture();
        app.recorder = Some(crate::recording::Recorder::overflow_fixture());
        if poll {
            app.poll_recording();
        } else {
            app.stop();
        }
        assert!(!app.is_recording());
        assert_eq!(app.recorded_take.as_ref().unwrap().samples, [0.25, -0.25]);
        let (notice, error) = app.take_notice().unwrap();
        assert!(error);
        assert!(
            notice.starts_with("The recording buffer filled."),
            "{notice}"
        );
    }
}

#[test]
fn recording_blocks_sample_folder_changes_before_scanning_or_replacing_state() {
    let mut app = fixture();
    app.editor
        .transact(|project| project.title = "Before recording".into())
        .unwrap();
    app.cursor_tick = TICKS_PER_BAR;
    app.recorder = Some(crate::recording::Recorder::fixture());
    let project = app.editor.project().clone();
    let library = app.library.clone();
    let revision = app.revision;
    let unsaved = app.unsaved;

    // The recording guard must run before a scan of any path starts.
    let error = app.start_wave_scan(&[PathBuf::new()], 140.0).unwrap_err();

    assert_eq!(error, "Stop recording before you change the sample folder.");
    assert_eq!(*app.editor.project(), project);
    assert!(Arc::ptr_eq(&app.library, &library));
    assert_eq!(app.revision, revision);
    assert_eq!(app.unsaved, unsaved);
    assert_eq!(app.cursor_tick, TICKS_PER_BAR);
    assert!(app.recorded_take.is_none());
    assert_eq!(app.recorder.as_ref().unwrap().status().captured_frames, 2);
    assert!(
        app.editor.undo(),
        "The blocked action must retain edit history."
    );
    assert_eq!(
        app.recorder.take().unwrap().finish().unwrap().0.samples,
        vec![0.25, -0.25]
    );
}

#[test]
fn provider_changes_preserve_an_active_recording_or_folder_scan() {
    for recording in [true, false] {
        let mut app = fixture();
        app.edit(EditCommand::SetTempo(160.0)).unwrap();
        let progress = Arc::new(crate::library::ScanProgress::default());
        let (_sender, receiver) = mpsc::channel();
        let expected = if recording {
            app.recorder = Some(crate::recording::Recorder::fixture());
            "Stop recording before you change the sample libraries."
        } else {
            app.wave_scan = Some(WaveScan {
                roots: vec![PathBuf::from("pending-library")],
                source_bpm: 140.0,
                progress: Arc::clone(&progress),
                receiver,
            });
            app.open_after_scan(Path::new("queued.mixjam")).unwrap();
            "Wait for the sample folder scan to finish before you change the sample libraries."
        };
        let project = app.project().clone();
        let library = Arc::clone(&app.library);
        let token = app.project_change_token();
        let pending = app.pending_open.clone();
        // Invalid paths and a provider in use establish that busy-state
        // admission happens before provider reads, checks, or settings writes.
        assert_eq!(
            app.add_library(Product::T2, Path::new("")).unwrap_err(),
            expected
        );
        assert_eq!(app.remove_library(Product::T2).unwrap_err(), expected);
        assert_eq!(app.project(), &project);
        assert!(Arc::ptr_eq(&app.library, &library));
        assert_eq!(app.project_change_token(), token);
        assert_eq!(app.pending_open, pending);
        assert!(app.unsaved());
        assert!(app.has_history_step(false));
        assert!(!progress.is_cancelled());
        if recording {
            assert_eq!(
                app.recorder.take().unwrap().finish().unwrap().0.samples,
                vec![0.25, -0.25]
            );
        } else {
            assert!(Arc::ptr_eq(
                &app.wave_scan.as_ref().unwrap().progress,
                &progress
            ));
        }
    }
}

#[test]
fn player_ignores_saved_loops_and_stops_at_the_end() {
    let folder = crate::test_folder::TestFolder::new("mixjam-player-transport");
    let mut session = fixture().with_settings_root(folder.join("settings"));
    let mut project = session.project().clone();
    project.loop_region = Some([0, TICKS_PER_BAR]);
    session.replace_project(project.clone());
    // The Editor's natural stop is no song end: only the Player moves on.
    session.render_dirty = false;
    session.wants_playback = true;
    session.sync_transport_after_poll();
    assert!(!session.take_song_end());
    assert_eq!(
        session.capture_context()["transport"]["loop_region"],
        serde_json::json!([0, TICKS_PER_BAR])
    );
    session.enter_player().unwrap();
    session.replace_project(project.clone());
    assert!(session.capture_context()["transport"]["loop_region"].is_null());
    session.cursor_tick = 2 * TICKS_PER_BAR - 1;
    session.render_dirty = false;
    session.wants_playback = true;
    session.sync_transport_after_poll();
    assert!(!session.wants_playback());
    assert_eq!(session.cursor_tick(), 0);
    assert_eq!(session.project(), &project);
    assert!(session.take_song_end(), "the Player reports the end once");
    assert!(!session.take_song_end());
}

#[test]
fn player_volume_is_independent_of_edits_and_survives_song_replacement() {
    let mut session = fixture();
    let before = session.project().clone();
    let token = session.project_change_token();
    assert_eq!(session.player_volume(), 1.0);
    session.set_player_volume(0.6);
    assert_eq!(session.project(), &before);
    assert_eq!(session.project_change_token(), token);
    assert!(!session.unsaved());
    assert!(!session.has_history_step(false));
    session.replace_project(Project::default());
    session.set_player_volume(f32::NAN);
    assert_eq!(session.player_volume(), 0.6);
    session.set_player_volume(-0.5);
    assert_eq!(session.player_volume(), 0.0);
}

#[test]
fn project_change_tokens_track_live_edits_and_project_replacement() {
    let mut app = fixture();
    let initial = app.project_change_token();
    app.edit(EditCommand::SetTempo(app.project().bpm)).unwrap();
    assert_eq!(app.project_change_token(), initial);
    let master = MasterChain {
        bypass: true,
        ..app.project().master
    };
    app.edit(EditCommand::SetMaster(master)).unwrap();
    let edited = app.project_change_token();
    assert_eq!(
        edited.0, initial.0,
        "A live board edit keeps the prepared mix."
    );
    assert_ne!(edited, initial);
    app.history_step(false).unwrap();
    let restored = app.project_change_token();
    assert_ne!(restored, initial);
    assert_ne!(restored, edited);
    app.new_mix().unwrap();
    assert_ne!(app.project_change_token(), restored);
}

#[test]
fn render_worker_keeps_only_the_latest_pending_revision_and_cancels_it() {
    let app = fixture();
    let (sender, requests) = mpsc::channel();
    let (results, receiver) = mpsc::channel();
    let mut worker = RenderWorker {
        sender,
        receiver,
        deferred_error: None,
        current_revision: None,
        pending: None,
    };
    let request = |revision| RenderRequest {
        revision,
        quality: crate::playback_quality::PlaybackQuality::FULL,
        project: app.editor.project().clone(),
        library: app.library.clone(),
    };
    worker.request(request(1)).unwrap();
    worker.request(request(2)).unwrap();
    worker.request(request(3)).unwrap();
    assert_eq!(requests.try_recv().unwrap().revision, 1);
    assert!(requests.try_recv().is_err());
    results
        .send(RenderResult {
            revision: 1,
            mix: Err("Fixture result".into()),
        })
        .unwrap();
    assert_eq!(worker.poll().unwrap().revision, 1);
    assert_eq!(
        requests.try_recv().unwrap().revision,
        3,
        "Intermediate fader revisions must not fill the worker queue."
    );
    worker.request(request(4)).unwrap();
    worker.cancel_pending();
    results
        .send(RenderResult {
            revision: 3,
            mix: Err("Fixture result".into()),
        })
        .unwrap();
    worker.poll().unwrap();
    assert!(requests.try_recv().is_err());
    assert!(!worker.current_revision.is_some());
}

#[test]
fn an_idle_disconnected_worker_accepts_the_next_render() {
    let mut app = fixture();
    (app.render_worker.sender, _) = mpsc::channel();
    app.request_render().unwrap();
    let result = app
        .render_worker
        .receiver
        .recv_timeout(std::time::Duration::from_secs(5))
        .expect("Replacement worker did not send the render result.");
    assert_eq!(result.revision, app.revision);
}

#[test]
fn a_stopped_render_worker_fails_its_render_and_is_replaced() {
    let app = fixture();
    let (sender, requests) = mpsc::channel();
    let (results, receiver) = mpsc::channel::<RenderResult>();
    let mut worker = RenderWorker {
        sender,
        receiver,
        deferred_error: None,
        current_revision: None,
        pending: None,
    };
    let request = |revision| RenderRequest {
        revision,
        quality: crate::playback_quality::PlaybackQuality::FULL,
        project: app.editor.project().clone(),
        library: app.library.clone(),
    };
    worker.request(request(1)).unwrap();
    worker.request(request(2)).unwrap();
    // The worker thread ends without a result, as it does after a panic.
    drop((requests, results));
    let failed = worker.poll().unwrap();
    assert_eq!(failed.revision, 1);
    assert!(failed.mix.is_err());
    // The replacement worker renders the request that was waiting.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    let finished = loop {
        if let Some(result) = worker.poll() {
            break result;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "Replacement render worker did not finish."
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
    };
    assert_eq!(finished.revision, 2);
    assert!(!worker.current_revision.is_some());
    assert!(worker.poll().is_none());
}

#[test]
fn a_worker_stopping_after_an_older_result_respawns_for_the_pending_revision() {
    let app = fixture();
    let (sender, requests) = mpsc::channel();
    let (results, receiver) = mpsc::channel::<RenderResult>();
    let mut worker = RenderWorker {
        sender,
        receiver,
        deferred_error: None,
        current_revision: None,
        pending: None,
    };
    let request = |revision| RenderRequest {
        revision,
        quality: crate::playback_quality::PlaybackQuality::FULL,
        project: app.editor.project().clone(),
        library: app.library.clone(),
    };
    worker.request(request(1)).unwrap();
    worker.request(request(2)).unwrap();
    // Worker finishes revision 1, then stops before taking revision 2.
    let _ = requests.try_recv().unwrap();
    results
        .send(RenderResult {
            revision: 1,
            mix: Err("Fixture result".into()),
        })
        .unwrap();
    drop((requests, results));
    assert_eq!(worker.poll().unwrap().revision, 1);
    assert!(worker.current_revision.is_some());
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    let finished = loop {
        if let Some(result) = worker.poll() {
            break result;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "Replacement render worker did not finish revision 2."
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
    };
    assert_eq!(finished.revision, 2);
    assert!(!worker.current_revision.is_some());
}

#[test]
fn render_results_cannot_replace_a_new_project_or_autoplay_after_pause() {
    let mut app = fixture();
    let (sender, _requests) = mpsc::channel();
    let (results, receiver) = mpsc::channel();
    app.render_worker = RenderWorker {
        sender,
        receiver,
        deferred_error: None,
        current_revision: None,
        pending: None,
    };
    app.revision = 5;
    app.wants_playback = true;
    app.pause();
    let mix = Arc::new(audio::prepare_project(&Project::default(), &Library::empty()).unwrap());
    results
        .send(RenderResult {
            revision: 5,
            mix: Ok(mix.clone()),
        })
        .unwrap();
    app.poll_render();
    assert!(!app.wants_playback);
    assert!(
        app.render.is_some(),
        "A paused render may be cached without starting an audio device."
    );
    app.new_mix().unwrap();
    results
        .send(RenderResult {
            revision: 5,
            mix: Ok(mix),
        })
        .unwrap();
    app.poll_render();
    assert!(
        app.render.is_none(),
        "A previous project's late result must be discarded."
    );
    assert!(app.render_dirty);
}

#[test]
fn sections_keep_pending_audio_render() {
    for history in [None, Some(false), Some(true)] {
        let mut app = fixture();
        let sections = vec![Section {
            start_tick: 0,
            name: "Intro".into(),
        }];
        if history.is_some() {
            app.edit(EditCommand::SetSections(sections.clone()))
                .unwrap();
            if history == Some(true) {
                app.history_step(false).unwrap();
            }
        }
        let (sender, requests) = mpsc::channel();
        let (results, receiver) = mpsc::channel();
        app.render_worker = RenderWorker {
            sender,
            receiver,
            deferred_error: None,
            current_revision: None,
            pending: None,
        };
        app.request_render().unwrap();
        let revision = requests.try_recv().unwrap().revision;
        app.wants_playback = true;
        let token = app.project_change_token();
        match history {
            Some(redo) => assert!(app.history_step(redo).unwrap()),
            None => app.edit(EditCommand::SetSections(sections)).unwrap(),
        }
        assert_ne!(app.project_change_token(), token);
        assert_eq!(app.revision, revision, "Section edits do not change audio.");
        assert_eq!(app.requested_revision, Some(revision));
        // Stop autoplay without using an audio device. The queued result must
        // still be accepted after the section edit and its history steps.
        app.wants_playback = false;
        let mix = Arc::new(audio::prepare_project(&Project::default(), &Library::empty()).unwrap());
        results
            .send(RenderResult {
                revision,
                mix: Ok(mix.clone()),
            })
            .unwrap();
        app.poll_render();
        assert!(Arc::ptr_eq(app.render.as_ref().unwrap(), &mix));
        assert!(!app.render_dirty);
        assert_eq!(app.requested_revision, None);
        assert!(requests.try_recv().is_err());
    }
}

#[test]
fn with_audio_output_each_edit_is_prepared_before_play() {
    let mut app = fixture();
    let (sender, requests) = mpsc::channel();
    let (results, receiver) = mpsc::channel();
    app.render_worker = RenderWorker {
        sender,
        receiver,
        deferred_error: None,
        current_revision: None,
        pending: None,
    };
    app.prepares_ahead = true;
    app.place(1, 2, 0).unwrap();
    assert_eq!(requests.try_recv().unwrap().revision, app.revision);
    let mix = Arc::new(audio::prepare_project(&Project::default(), &Library::empty()).unwrap());
    results
        .send(RenderResult {
            revision: app.revision,
            mix: Ok(mix),
        })
        .unwrap();
    app.poll();
    assert!(app.render.is_some() && !app.render_dirty);
    assert!(
        !app.wants_playback,
        "A mix prepared ahead does not start playback."
    );
    assert!(requests.try_recv().is_err());

    // A failure waits for Play, which tries again and reports it.
    app.take_notice();
    app.place(1, 3, 0).unwrap();
    let revision = requests.try_recv().unwrap().revision;
    results
        .send(RenderResult {
            revision,
            mix: Err("Fixture failure".into()),
        })
        .unwrap();
    app.poll();
    app.poll();
    assert!(app.take_notice().is_none());
    assert!(requests.try_recv().is_err());
    assert!(app.render_dirty);
}

#[test]
fn unavailable_library_rejects_undo_atomically_until_the_source_returns() {
    let mut app = fixture();
    let original_library = app.library.clone();
    app.edit(EditCommand::DeleteClips(vec![1, 2])).unwrap();
    let empty_project = app.editor.project().clone();
    assert!(empty_project.clips.is_empty());
    let mut removed = (*app.library).clone();
    removed.remove_product(Product::T2);
    app.library = Arc::new(removed);
    let removed_library = app.library.clone();
    let error = app.history_step(false).unwrap_err();
    assert!(error.contains("sample 1 is unavailable"));
    assert_eq!(*app.editor.project(), empty_project);
    assert!(Arc::ptr_eq(&removed_library, &app.library));
    assert!(
        !app.editor.redo(),
        "A rejected undo must not leave a redo entry."
    );
    app.library = original_library;
    app.history_step(false).unwrap();
    assert_eq!(app.editor.project().clips.len(), 2);
    assert!(app.library.sample_by_id(1).is_some());
    app.history_step(true).unwrap();
    assert!(app.editor.project().clips.is_empty());
}
