//! Role-based lane groups across arrangement, mixer, inspector, palette, and agent.

use super::*;
use crate::lanes::ArrangementRow;
use mixjam_techno::application::{LaneGroup, LaneRole, Silence};

fn seed_two_bass_and_drum(app: &mut MixJamApp) {
    let bass = app.session.project().clips[0].sample_id;
    let other = app.session.project().clips[1].sample_id;
    app.session.place(bass, 2, 0).unwrap();
    app.session.place(other, 4, 0).unwrap();
    let groups = vec![
        LaneGroup::new("Bass", LaneRole::Bass, vec![0, 2]),
        LaneGroup::new("Drums", LaneRole::Drum, vec![4]),
    ];
    app.session
        .edit_discrete(EditCommand::SetLaneGroups(groups))
        .unwrap();
}

#[test]
fn arrangement_and_inspector_group_menus_share_one_assignment_history() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    seed_two_bass_and_drum(&mut app);
    let menu = |app: &mut MixJamApp, action: &str| {
        let output = frame(&ctx, app, vec![], egui::Modifiers::NONE);
        let pos = screen(&output)
            .node("Show track 1 in the Inspector")
            .rect()
            .center();
        for pressed in [true, false] {
            button_at(&ctx, app, pos, egui::PointerButton::Secondary, pressed);
        }
        click_named(&ctx, app, action);
    };
    menu(&mut app, "Move to Drums (Drum)");
    assert_eq!(app.session.project().lane_groups[1].tracks, [4, 0]);
    menu(&mut app, "Remove from group");
    assert_eq!(app.session.project().track_group_index(0), None);
    menu(&mut app, "New Loop group from track");
    assert_eq!(app.session.project().lane_groups[2].tracks, [0]);
    app.open_inspector();
    app.select_track(0);
    choose(&ctx, &mut app, "Inspector track lane group", "Bass (Bass)");
    assert_eq!(app.session.project().lane_groups[0].tracks, [2, 0]);
    assert_eq!(app.session.project().lane_groups.len(), 2);
    app.history_step(false);
    assert_eq!(app.session.project().lane_groups[2].tracks, [0]);
    choose(&ctx, &mut app, "Inspector track lane group", "None");
    assert_eq!(app.session.project().track_group_index(0), None);
    choose(
        &ctx,
        &mut app,
        "Inspector track lane group",
        "New Loop group",
    );
    assert_eq!(app.session.project().track_group_index(0), Some(2));
}

#[test]
fn ungrouped_fixture_renders_no_group_headers_or_strips() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert!(app.session.project().lane_groups.is_empty());
    assert!(!has_control(&output, "Inspect group Bass"));
    assert!(!has_control(&output, "Collapse lane group Bass"));
}

#[test]
fn arrangement_group_header_collapses_hides_member_lanes_and_places_clip() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    seed_two_bass_and_drum(&mut app);
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert!(has_control(&output, "Collapse lane group Bass"));

    let output = click_named(&ctx, &mut app, "Collapse lane group Bass");
    assert!(app.session.project().lane_groups[0].collapsed);
    assert!(has_control(&output, "Expand lane group Bass"));
    assert!(!app.score.rows.iter().any(|row| matches!(
        row,
        ArrangementRow::Track(track) if *track == 0 || *track == 2
    )));

    let clip_count_before = app.session.project().clips.len();
    let bass_sample = app.session.project().clips[0].sample_id;
    app.selection.sample = Some(bass_sample);
    app.selection.place_on_click = true;
    let score = app.score.rect.unwrap();
    let target = score.left_top() + Vec2::new(1.0, app.score.row_height / 2.0);
    click(&ctx, &mut app, target, egui::Modifiers::NONE);
    assert_eq!(app.session.project().clips.len(), clip_count_before + 1);
    assert_eq!(app.session.project().lane_groups[0].tracks.len(), 3);
}

#[test]
fn arrow_selection_follows_shown_lanes_and_skips_collapsed_members() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    seed_two_bass_and_drum(&mut app);
    let mut groups = app.session.project().lane_groups.clone();
    groups[0].tracks.reverse();
    groups[1].collapsed = true;
    app.session
        .edit_discrete(EditCommand::SetLaneGroups(groups))
        .unwrap();
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    focus_control(&ctx, &mut app, &output, "Arrangement lanes");
    // Let egui apply the arrangement's arrow-key focus filter.
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    for track in [2, 0, 1, 1] {
        let output = press(&ctx, &mut app, egui::Key::ArrowDown, egui::Modifiers::NONE);
        assert_eq!(focused_label(&output), Some("Arrangement lanes"));
        let clip = app.selection.clip.unwrap();
        let selected = app.session.project().clips.iter().find(|c| c.id == clip);
        assert_eq!(selected.map(|c| c.track), Some(track));
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    }
}

#[test]
fn dragging_an_existing_clip_onto_a_group_summary_reports_cancellation() {
    let (ctx, mut app) = fixture();
    seed_two_bass_and_drum(&mut app);
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let score = app.score.rect.unwrap();
    let clip = app.session.project().clips[0].clone();
    let from = app.clip_rect(&clip, score).center() + GRIP;
    let to = score.left_top() + Vec2::new(1.0, app.score.row_height / 2.0);
    drag(&ctx, &mut app, from, to, egui::Modifiers::NONE);
    assert_eq!(app.session.project().clips[0], clip);
    assert!(app.status.contains("Move canceled"), "{}", app.status);
}

#[test]
fn inspector_keeps_the_selected_group_when_an_earlier_group_is_removed() {
    let (_ctx, mut app) = fixture();
    seed_two_bass_and_drum(&mut app);
    app.select_group(1);
    let mut groups = app.session.project().lane_groups.clone();
    groups.remove(0);
    groups.push(LaneGroup::new("Loop", LaneRole::Loop, vec![1]));
    app.session
        .edit_discrete(EditCommand::SetLaneGroups(groups))
        .unwrap();
    app.reconcile_selection();
    assert_eq!(app.inspector_page(), inspector::Page::Group(0));
    app.history_step(false);
    assert_eq!(app.inspector_page(), inspector::Page::Group(1));
}

#[test]
fn inspector_commits_group_name_and_keeps_that_group_selected() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    seed_two_bass_and_drum(&mut app);
    app.open_inspector();
    app.select_group(0);
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert!(has_control(&output, "Inspector group Move down track 1"));
    let (_, name) = accessible_node(&output, "Inspector group name");
    assert_eq!(name.value(), Some("Bass"));
    focus_control(&ctx, &mut app, &output, "Inspector group name");
    frame(
        &ctx,
        &mut app,
        vec![
            key_event(egui::Key::A, egui::Modifiers::COMMAND),
            egui::Event::Text("Bass and subs".into()),
        ],
        egui::Modifiers::COMMAND,
    );
    assert_eq!(app.session.project().lane_groups[0].name, "Bass");
    press(&ctx, &mut app, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(app.session.project().lane_groups[0].name, "Bass and subs");
    assert_eq!(app.inspector_page(), inspector::Page::Group(0));
}

#[test]
fn inspector_escape_cancels_group_name_draft_without_adding_history() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    seed_two_bass_and_drum(&mut app);
    app.open_inspector();
    app.select_group(0);
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    focus_control(&ctx, &mut app, &output, "Inspector group name");
    frame(
        &ctx,
        &mut app,
        vec![
            key_event(egui::Key::A, egui::Modifiers::COMMAND),
            egui::Event::Text("Temporary draft".into()),
        ],
        egui::Modifiers::COMMAND,
    );
    press(&ctx, &mut app, egui::Key::Escape, egui::Modifiers::NONE);
    assert_eq!(app.session.project().lane_groups[0].name, "Bass");
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let (_, name) = accessible_node(&output, "Inspector group name");
    assert_eq!(name.value(), Some("Bass"));
    app.history_step(false);
    assert!(app.session.project().lane_groups.is_empty());
}

#[test]
fn mixer_group_names_fit_the_strip_in_every_theme() {
    each_theme(|theme| {
        let (ctx, mut app) = fixture();
        ctx.enable_accesskit();
        app.boards.module = BottomModule::Mixer;
        let name = "Wide Long Bass Group Name";
        app.session
            .edit_discrete(EditCommand::SetLaneGroups(vec![LaneGroup::new(
                name,
                LaneRole::Bass,
                vec![0],
            )]))
            .unwrap();
        let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        let screen = screen(&output);
        let title = screen.text(name).shape().visual_bounding_rect();
        let gain = screen.node(&format!("Group {name} gain value")).rect();
        assert!(title.width() <= 96.0, "{theme:?}: {title:?}");
        assert!(!title.intersects(gain), "{theme:?}: {title:?} and {gain:?}");
    });
}

#[test]
fn mixer_group_with_a_soloed_member_does_not_report_solo_elsewhere() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    app.boards.module = BottomModule::Mixer;
    seed_two_bass_and_drum(&mut app);
    click_named(&ctx, &mut app, "Arrangement track 1 solo");
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let screen = screen(&output);
    let group = screen.node("Inspect group Bass").rect();
    assert!(screen.texts().any(|text| {
        text.label() == "2 lanes" && group.x_range().contains(text.rect().center().x)
    }));
}

#[test]
fn mixer_group_strip_shows_group_controls_and_dims_member_when_group_muted() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    app.set_layout(|layout| layout.boards = true);
    app.boards.module = BottomModule::Mixer;
    seed_two_bass_and_drum(&mut app);
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert!(has_control(&output, "Group Bass mute"));
    assert!(has_control(&output, "Group Bass solo"));
    assert!(has_control(&output, "Inspect group Bass"));

    click_named(&ctx, &mut app, "Group Bass mute");
    assert!(app.session.project().lane_groups[0].muted);
    let any_solo = app.session.project().any_solo();
    assert_eq!(
        app.session.project().track_silence(0, any_solo),
        Some(Silence::GroupMuted)
    );

    let output = click_named(&ctx, &mut app, "Inspect group Bass");
    assert_eq!(app.inspector_page(), inspector::Page::Group(0));
    assert!(has_control(&output, "Inspector group name"));
    assert!(has_control(&output, "Inspector group role"));
    assert!(has_control(&output, "Inspector group ungroup"));

    click_named(&ctx, &mut app, "Inspector group ungroup");
    assert_eq!(app.session.project().lane_groups.len(), 1);
    assert_eq!(app.session.project().lane_groups[0].name, "Drums");
}

#[test]
fn inspector_song_and_track_controls_and_palette_commands_operate_groups() {
    use commands::Command;
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    seed_two_bass_and_drum(&mut app);
    app.open_inspector();
    app.clear_selection();
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert!(has_control(&output, "Auto-group by role"));
    let screen = screen(&output);
    assert_eq!(
        screen.named_count("Show lane group Bass in the Inspector"),
        1
    );
    assert_eq!(screen.named_count("Inspector open lane group Bass"), 1);

    app.select_track(0);
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert!(has_control(&output, "Inspector track lane group"));

    app.run_command(Command::CollapseLaneGroups, &ctx);
    assert!(
        app.session
            .project()
            .lane_groups
            .iter()
            .all(|g| g.collapsed)
    );
    app.run_command(Command::ExpandLaneGroups, &ctx);
    assert!(
        app.session
            .project()
            .lane_groups
            .iter()
            .all(|g| !g.collapsed)
    );
}

#[test]
fn agent_set_and_auto_group_lanes_roundtrip_via_state() {
    let (ctx, mut app, port) = agent_fixture();
    let reply = agent(
        &ctx,
        &mut app,
        &port,
        &[
            "set_lane_groups",
            r#"groups=[{"name":"Bass","role":"bass","tracks":[1],"gain_db":-3.0,"collapsed":false}]"#,
        ],
    );
    assert_eq!(reply["ok"], true, "{reply}");
    let state = agent(&ctx, &mut app, &port, &["state"]);
    assert_eq!(state["ok"], true, "{state}");
    assert_eq!(state["song"]["lane_groups"][0]["name"], "Bass");
    assert_eq!(state["song"]["lane_groups"][0]["role"], "Bass");
    assert_eq!(
        state["song"]["lane_groups"][0]["tracks"],
        serde_json::json!([1])
    );
    let track1 = state["song"]["tracks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["track"] == 1)
        .unwrap();
    assert_eq!(track1["group"], "Bass");

    let auto = agent(&ctx, &mut app, &port, &["auto_group_lanes"]);
    assert_eq!(auto["ok"], true, "{auto}");
}
