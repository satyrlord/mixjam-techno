//! Room for the panels around the score. The Sounds panel and the lower
//! panel's board share the window's height. When they do not both fit, the one
//! opened last shows and the other folds: the Sounds panel to its bar, the
//! lower panel away. The saved layout keeps every choice, so a larger window
//! shows both again.
use super::*;
use mixjam_techno::application::options::WorkspaceLayout;

/// The height that the Sounds panel leaves the score.
pub(super) const SCORE_MIN_HEIGHT: f32 = BottomModule::ARRANGEMENT_RESERVE;
/// The Sounds panel's least height: its header, chips, and two rows of tiles.
pub(super) const SOUNDS_MIN_HEIGHT: f32 = 184.0;

/// A panel that can fold to make room for another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Panel {
    Sounds,
    Inspector,
    Boards,
}

/// The panels the score shows this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Room {
    pub sounds: bool,
    pub inspector: bool,
    pub boards: bool,
}

/// The height the panels share, as last laid out: between the top bar and the
/// status bar, and the open board's part of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Space {
    pub height: f32,
    pub board: f32,
}

impl Default for Space {
    /// The default window, before its first frame.
    fn default() -> Self {
        Self {
            height: 900.0,
            board: 290.0,
        }
    }
}

/// The folding panels: which show this frame, the space they were chosen
/// for, and which of the two that share it was opened last.
pub(super) struct Panels {
    /// The panels that show this frame, and the space they were chosen for.
    pub(super) room: Room,
    pub(super) space: Space,
    /// The Sounds panel or the board, whichever was opened last.
    pub(super) latest: Panel,
}

impl Default for Panels {
    fn default() -> Self {
        Self {
            room: Room::default(),
            space: Space::default(),
            latest: Panel::Boards,
        }
    }
}

/// Which panels show. `latest` wins where the Sounds panel and the board do
/// not both fit. The Inspector fits beside the score in every window.
pub(super) fn resolve(layout: WorkspaceLayout, space: Space, latest: Panel) -> Room {
    if layout.maximised {
        return Room::default();
    }
    let crowded = layout.sounds
        && layout.boards
        && space.height - space.board - SOUNDS_MIN_HEIGHT < SCORE_MIN_HEIGHT;
    Room {
        sounds: layout.sounds && !(crowded && latest != Panel::Sounds),
        inspector: layout.inspector,
        boards: layout.boards && !(crowded && latest == Panel::Sounds),
    }
}

impl MixJamApp {
    /// Measure the space the panels share. Call after the top bar and the
    /// status bar are laid out, before the panels.
    pub(super) fn measure_room(&mut self, ctx: &egui::Context) {
        let available = ctx.available_rect();
        // The open board's height: as last resized, and at least its board's
        // minimum.
        let board =
            egui::containers::panel::PanelState::load(ctx, egui::Id::new(view::LOWER_PANEL_ID))
                .map_or_else(
                    || (ctx.content_rect().height() * 0.28).clamp(220.0, 290.0),
                    |state| state.rect.height(),
                )
                .max(self.boards.module.minimum_height(available.height()));
        let space = Space {
            height: available.height(),
            board,
        };
        if space != self.panels.space {
            self.panels.space = space;
            self.resolve_room();
        }
    }

    /// Decide again which panels show, after the layout or the space changed.
    pub(super) fn resolve_room(&mut self) {
        self.panels.room = resolve(self.session.layout(), self.panels.space, self.panels.latest);
    }

    /// `panel` was opened: it takes the room it shares first.
    pub(super) fn claim(&mut self, panel: Panel) {
        if panel != Panel::Inspector {
            self.panels.latest = panel;
        }
        self.resolve_room();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout(sounds: bool, inspector: bool, boards: bool) -> WorkspaceLayout {
        WorkspaceLayout {
            sounds,
            inspector,
            boards,
            ..WorkspaceLayout::default()
        }
    }

    #[test]
    fn a_tall_window_shows_every_panel() {
        let tall = Space {
            height: 914.0,
            board: 400.0,
        };
        for latest in [Panel::Sounds, Panel::Boards] {
            assert_eq!(
                resolve(layout(true, true, true), tall, latest),
                Room {
                    sounds: true,
                    inspector: true,
                    boards: true
                }
            );
        }
    }

    #[test]
    fn a_short_window_gives_the_sounds_panel_or_the_board_the_height() {
        let short = Space {
            height: 634.0,
            board: 370.0,
        };
        let room = resolve(layout(true, true, true), short, Panel::Boards);
        assert!(room.boards && !room.sounds && room.inspector);
        let room = resolve(layout(true, true, true), short, Panel::Sounds);
        assert!(room.sounds && !room.boards && room.inspector);
        // Alone, either one shows.
        let room = resolve(layout(true, false, false), short, Panel::Boards);
        assert!(room.sounds && !room.boards);
        let maximised = WorkspaceLayout {
            maximised: true,
            ..layout(true, true, true)
        };
        assert_eq!(resolve(maximised, short, Panel::Boards), Room::default());
    }
}
