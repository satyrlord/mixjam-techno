//! Top bar and transport: section toggles and names, transport buttons, song name,
//! position readout, tempo and the score toolbar.

use super::*;

mod controls_and_hardware;
mod sections_and_bar;

fn retitle(app: &mut MixJamApp, title: &str) {
    let mut project = app.session.project().clone();
    project.title = title.into();
    app.session = Session::headless(
        Arc::new(Library::fixture(app.session.library().samples.to_vec())),
        project,
    )
    .unwrap();
}

/// The song name's painted text: its bounds and galley.
fn song_name_text(output: &egui::FullOutput, title: &str) -> (Rect, Arc<egui::Galley>) {
    let text = title_text(title);
    // The top bar's; the Inspector's song page shows it too.
    let mut names = screen(output)
        .texts()
        .filter(|name| name.label() == text && name.rect().min.y < TOP_BAR_HEIGHT)
        .map(|name| (name.rect(), name.shape().galley.clone()));
    let name = names
        .next()
        .unwrap_or_else(|| panic!("Missing song name: {text}"));
    assert!(
        names.next().is_none(),
        "The song name is painted once: {text}"
    );
    name
}
