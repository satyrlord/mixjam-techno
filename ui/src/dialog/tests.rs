use super::*;

fn pointer(pos: Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    }
}

#[test]
fn resized_window_collapses_in_place_and_restores_its_size_and_draft() {
    let ctx = egui::Context::default();
    configure_style(&ctx);
    let mut open = true;
    let mut draft = String::from("Unfinished edit");
    let mut body_calls = 0;
    let mut frame = |events: Vec<egui::Event>| {
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(960.0, 720.0))),
                focused: true,
                events,
                ..Default::default()
            },
            |ctx| {
                window("Resize fixture")
                    .open(&mut open)
                    .default_width(420.0)
                    .show(ctx, |ui| {
                        body_calls += 1;
                        ui.text_edit_singleline(&mut draft);
                    });
            },
        );
    };
    for _ in 0..3 {
        frame(vec![]);
    }
    let geometry = || {
        ctx.data(|d| {
            d.get_temp::<Geometry>(egui::Id::new("Resize fixture").with("hardware-geometry"))
        })
        .unwrap()
    };
    let before = geometry();
    let start = before.position + before.size - Vec2::splat(2.0);
    frame(vec![egui::Event::PointerMoved(start), pointer(start, true)]);
    let end = start + Vec2::new(80.0, 50.0);
    frame(vec![egui::Event::PointerMoved(end)]);
    frame(vec![pointer(end, false)]);
    frame(vec![]);
    let resized = geometry();
    assert!(
        resized.size.x > before.size.x + 60.0,
        "Right edge must resize"
    );
    assert!(resized.size.y > before.size.y + 30.0);
    let collapse = resized.position + Vec2::new(24.0, HEADER / 2.0);
    frame(vec![
        egui::Event::PointerMoved(collapse),
        pointer(collapse, true),
    ]);
    frame(vec![pointer(collapse, false)]);
    for _ in 0..3 {
        frame(vec![]);
    }
    assert!(is_collapsed(&ctx, "Resize fixture"));
    let small = ctx
        .memory(|m| m.area_rect(egui::Id::new("Resize fixture")))
        .unwrap();
    assert!((small.height() - HEADER).abs() < 1.0);
    assert_eq!(geometry().position, resized.position);
    assert_eq!(geometry().size, resized.size);
    frame(vec![
        egui::Event::PointerMoved(collapse),
        pointer(collapse, true),
    ]);
    frame(vec![pointer(collapse, false)]);
    for _ in 0..3 {
        frame(vec![]);
    }
    assert!(!is_collapsed(&ctx, "Resize fixture"));
    assert_eq!(geometry().position, resized.position);
    assert_eq!(geometry().size, resized.size);
    assert_eq!(draft, "Unfinished edit");
    assert!(body_calls > 3);
    assert!(open);
}

#[test]
fn shrinking_viewport_keeps_collapsed_header_and_expanded_body_reachable() {
    let original = Geometry {
        position: Pos2::new(900.0, 600.0),
        size: Vec2::new(900.0, 650.0),
    };
    let viewport = Rect::from_min_size(Pos2::new(8.0, 8.0), Vec2::new(944.0, 704.0));
    for collapsed in [false, true] {
        let bounded = constrain(original, viewport, collapsed, MIN_SIZE);
        let visible = Vec2::new(
            bounded.size.x,
            if collapsed { HEADER } else { bounded.size.y },
        );
        assert!(viewport.contains_rect(Rect::from_min_size(bounded.position, visible)));
        assert_eq!(bounded.size, original.size);
    }
}

#[test]
fn short_modal_follows_its_content_below_the_minimum_height() {
    let ctx = egui::Context::default();
    configure_style(&ctx);
    let frame = || {
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(960.0, 720.0))),
                ..Default::default()
            },
            |ctx| {
                modal(ctx, "Short fixture", "Short fixture", |ui| {
                    ui.label("One line of text.");
                });
            },
        );
    };
    let height = || {
        ctx.data(|d| {
            d.get_temp::<Geometry>(egui::Id::new("Short fixture").with("hardware-geometry"))
        })
        .unwrap()
        .size
        .y
    };
    for _ in 0..3 {
        frame();
    }
    let fitted = height();
    assert!(
        fitted < MIN_SIZE.y,
        "A short modal keeps an empty bay: {fitted}"
    );
    for _ in 0..3 {
        frame();
    }
    assert_eq!(height(), fitted);
    let painted = ctx
        .memory(|m| m.area_rect(egui::Id::new("Short fixture")))
        .unwrap();
    assert!(
        (painted.height() - fitted).abs() < 1.0,
        "{painted:?} / {fitted}"
    );
}

#[test]
fn fitted_modal_keeps_short_wide_content_above_the_horizontal_scrollbar() {
    for height in [20.0, 40.0, 100.0] {
        let ctx = egui::Context::default();
        configure_style(&ctx);
        ctx.style_mut(|style| style.animation_time = 0.0);
        let mut content = Rect::NOTHING;
        let mut clip = Rect::NOTHING;
        let mut visible_bar = false;
        for _ in 0..12 {
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(960.0, 720.0))),
                    ..Default::default()
                },
                |ctx| {
                    modal(ctx, "Wide fixture", "Wide fixture", |ui| {
                        content = ui
                            .allocate_exact_size(Vec2::new(800.0, height), Sense::hover())
                            .0;
                        clip = ui.clip_rect();
                    });
                },
            );
            visible_bar = output.shapes.iter().any(|shape| {
                matches!(&shape.shape, egui::Shape::Rect(rect)
                        if rect.fill == roles().legend
                            && rect.rect.width() > 100.0
                            && rect.rect.height() < 16.0
                            && rect.rect.top() >= content.bottom()
                            && shape.clip_rect.contains_rect(rect.rect))
            });
        }
        assert!(
            content.width() > clip.width(),
            "The fixture must scroll horizontally."
        );
        assert!(
            content.bottom() <= clip.bottom(),
            "A fitted dialog must leave room for its horizontal scrollbar: \
                 {content:?} / {clip:?}"
        );
        assert!(
            visible_bar,
            "The horizontal scrollbar must stay visible below {height}-point content."
        );
    }
}

#[test]
fn modal_title_and_body_text_stay_within_their_clip_rects() {
    let ctx = egui::Context::default();
    configure_style(&ctx);
    let body_text = "The song and the recorded take have unsaved changes that will be lost unless you save them before closing.";
    let title = "Save your changes before closing this project?";
    let mut output = egui::FullOutput::default();
    for _ in 0..3 {
        output = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(960.0, 720.0))),
                ..Default::default()
            },
            |ctx| {
                modal(ctx, "Save your changes?", title, |ui| {
                    ui.label(body_text);
                });
            },
        );
    }
    let (body, body_clip) = output
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            egui::Shape::Text(text) if text.galley.job.text == body_text => {
                Some((text, shape.clip_rect))
            }
            _ => None,
        })
        .expect("modal body text must be painted");
    assert!(
        body.pos.x >= body_clip.left() - 0.5,
        "modal body clipped on left: pos.x={} clip.left={}",
        body.pos.x,
        body_clip.left()
    );
    assert!(
        body.pos.x + body.galley.size().x <= body_clip.right() + 0.5,
        "modal body clipped on right: right={} clip.right={}",
        body.pos.x + body.galley.size().x,
        body_clip.right()
    );
    let (header, header_clip) = output
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            egui::Shape::Text(text) if text.galley.job.text == title_text(title) => {
                Some((text, shape.clip_rect))
            }
            _ => None,
        })
        .expect("modal header title must be painted");
    assert!(
        header.pos.x >= header_clip.left() - 0.5,
        "modal title clipped on left: pos.x={} clip.left={}",
        header.pos.x,
        header_clip.left()
    );
    assert!(
        header.pos.x + header.galley.size().x <= header_clip.right() + 0.5,
        "modal title clipped on right: right={} clip.right={}",
        header.pos.x + header.galley.size().x,
        header_clip.right()
    );
}
