//! EQ window: channel EQ, compressor, ducker, drive and width.

use super::*;

mod controls;
mod hardware;

fn eq_window_frame(size: Vec2) -> (egui::Context, egui::FullOutput) {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    ctx.style_mut(|style| style.animation_time = 0.0);
    app.set_layout(|layout| {
        layout.boards = false;
        layout.sounds = false;
        layout.inspector = false;
    });
    let mut track = app.session.project().tracks[0].clone();
    track.eq.on = true;
    track.drive.on = true;
    track.compressor.on = true;
    track.ducker.on = true;
    track.ducker.key = 2;
    app.session
        .edit(EditCommand::SetTrack {
            index: 0,
            track: Box::new(track),
        })
        .unwrap();
    app.eq_track = Some(0);
    for _ in 0..8 {
        frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
    }
    let output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
    (ctx, output)
}

fn interactive_eq_controls(output: &egui::FullOutput) -> Vec<(String, Rect)> {
    use egui::accesskit::Role;
    let update = output
        .platform_output
        .accesskit_update
        .as_ref()
        .expect("accesskit");
    let map: std::collections::HashMap<_, _> =
        update.nodes.iter().map(|(id, node)| (*id, node)).collect();
    let root = update
        .nodes
        .iter()
        .find_map(|(id, node)| {
            (node.role() == Role::Dialog
                && node
                    .label()
                    .is_some_and(|label| label.eq_ignore_ascii_case("Track 1 EQ")))
            .then_some(*id)
        })
        .expect("Track 1 EQ dialog node");
    let mut stack = vec![root];
    let mut controls = Vec::new();
    while let Some(id) = stack.pop() {
        let Some(node) = map.get(&id) else {
            continue;
        };
        stack.extend_from_slice(node.children());
        let interactive = matches!(
            node.role(),
            Role::Button
                | Role::CheckBox
                | Role::RadioButton
                | Role::Slider
                | Role::SpinButton
                | Role::TextInput
        );
        if interactive && let (Some(label), Some(b)) = (node.label(), node.bounds()) {
            controls.push((
                label.to_owned(),
                Rect::from_min_max(
                    Pos2::new(b.x0 as f32, b.y0 as f32),
                    Pos2::new(b.x1 as f32, b.y1 as f32),
                ),
            ));
        }
    }
    controls
}
