//! Effects tool window: skin, switches, knobs, saving and missing audio.

use super::*;

mod hardware;
mod rack;

fn activate_at_size(
    ctx: &egui::Context,
    app: &mut MixJamApp,
    size: Vec2,
    target: egui::accesskit::NodeId,
) {
    use egui::accesskit::{Action, ActionRequest};
    frame_at_size(
        ctx,
        app,
        vec![egui::Event::AccessKitActionRequest(ActionRequest {
            action: Action::Focus,
            target,
            data: None,
        })],
        egui::Modifiers::NONE,
        size,
    );
    frame_at_size(
        ctx,
        app,
        vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)],
        egui::Modifiers::NONE,
        size,
    );
}

fn numeric_glyph_bounds_in(output: &egui::FullOutput, slot: Rect, name: &str) -> Rect {
    screen(output)
        .texts()
        .skip_while(|text| text.label() != "EFFECT STUDIO")
        .filter(|text| text.label().trim_end_matches(" Hz").parse::<f64>().is_ok())
        .filter_map(|text| {
            let shape = text.shape();
            let bounds = shape.galley.mesh_bounds.translate(shape.pos.to_vec2());
            slot.contains(bounds.center()).then_some(bounds)
        })
        .reduce(|bounds, next| bounds.union(next))
        .unwrap_or_else(|| panic!("Missing numeric glyphs for {name}."))
}

fn caption_bounds_below(output: &egui::FullOutput, slot: Rect, cap: &str, name: &str) -> Rect {
    screen(output)
        .texts()
        .skip_while(|text| text.label() != "EFFECT STUDIO")
        .filter(|text| text.label().eq_ignore_ascii_case(cap))
        .filter_map(|text| {
            let shape = text.shape();
            let bounds = shape.galley.mesh_bounds.translate(shape.pos.to_vec2());
            let near_x =
                bounds.center().x >= slot.left() - 20.0 && bounds.center().x <= slot.right() + 20.0;
            let below = bounds.top() >= slot.bottom() && bounds.top() <= slot.bottom() + 24.0;
            (near_x && below).then_some(bounds)
        })
        .reduce(|bounds, next| bounds.union(next))
        .unwrap_or_else(|| panic!("Missing caption glyphs {cap} under {name}."))
}

fn text_uses_value_font(output: &egui::FullOutput, label: &str) -> bool {
    screen(output).texts().any(|text| {
        text.label() == label
            && text
                .shape()
                .galley
                .job
                .sections
                .iter()
                .any(|s| s.format.font_id.family == theme::value_family())
    })
}

fn studio_hardware_counts(output: &egui::FullOutput, within: Rect) -> (usize, usize) {
    let displays = output
        .shapes
        .iter()
        .filter(|s| {
            matches!(
                &s.shape,
                egui::Shape::Rect(rect)
                    if rect.fill == theme::HARDWARE_DISPLAY && within.contains_rect(rect.rect)
            )
        })
        .count();
    let grains = output
        .shapes
        .iter()
        .filter(|s| {
            matches!(
                &s.shape,
                egui::Shape::Rect(rect) if rect.fill_texture_id() != egui::TextureId::default()
            )
        })
        .count();
    (displays, grains)
}

fn assert_rects_fit_without_overlap(container: Rect, items: &[(&str, Rect)], context: &str) {
    let outer = container.expand(0.5);
    for (name, rect) in items {
        assert!(outer.contains_rect(*rect), "{context} {name}: {rect:?}");
    }
    for i in 0..items.len() {
        for j in (i + 1)..items.len() {
            assert!(
                !items[i].1.shrink(0.5).intersects(items[j].1.shrink(0.5)),
                "{context}: {} ({:?}) overlaps {} ({:?})",
                items[i].0,
                items[i].1,
                items[j].0,
                items[j].1,
            );
        }
    }
}
