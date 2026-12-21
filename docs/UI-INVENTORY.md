# UI inventory

This page lists every screen of the application. A screen is one surface
with clear edges: a region of the main window, a board, a window, a dialog,
a popup, or one tab of one of these. Give each design pass or review one
screen, and name it by its ID.

[DESIGN.md](DESIGN.md) is the visual contract, and the
[user guide](USER-GUIDE.md) gives the behavior. This page names the screens,
what each one holds, where it stops, the code that draws it, and the captures
that show it.

## Contents

- [How to use this page](#how-to-use-this-page)
- [Screen list](#screen-list)
- [Screen pages](#screen-pages)
- [States to check](#states-to-check)
- [Shared parts](#shared-parts)
- [Outside the inventory](#outside-the-inventory)
- [Keep this page current](#keep-this-page-current)

## How to use this page

Each tab, page, view, or mode is a separate screen. Its content differs from
the other tabs of the same window, so a pass on it works on that content
only. An ID with a dot, such as `U1.2`, is one tab of a window. The part
before the dot names the window. A pass on a tab can change the frame that
all tabs share, such as the page selector. Then check the other tabs of that
window too.

The ID letters are:

| Letter | Group |
| --- | --- |
| M | Regions of the main window |
| B | Lower panel and its boards |
| T | Tool windows |
| U | Utility windows |
| D | Blocking dialogs |
| P | Popups and menus |
| V | Visualizer, a separate operating-system window |
| S | Shared parts: not screens, but code that many screens use |

Each entry has these fields:

- **Opens**: the action that shows the screen.
- **Palette**: the fixed tool palette from [Colors](design/colors.md), or the
  workspace roles of the theme.
- **Holds**: the parts that the screen contains.
- **Edge**: the parts next to the screen that are not in it. Do not change
  them in a pass on this screen.
- **Code**: the files that draw the screen.
- **Spec**: the design page, and the user guide page for the behavior.
- **Captures**: the `-Views` names of `tools/verify-ui.ps1` that show the
  screen (see [UI verification](development/verification.md#ui-verification)).
  "None" means that you open the screen by hand or with
  [agent control](AGENT-CONTROL.md).

Every screen has the three themes: Studio, Aero, and Vintage. Each capture
runs in all three themes and at the three window sizes, unless you select
fewer.

## Screen list

| ID | Screen | Kind |
| --- | --- | --- |
| [M0](ui-inventory/main-window.md#m0-player) | Player | Window mode |
| [M1](ui-inventory/main-window.md#m1-top-bar) | Top bar | Region |
| [M2](ui-inventory/main-window.md#m2-tool-rail) | Tool rail | Region |
| [M3](ui-inventory/main-window.md#m3-status-bar) | Status bar | Region |
| [M4](ui-inventory/main-window.md#m4-sounds-panel) | Sounds panel | Region |
| [M5](ui-inventory/main-window.md#m5-song-overview) | Song overview | Region |
| [M6](ui-inventory/main-window.md#m6-score-toolbar) | Score toolbar | Region |
| [M7](ui-inventory/main-window.md#m7-ruler-and-sections) | Ruler and sections | Region |
| [M8](ui-inventory/main-window.md#m8-lane-headers) | Lane headers | Region |
| [M9](ui-inventory/main-window.md#m9-lanes-and-clips) | Lanes and clips | Region |
| [M10](ui-inventory/main-window.md#m10-automation-lanes) | Automation lanes | Region |
| [M11.1](ui-inventory/main-window.md#inspector) | Inspector: Song page | Region page |
| [M11.2](ui-inventory/main-window.md#inspector) | Inspector: Track page | Region page |
| [M11.3](ui-inventory/main-window.md#inspector) | Inspector: Clip page | Region page |
| [M11.4](ui-inventory/main-window.md#inspector) | Inspector: Several clips page | Region page |
| [B0](ui-inventory/lower-panel.md#b0-panel-frame-and-top-row) | Lower panel frame and top row | Region |
| [B1](ui-inventory/lower-panel.md#b1-mixer) | Mixer | Board |
| [B2](ui-inventory/lower-panel.md#b2-mastering) | Mastering | Board |
| [B3](ui-inventory/lower-panel.md#b3-fx-returns) | FX returns | Board |
| [B4.1](ui-inventory/lower-panel.md#b41-step-synth-notes) | Step synth Notes in Sample mode | Board view |
| [B4.2](ui-inventory/lower-panel.md#b42-step-synth-effects) | Step synth: Effects | Board view |
| [B4.3](ui-inventory/lower-panel.md#b43-step-synth-in-synth-mode) | Step synth Notes in Synth mode | Board view |
| [B4.4](ui-inventory/lower-panel.md#b44-step-synth-in-drums-mode) | Step synth Notes in Drums mode | Board view |
| [T1](ui-inventory/tool-windows.md#t1-sample-editor) | Sample editor | Tool window |
| [T2](ui-inventory/tool-windows.md#t2-time-stretcher) | Time Stretcher | Tool window |
| [T3](ui-inventory/tool-windows.md#t3-effect-studio) | Effect Studio | Tool window |
| [T4](ui-inventory/tool-windows.md#t4-track-n-eq) | Track N EQ | Tool window |
| [T5.1-T5.13](ui-inventory/tool-windows.md#t5-mastering-deep-edit) | Mastering deep edit: one per pedal | Tool window tab |
| [T6.1-T6.4](ui-inventory/tool-windows.md#t6-fx-deep-edit) | FX deep edit: one per effect | Tool window tab |
| [U1.1](ui-inventory/utility-windows.md#u11-options-audio) | Options: Audio | Utility window tab |
| [U1.2](ui-inventory/utility-windows.md#u12-options-workspace) | Options: Workspace | Utility window tab |
| [U1.3](ui-inventory/utility-windows.md#u13-options-libraries) | Options: Libraries | Utility window tab |
| [U1.4](ui-inventory/utility-windows.md#u14-options-visualizer) | Options: Visualizer | Utility window tab |
| [U1.5](ui-inventory/utility-windows.md#u15-options-updates) | Options: Updates | Utility window tab |
| [U2](ui-inventory/utility-windows.md#u2-sample-libraries) | Sample libraries | Libraries page controls |
| [U3.1](ui-inventory/utility-windows.md#u31-album-review-grid) | Album Review: grid | Utility window view |
| [U3.2](ui-inventory/utility-windows.md#u32-album-review-album-page) | Album Review: album page | Utility window view |
| [U4.1-U4.14](ui-inventory/utility-windows.md#u4-help) | Help: one per page | Utility window tab |
| [U5.1-U5.6](ui-inventory/utility-windows.md#u5-tool-help) | Tool Help: one per tool | Utility window |
| [U6](ui-inventory/utility-windows.md#u6-import-details) | Import details | Utility window |
| [U7](ui-inventory/utility-windows.md#u7-recorded-take) | Recorded take | Utility window |
| [D1](ui-inventory/dialogs-and-popups.md#d1-command-list) | Command list | Blocking dialog |
| [D2](ui-inventory/dialogs-and-popups.md#d2-save-your-changes) | Save your changes? | Blocking dialog |
| [D3](ui-inventory/dialogs-and-popups.md#d3-discard-changes) | Discard changes? | Blocking dialog |
| [D4](ui-inventory/dialogs-and-popups.md#d4-sample-conflicts) | Sample conflicts | Blocking dialog |
| [D5](ui-inventory/dialogs-and-popups.md#d5-import-sound) | Import sound | Blocking dialog |
| [D6](ui-inventory/dialogs-and-popups.md#d6-choose-path) | Choose path | Blocking dialog |
| [D7](ui-inventory/dialogs-and-popups.md#d7-recent-files) | Recent files | Blocking dialog |
| [P1](ui-inventory/dialogs-and-popups.md#p1-clip-menu) | Clip menu | Popup |
| [P2](ui-inventory/dialogs-and-popups.md#p2-section-menu-and-rename-field) | Section menu and rename field | Popup |
| [P3](ui-inventory/dialogs-and-popups.md#p3-automation-menu) | Automation menu | Popup |
| [P4](ui-inventory/dialogs-and-popups.md#p4-message-history) | Message history | Popup |
| [P5](ui-inventory/dialogs-and-popups.md#p5-fade-curve-menu) | Fade curve menu | Popup |
| [P6](ui-inventory/dialogs-and-popups.md#p6-mastering-preset-list) | Mastering preset list | Popup |
| [P7](ui-inventory/lower-panel.md#p7-step-synth-pattern-tools) | Step synth pattern tools | Popup |
| [V1.1](ui-inventory/dialogs-and-popups.md#v11-analyzer) | Visualizer: Analyzer | OS window tab |
| [V1.2](ui-inventory/dialogs-and-popups.md#v12-sample) | Visualizer: Sample | OS window tab |
| [V1.3](ui-inventory/dialogs-and-popups.md#v13-party) | Visualizer: Party | OS window tab |

## Screen pages

The screen entries are on these pages:

- [Main window](ui-inventory/main-window.md): the regions M1 to M10 and the
  Inspector
- [Lower panel](ui-inventory/lower-panel.md) covers the panel frame and
  boards B0 to B4.4 and the pattern tools popup P7.
- [Tool windows](ui-inventory/tool-windows.md): the sound tools and mixing
  windows T1 to T6
- [Utility windows](ui-inventory/utility-windows.md): Options, libraries,
  Album Review, Help, and notices
- [Dialogs, popups, and Visualizer](ui-inventory/dialogs-and-popups.md): the
  dialogs D1 to D7, the popups P1 to P6, and V1

## States to check

These states are not separate screens. They change how several screens show.
When a pass changes the size or the place of a screen, check the states that
apply to it.

| State | Screens | Captures |
| --- | --- | --- |
| Empty library at first start | M4, U2 | `first-run` |
| Maximised score | M2, M4, M9, M11, B0 | `maximised` |
| Lower panel folded | B0, M9 | `boards-folded` |
| Rail with icons only | M2 | `rail-icons` |
| Small window: panels share the room | M4, B0 | `sounds-panel` at 960x720 |
| Missing audio | M9, T1, T2, T3, B4.1, U6 | `missing`, `missing-edit`, `missing-stretch`, `missing-effects`, `missing-step-synth`, `missing-details` |
| Selected steps and value lanes | B4.3, B4.4 | `step-synth-micro`, `step-synth-flam`, `step-synth-roll`, `step-synth-probability`, `step-synth-filter` |
| Drum voice cycles and mute | B4.4 | `step-synth-tin`, `step-synth-thunder`, `step-synth-twin`, `step-synth-ghost`, `step-synth-dusty` |
| Pattern tools on notes and drums | B4.3, B4.4, P7 | `step-synth-tools`, `step-synth-drum-tools` |
| Collapsed window | T1 to T6, U1 to U7, D2 to D7 | None |
| Unapplied Options changes | U1.1 and U1.2 | `options-unapplied` |
| Mastering board on bypass | B2, B1 Master strip | `master-bypass` |

The panel room rules are in
[Room for the panels](design/components-score.md#room-for-the-panels) and
`ui/src/room.rs`. The collapsed state is in [Windows](design/layout.md#windows).

## Shared parts

These parts are not screens. Many screens use them, so a change in one of
them changes all of those screens. Give a shared part its own pass, and then
capture all views.

| ID | Part | Used by | Code | Spec |
| --- | --- | --- | --- | --- |
| S1 | Window shell: header, collapse, resize, focus, modal names | T1 to T6, U1 to U7, D2 to D7 | `ui/src/dialog.rs` | [Windows](design/layout.md#windows), [shared shell](design/components-shared-controls.md#shared-shell-and-controls) |
| S2 | Shared controls: buttons, header icons, rotaries, sliders, value fields, switches, footer status text | All screens | `ui/src/controls.rs`, `ui/src/controls/` | [shared controls](design/components-shared-controls.md#shared-shell-and-controls) |
| S3 | Studio hardware painters: panels, knobs, keys, faders, lamps, displays | M0, M1, B1 to B4.4, T1 to T6.4, U7, V1 in Studio | `ui/src/hardware.rs`, `ui/src/hardware/` | [Overview](DESIGN.md#overview) |
| S4 | Themes, materials, and grain | All screens | `ui/src/theme.rs`, `ui/src/grain.rs`, `ui/src/mixer/material.rs`, `ui/src/master/enclosure.rs` | [Themes](design/themes.md), [Colors](design/colors.md), [Typography](design/typography.md), [Elevation and shapes](design/elevation-and-shapes.md) |
| S5 | Effect bays and response scopes | T3, B4.2 | `ui/src/effects_rack.rs` | [Effect Studio](design/components-tools.md#effect-studio) |
| S6 | Brand mark and rail icons (prepared PNGs) | M1, M2, M3, B4.1 to B4.4 | `assets/` | [Visual assets](DEVELOPMENT.md#visual-assets) |

## Outside the inventory

These surfaces are not in the scope of a design pass:

- The native file and folder pickers of Windows: Open, Save as, Import,
  Export, library folders, and Resolve manually.
- The title bar and the taskbar of the operating system. The window icon has
  its own [asset steps](../assets/app/README.md).
- The album covers of Album Review. They are review content.

## Keep this page current

When you add, remove, or rename a screen, a tab, or a popup, update this page
and its screen page in the same change. These code sites list the windows:

- The calls of `dialog::window`, `dialog::tool`, and `dialog::modal` list
  every window that uses the shared shell.
- `help::Topic` in `ui/src/help/topics.rs` lists the Help pages.
- `PedalKind::ALL` in `src/master/knobs.rs` lists the Mastering pedals.
- `fx::Module` in `src/fx.rs` lists the FX effects.
- The `-Views` set of `tools/verify-ui.ps1` lists the capture views.
