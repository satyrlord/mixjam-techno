use super::*;
use mixjam_techno::library::Library;

#[test]
fn format_bytes_scales_units_cleanly() {
    assert_eq!(format_bytes(512), "512 B");
    assert_eq!(format_bytes(2048), "2 KB");
    assert_eq!(format_bytes(15 * 1024 * 1024), "15.0 MB");
    assert_eq!(format_bytes(2 * 1024 * 1024 * 1024), "2.00 GB");
}

#[test]
fn options_updates_and_libraries_pages_render_across_themes_with_instant_footer() {
    for theme in theme::Theme::ALL {
        let mut session =
            Session::headless(Arc::new(Library::empty()), Project::default()).unwrap();
        session.set_theme_fixture(theme);
        let mut app = MixJamApp::from_session(session, DEFAULT_STATUS.into(), false);
        let ctx = egui::Context::default();
        configure_style(&ctx);
        ctx.enable_accesskit();

        let render_page = |app: &mut MixJamApp, page: options::Page| {
            app.open_options_page(&ctx, page);
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(960.0, 720.0))),
                ..Default::default()
            };
            let output = ctx.run(input, |ctx| {
                theme::adopt(ctx, theme);
                app.options_window(ctx);
            });
            output
                .platform_output
                .accesskit_update
                .as_ref()
                .map(|update| {
                    update
                        .nodes
                        .iter()
                        .filter_map(|(_, node)| {
                            node.label().or_else(|| node.value()).map(str::to_owned)
                        })
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default()
        };

        let updates = render_page(&mut app, options::Page::Updates);
        for expected in [
            "Check for updates",
            "Check for updates on startup",
            "Close",
            "Changes on this page take effect right away.",
        ] {
            assert!(
                updates.iter().any(|name| name == expected),
                "{theme:?} Updates: missing {expected:?} in {updates:?}"
            );
        }

        let libraries = render_page(&mut app, options::Page::Libraries);
        for expected in [
            "eJay Shop",
            "Magix Store",
            "Archive.org Sample CDs",
            "Add library folder",
            "Close",
        ] {
            assert!(
                libraries.iter().any(|name| name == expected),
                "{theme:?} Libraries: missing {expected:?} in {libraries:?}"
            );
        }
    }
}

#[test]
fn check_updates_toggle_applies_immediately_without_dirtying_options_draft() {
    let root = mixjam_techno::test_folder::TestFolder::new("mixjam-instant-updates-toggle");
    let session = Session::headless(Arc::new(Library::empty()), Project::default())
        .unwrap()
        .with_settings_root(root.to_path_buf());
    let mut app = MixJamApp::from_session(session, DEFAULT_STATUS.into(), false);
    assert!(
        app.update_install_blocker(InstallKind::Installed, true)
            .is_some()
    );
    assert!(
        app.update_install_blocker(InstallKind::Portable, true)
            .is_none()
    );
    let ctx = egui::Context::default();
    configure_style(&ctx);
    ctx.enable_accesskit();
    app.open_options_page(&ctx, options::Page::Updates);
    let before_rev = app.session.options_revision();
    assert!(app.session.options().check_updates_on_startup);

    app.session.set_check_updates_on_startup(false).unwrap();
    assert!(!app.session.options().check_updates_on_startup);
    assert_eq!(app.session.options_revision(), before_rev);
    let facts = options::facts(&app.session);
    assert!(!app.options.as_ref().unwrap().pending(&facts));
    assert!(!app.options.as_ref().unwrap().stale(&facts));

    // Applying an unrelated preference edit preserves the instant toggle.
    let mut draft_values = app.session.options().clone();
    draft_values.check_updates_on_startup = true;
    draft_values.show_tooltips = !draft_values.show_tooltips;
    app.session
        .apply_options(draft_values, app.session.options_revision(), false)
        .unwrap();
    assert!(!app.session.options().check_updates_on_startup);
}

#[test]
fn failed_startup_check_save_keeps_the_active_value_and_allows_retry() {
    let root = mixjam_techno::test_folder::TestFolder::new("mixjam-toggle-failure");
    let session = Session::headless(Arc::new(Library::empty()), Project::default()).unwrap();
    let mut session = session.with_settings_root(root.to_path_buf());
    let path = root.join("options.json");
    std::fs::create_dir(&path).unwrap();
    assert!(session.set_check_updates_on_startup(false).is_err());
    assert!(session.options().check_updates_on_startup);
    std::fs::remove_dir(&path).unwrap();
    session.set_check_updates_on_startup(false).unwrap();
    assert!(
        !session
            .with_settings_root(root.to_path_buf())
            .options()
            .check_updates_on_startup
    );
}

#[test]
fn player_header_options_button_fits_without_overlap_at_minimum_size() {
    for theme in theme::Theme::ALL {
        let mut session =
            Session::headless(Arc::new(Library::empty()), Project::default()).unwrap();
        session.set_theme_fixture(theme);
        let mut app = MixJamApp::from_session(session, DEFAULT_STATUS.into(), false);
        app.options = None;
        let ctx = egui::Context::default();
        configure_style(&ctx);
        ctx.enable_accesskit();
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, PLAYER_SIZE.into())),
            ..Default::default()
        };
        let output = ctx.run(input, |ctx| {
            theme::adopt(ctx, theme);
            app.draw_player(ctx);
        });
        let update = output.platform_output.accesskit_update.as_ref().unwrap();
        let bounds_of = |wanted: &str, role: egui::accesskit::Role| {
            update.nodes.iter().find_map(|(_, node)| {
                (node.role() == role)
                    .then(|| node.label().or_else(|| node.value()))
                    .flatten()
                    .filter(|label| label.eq_ignore_ascii_case(wanted))
                    .and_then(|_| node.bounds())
            })
        };
        let player_label = bounds_of("PLAYER", egui::accesskit::Role::Label).unwrap();
        let options_btn = bounds_of("Options", egui::accesskit::Role::Button).unwrap();
        assert!(
            options_btn.x0 > player_label.x1 + 4.0,
            "{theme:?}: Options ({options_btn:?}) crowds Player ({player_label:?})"
        );
        assert!(
            options_btn.width() >= 95.0,
            "{theme:?}: Options button too narrow ({:?})",
            options_btn.width()
        );
    }
}
