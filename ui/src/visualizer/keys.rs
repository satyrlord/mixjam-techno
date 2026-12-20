//! The Visualizer window's keys. Each acts once per press, without modifiers,
//! and an open list or menu keeps every key.

use super::super::input::plain_key;
use super::*;

pub(super) fn handle(
    ctx: &egui::Context,
    fullscreen: bool,
    shared: &mut VisualizerShared,
    action: &mut VisualizerAction,
) {
    choose_mode(ctx, &mut shared.options, &mut shared.options_dirty);
    // A focused control takes Space and the arrows itself.
    let free = ctx.memory(|memory| memory.focused().is_none());
    if shared.options.mode == VisualizerMode::Analyzer {
        action.reset |= plain_key(ctx, egui::Key::R);
        action.toggle_freeze |= plain_key(ctx, egui::Key::F);
    } else {
        step_scene(
            ctx,
            free,
            shared.unavailable_scenes,
            &mut shared.options,
            &mut shared.options_dirty,
        );
    }
    if plain_key(ctx, egui::Key::F9) {
        action.close = true;
    }
    if plain_key(ctx, egui::Key::F11) {
        action.toggle_fullscreen = true;
    } else if plain_key(ctx, egui::Key::Escape) {
        action.toggle_fullscreen = fullscreen;
        action.close |= !fullscreen;
    }
    action.play_pause |= free && plain_key(ctx, egui::Key::Space);
}

fn choose_mode(ctx: &egui::Context, options: &mut VisualizerOptions, dirty: &mut bool) {
    for (key, mode) in [
        (egui::Key::Num1, VisualizerMode::Analyzer),
        (egui::Key::Num2, VisualizerMode::Sample),
        (egui::Key::Num3, VisualizerMode::Party),
    ] {
        if options.mode != mode && plain_key(ctx, key) {
            options.mode = mode;
            *dirty = true;
        }
    }
}

fn step_scene(
    ctx: &egui::Context,
    free: bool,
    unavailable: u128,
    options: &mut VisualizerOptions,
    dirty: &mut bool,
) {
    let pressed = |bracket, arrow| plain_key(ctx, bracket) || (free && plain_key(ctx, arrow));
    let step = if pressed(egui::Key::OpenBracket, egui::Key::ArrowLeft) {
        -1
    } else if pressed(egui::Key::CloseBracket, egui::Key::ArrowRight) {
        1
    } else {
        return;
    };
    options.party_preset = party::step_scene_available(options.party_preset, step, unavailable);
    *dirty = true;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One frame of the window with `events`, and what its keys did.
    fn press(
        ctx: &egui::Context,
        shared: &mut VisualizerShared,
        fullscreen: bool,
        events: Vec<egui::Event>,
        modifiers: egui::Modifiers,
    ) -> VisualizerAction {
        let mut action = VisualizerAction::default();
        let input = egui::RawInput {
            events,
            modifiers,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| handle(ctx, fullscreen, shared, &mut action));
        action
    }

    fn key_event(key: egui::Key, pressed: bool) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }
    }

    /// Each key goes down and up again.
    fn tap<const N: usize>(keys: [egui::Key; N]) -> Vec<egui::Event> {
        keys.into_iter()
            .flat_map(|key| [key_event(key, true), key_event(key, false)])
            .collect()
    }

    fn party() -> VisualizerShared {
        let mut shared = VisualizerShared::default();
        shared.options.mode = VisualizerMode::Party;
        shared
    }

    #[test]
    fn a_held_or_modified_key_does_nothing_more() {
        let ctx = egui::Context::default();
        let mut shared = party();
        let none = egui::Modifiers::NONE;
        let down = [egui::Key::Space, egui::Key::CloseBracket].map(|key| key_event(key, true));
        for first in [true, false] {
            let action = press(&ctx, &mut shared, false, down.to_vec(), none);
            assert_eq!(action.play_pause, first);
            assert_eq!(shared.options.party_preset, 1);
        }
        let up = [egui::Key::Space, egui::Key::CloseBracket].map(|key| key_event(key, false));
        press(&ctx, &mut shared, false, up.to_vec(), none);
        shared = party();
        let ctrl = egui::Modifiers::COMMAND;
        for letter in [egui::Key::R, egui::Key::F, egui::Key::Num1] {
            let action = press(&ctx, &mut shared, false, tap([letter]), ctrl);
            assert!(!action.reset && !action.toggle_freeze);
        }
        assert_eq!(shared.options.mode, VisualizerMode::Party);
        assert!(!shared.options_dirty);
        for (preset, bracket) in [
            (party::step_scene(0, -1), egui::Key::OpenBracket),
            (0, egui::Key::CloseBracket),
            (1, egui::Key::ArrowRight),
        ] {
            press(&ctx, &mut shared, false, tap([bracket]), none);
            assert_eq!(shared.options.party_preset, preset);
        }
        assert!(shared.options_dirty);
    }

    #[test]
    fn reset_and_freeze_act_only_where_the_window_shows_them() {
        let ctx = egui::Context::default();
        for mode in VisualizerMode::ALL {
            let mut shared = party();
            shared.options.mode = mode;
            let keys = tap([egui::Key::R, egui::Key::F]);
            let action = press(&ctx, &mut shared, false, keys, egui::Modifiers::NONE);
            let shown = mode == VisualizerMode::Analyzer;
            assert_eq!(action.reset, shown, "{mode:?}");
            assert_eq!(action.toggle_freeze, shown, "{mode:?}");
        }
    }

    #[test]
    fn an_open_list_keeps_the_keys() {
        let ctx = egui::Context::default();
        let mut shared = party();
        egui::Popup::open_id(&ctx, egui::Id::new("presets"));
        let keys = [
            egui::Key::Escape,
            egui::Key::Space,
            egui::Key::Num1,
            egui::Key::F9,
        ];
        let action = press(&ctx, &mut shared, false, tap(keys), egui::Modifiers::NONE);
        assert!(!action.close && !action.play_pause);
        assert_eq!(shared.options.mode, VisualizerMode::Party);
    }

    #[test]
    fn a_focused_control_keeps_space_and_the_arrows() {
        let ctx = egui::Context::default();
        let mut shared = party();
        ctx.memory_mut(|memory| memory.request_focus(egui::Id::new("button")));
        let events = tap([egui::Key::Space, egui::Key::ArrowRight]);
        let action = press(&ctx, &mut shared, false, events, egui::Modifiers::NONE);
        assert!(!action.play_pause);
        assert_eq!(shared.options.party_preset, 0);
    }

    #[test]
    fn escape_leaves_fullscreen_first_and_f9_closes() {
        let ctx = egui::Context::default();
        let mut shared = party();
        let mut one = |pressed, fullscreen| {
            let none = egui::Modifiers::NONE;
            press(&ctx, &mut shared, fullscreen, tap([pressed]), none)
        };
        let action = one(egui::Key::Escape, true);
        assert!(action.toggle_fullscreen && !action.close);
        let action = one(egui::Key::Escape, false);
        assert!(!action.toggle_fullscreen && action.close);
        let action = one(egui::Key::F9, true);
        assert!(!action.toggle_fullscreen && action.close);
        assert!(one(egui::Key::F11, false).toggle_fullscreen);
    }

    #[test]
    fn scene_keys_skip_unavailable_landscapes() {
        let ctx = egui::Context::default();
        let mut shared = party();
        shared.unavailable_scenes = shaders::LANDSCAPE_MASK;
        shared.options.party_preset = 0;
        let none = egui::Modifiers::NONE;
        press(
            &ctx,
            &mut shared,
            false,
            tap([egui::Key::OpenBracket]),
            none,
        );
        assert!(!shaders::is_scene_unavailable(
            shared.unavailable_scenes,
            shared.options.party_preset
        ));
        press(
            &ctx,
            &mut shared,
            false,
            tap([egui::Key::CloseBracket]),
            none,
        );
        assert_eq!(shared.options.party_preset, 0);
    }
}
