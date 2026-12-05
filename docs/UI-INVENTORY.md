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
- [Main window](#main-window)
- [Inspector](#inspector)
- [Lower panel](#lower-panel)
- [Sound tool windows](#sound-tool-windows)
- [Mixing windows](#mixing-windows)
- [Options and Sample libraries](#options-and-sample-libraries)
- [Album Review](#album-review)
- [Help](#help)
- [Notices](#notices)
- [Blocking dialogs](#blocking-dialogs)
- [Popups and menus](#popups-and-menus)
- [Visualizer](#visualizer)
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
| [M1](#m1-top-bar) | Top bar | Region |
| [M2](#m2-tool-rail) | Tool rail | Region |
| [M3](#m3-status-bar) | Status bar | Region |
| [M4](#m4-sounds-panel) | Sounds panel | Region |
| [M5](#m5-song-overview) | Song overview | Region |
| [M6](#m6-score-toolbar) | Score toolbar | Region |
| [M7](#m7-ruler-and-sections) | Ruler and sections | Region |
| [M8](#m8-lane-headers) | Lane headers | Region |
| [M9](#m9-lanes-and-clips) | Lanes and clips | Region |
| [M10](#m10-automation-lanes) | Automation lanes | Region |
| [M11.1](#inspector) | Inspector: Song page | Region page |
| [M11.2](#inspector) | Inspector: Track page | Region page |
| [M11.3](#inspector) | Inspector: Clip page | Region page |
| [M11.4](#inspector) | Inspector: Several clips page | Region page |
| [B0](#b0-panel-frame-and-top-row) | Lower panel frame and top row | Region |
| [B1](#b1-mixer) | Mixer | Board |
| [B2](#b2-mastering) | Mastering | Board |
| [B3](#b3-fx-returns) | FX returns | Board |
| [B4.1](#b41-step-synth-notes) | Step synth: Notes | Board view |
| [B4.2](#b42-step-synth-effects) | Step synth: Effects | Board view |
| [T1](#t1-sample-editor) | Sample editor | Tool window |
| [T2](#t2-time-stretcher) | Time Stretcher | Tool window |
| [T3](#t3-effect-studio) | Effect Studio | Tool window |
| [T4](#t4-track-n-eq) | Track N EQ | Tool window |
| [T5.1-T5.13](#t5-mastering-deep-edit) | Mastering deep edit: one per pedal | Tool window tab |
| [T6.1-T6.4](#t6-fx-deep-edit) | FX deep edit: one per effect | Tool window tab |
| [U1.1](#u11-options-audio) | Options: Audio | Utility window tab |
| [U1.2](#u12-options-workspace) | Options: Workspace | Utility window tab |
| [U1.3](#u13-options-files) | Options: Files | Utility window tab |
| [U1.4](#u14-options-visualizer) | Options: Visualizer | Utility window tab |
| [U2](#u2-sample-libraries) | Sample libraries | Utility window |
| [U3.1](#u31-album-review-grid) | Album Review: grid | Utility window view |
| [U3.2](#u32-album-review-album-page) | Album Review: album page | Utility window view |
| [U4.1-U4.14](#u4-help) | Help: one per page | Utility window tab |
| [U5.1-U5.6](#u5-tool-help) | Tool Help: one per tool | Utility window |
| [U6](#u6-import-details) | Import details | Utility window |
| [U7](#u7-recorded-take) | Recorded take | Utility window |
| [D1](#d1-command-list) | Command list | Blocking dialog |
| [D2](#d2-save-your-changes) | Save your changes? | Blocking dialog |
| [D3](#d3-discard-changes) | Discard changes? | Blocking dialog |
| [D4](#d4-sample-conflicts) | Sample conflicts | Blocking dialog |
| [D5](#d5-import-sound) | Import sound | Blocking dialog |
| [D6](#d6-choose-path) | Choose path | Blocking dialog |
| [D7](#d7-recent-files) | Recent files | Blocking dialog |
| [P1](#p1-clip-menu) | Clip menu | Popup |
| [P2](#p2-section-menu-and-rename-field) | Section menu and rename field | Popup |
| [P3](#p3-automation-menu) | Automation menu | Popup |
| [P4](#p4-message-history) | Message history | Popup |
| [P5](#p5-fade-curve-menu) | Fade curve menu | Popup |
| [P6](#p6-mastering-preset-list) | Mastering preset list | Popup |
| [V1.1](#v11-analyzer) | Visualizer: Analyzer | OS window tab |
| [V1.2](#v12-sample) | Visualizer: Sample | OS window tab |
| [V1.3](#v13-party) | Visualizer: Party | OS window tab |

## Main window

The main window regions are flat in all themes, except the transport. See
[Layout](design/layout.md) for their order, sizes, and margins.

### M1: Top bar

- **Opens**: always shows.
- **Palette**: workspace roles.
- **Holds**: the brand mark, the song name with its unsaved mark and length,
  the transport keys, the recording track beside Record, the position
  readout, the tempo, Undo, Redo, and Help.
- **Edge**: the Help window (U4) that Help opens.
- **Code**: `src/ui/view/header.rs`.
- **Spec**: [Top bar](design/components-score.md#top-bar),
  [Actions and transport](design/components-shell.md#actions-and-transport),
  [guide](user-guide/interface.md#top-bar-and-score-toolbar).
- **Captures**: `arrangement`, `transport-focus`.

### M2: Tool rail

- **Opens**: always shows. Maximise (F) hides it.
- **Palette**: workspace roles.
- **Holds**: the six groups File, Clips, Mix, Sound, Library, and View, the
  tool icons and names, the group headings or lines, and the double chevron
  that shrinks the rail to icons.
- **Edge**: the windows and boards that the tools open. The icons are
  prepared PNGs (see [Visual assets](DEVELOPMENT.md#visual-assets)).
- **Code**: `src/ui/view/rail.rs`, and the `RAIL` groups in
  `src/ui/commands.rs`.
- **Spec**: [Tool rail](design/components-shell.md#tool-rail),
  [guide](user-guide/interface.md#tool-rail-and-lower-panel).
- **Captures**: `arrangement`, `rail-icons`.

### M3: Status bar

- **Opens**: always shows.
- **Palette**: workspace roles.
- **Holds**: Recent files (the clock with an arrow), Options (the gear), All
  commands (the magnifier), the status text with its clock mark and error
  count, the Sample conflicts and Import details notices, the panel switches
  (Tools, Boards, Sounds, Inspector, Overview), and the version link.
- **Edge**: the message history (P4), Options (U1), the command list (D1),
  and Recent files (D7).
- **Code**: `src/ui/view/status_bar.rs`.
- **Spec**: [Status bar](design/components-commands-and-status.md#status-bar),
  [layout](design/layout.md#status-bar).
- **Captures**: all views. Use `arrangement`.

### M4: Sounds panel

- **Opens**: the SOUNDS bar below the score, or the Sounds switch.
- **Palette**: workspace roles.
- **Holds**: the search, the library and category filters, the sort and its
  direction arrow, the category chips, and the columns of sound tiles. Each
  tile has the name, the category, the length, and the waveform. It also holds
  the height divider, the empty states (Open sample libraries, Clear filters),
  the sound tooltip, and the folded 28-point bar.
- **Edge**: the Sample libraries window (U2). A sound that you drag onto the
  score belongs to M9 when it drops.
- **Code**: `src/ui/sounds.rs`, `src/ui/palette.rs`.
- **Spec**: [Sounds panel](design/components-shell.md#sounds-panel),
  [Library loading](design/components-shell.md#library-loading),
  [guide](user-guide/interface.md#sounds-panel).
- **Captures**: `sounds-panel`, `sample-details`, `first-run`.

### M5: Song overview

- **Opens**: shows by default. The Overview switch folds it.
- **Palette**: workspace roles.
- **Holds**: the section bands, one line for each clip in its category
  color, the loop, the playhead, the frame of the visible part, the fold
  button, and the folded SONG OVERVIEW bar.
- **Edge**: the sections are edited on the ruler (M7).
- **Code**: `src/ui/overview.rs`.
- **Spec**: [Song overview](design/components-score.md#song-overview),
  [guide](user-guide/interface.md#song-overview).
- **Captures**: `arrangement`, `sections`, `overview-folded`.

### M6: Score toolbar

- **Opens**: always shows.
- **Palette**: workspace roles.
- **Holds**: the Automation selector, Follow, Sections, Zoom, and Maximise.
- **Edge**: the list of the Automation selector (P3).
- **Code**: `src/ui/view/score_toolbar.rs`.
- **Spec**: [Score toolbar and Maximise](design/components-score-toolbar.md),
  [guide](user-guide/interface.md#top-bar-and-score-toolbar).
- **Captures**: `arrangement`, `follow`, `maximised`.

### M7: Ruler and sections

- **Opens**: always shows.
- **Palette**: workspace roles.
- **Holds**: the 26-point bar ruler, the loop range that you drag on it, and
  the section bookmarks with their names.
- **Edge**: the section menu and the rename field (P2).
- **Code**: `src/ui/view/timeline.rs` (the ruler), `src/ui/view/sections.rs`.
- **Spec**: [Arrangement](design/layout.md#arrangement),
  [guide](user-guide/arrange.md#sections).
- **Captures**: `sections`, `arrangement`.

### M8: Lane headers

- **Opens**: always shows.
- **Palette**: workspace roles.
- **Holds**: the add-track row, and for each lane the track number (it arms
  recording), the lane name (it opens the Inspector track page), Mute, Solo,
  the pan knob, and the dimmed state of a silent track.
- **Edge**: the Inspector track page (M11.2).
- **Code**: `src/ui/view/track_headers.rs`, `src/ui/lanes.rs`.
- **Spec**: [Arrangement](design/layout.md#arrangement),
  [Lane keys](design/components-clips.md#lane-keys),
  [guide](user-guide/arrange.md#lane-headers).
- **Captures**: `arrangement`, `sparse`, `track64`.

### M9: Lanes and clips

- **Opens**: always shows.
- **Palette**: workspace roles, and the category colors for the clips.
- **Holds**: the lane rows at 20, 30, or 40 points, the clips with their
  waveforms or Step synth notes, names, and `rev` marks, the fade and trim
  handles, the selection rectangle, the drag and drop marks, the drop hint
  for a new track, clips with missing audio, and the playhead.
- **Edge**: the clip menu (P1), the automation rows (M10), and the Inspector
  clip pages (M11.3, M11.4).
- **Code**: `src/ui/view/timeline.rs`, `src/ui/view/score_lanes.rs`,
  `src/ui/view/clip_paint.rs`, `src/ui/view/clip_edit.rs`, `src/ui/drag.rs`,
  `src/ui/selection.rs`, `src/ui/waveform.rs`.
- **Spec**: [Sounds and clips](design/components-clips.md),
  [guide](user-guide/arrange.md#place-and-edit-clips).
- **Captures**: `arrangement`, `sparse`, `track64`, `follow`, `missing`.

### M10: Automation lanes

- **Opens**: a lane in the Automation selector (P3).
- **Palette**: workspace roles.
- **Holds**: one automation row on each track, or the return lane of one FX
  bus, with its points and line.
- **Edge**: the clips above each row (M9).
- **Code**: `src/ui/view/lane_automation.rs`.
- **Spec**: [guide](user-guide/automation.md).
- **Captures**: `automation`.

## Inspector

The Inspector is the column at the right of the score. Its page follows the
selection. Each page is a separate screen.

- **Opens**: the Inspector switch, the chevron of its folded strip, or a
  click on a lane name.
- **Palette**: workspace roles.
- **Shared frame**: the 280-point column, its chevron, its scroll bar, and
  the folded 28-point strip.
- **Code**: `src/ui/inspector.rs`, `src/ui/inspector/clip/`,
  `src/ui/controls/clip_fields.rs`.
- **Spec**: [Inspector](design/components-score.md#inspector),
  [guide](user-guide/interface.md#inspector),
  [clip properties](user-guide/arrange.md#clip-properties).

| ID | Page | Holds | Captures |
| --- | --- | --- | --- |
| M11.1 | Song | Tempo, length, a clip count for each category, and the sections list | `inspector-song` |
| M11.2 | Track | EQ response curve (it opens T4) and the processing switches | `inspector-track` |
| M11.3 | Clip | Clip picture with fade handles, fades, gain, pitch, Reverse, start, length, trim start, and Locate the sound… for missing audio | `inspector-clip`, `clip-fades` |
| M11.4 | Several clips | Shared fades, gain, pitch, and Reverse, with dashes for mixed values | `inspector-clips` |

The clip fields also show in the clip menu (P1). A change in
`clip_fields.rs` changes both.

## Lower panel

The lower panel shows one board at a time. Each board is a separate screen.
The Mixer, Mastering, FX returns, and Step synth buttons of the rail choose
the board.

### B0: Panel frame and top row

- **Opens**: a board button in the rail, or the Boards switch.
- **Palette**: workspace roles.
- **Holds**: the top divider with its grip, and the 28-point top row. The row
  has the board name, a separator, and the board controls:
  - Mixer: Export tracks….
  - Mastering: the preset selector, Bypass all, the board state, and
    Mastering help.
  - FX returns: Clear all FX tails.
  - Step synth: Notes, Effects, undo, redo, Import details, and Step synth
    help.
- **Edge**: the board bodies (B1 to B4.2) and the preset list (P6).
- **Code**: `src/ui/view/boards.rs`, `src/ui/room.rs`.
- **Spec**: [Lower panel](design/layout.md#lower-panel),
  [architecture](architecture/boards.md#the-lower-panel).
- **Captures**: `mixer`, `master`, `fx-board`, `step-synth`,
  `boards-folded`.

### B1: Mixer

- **Opens**: Mixer in the rail.
- **Palette**: the Mixer tokens (see [Colors](design/colors.md#mixer)).
- **Holds**: the track strips (header display, gain fader, pan, four sends,
  EQ, Mute, Solo, polarity, L, R, and the status line), the FX return strips
  with Edit, the Master strip (true-peak meter, peak readout, OVER lamp, and
  Bypass), and the horizontal scroll bar.
- **Edge**: Track N EQ (T4), FX deep edit (T6), and Export tracks… in the top
  row (B0).
- **Code**: `src/ui/mixer.rs`, `src/ui/mixer/`.
- **Spec**: [Mixer](design/components-boards.md#mixer),
  [guide](user-guide/mixing.md#mixer).
- **Captures**: `mixer`, `mixer-dense`, `mixer-empty`, `mixer-states`.

### B2: Mastering

- **Opens**: Mastering in the rail.
- **Palette**: Indigo.
- **Holds**: the Input unit (Trim and VU meter), the row of pedal cards (13
  pedals, each with its motif, main dials, power, gain-reduction readout, and
  Edit), the Output unit (loudness, true peak, and OVER lamp), the
  signal-order chip strip, and the mark that the Limiter runs last.
- **Edge**: the preset selector and Bypass all (B0), the preset list (P6),
  Mastering deep edit (T5), and Mastering help (U5.4).
- **Code**: `src/ui/master.rs`, `src/ui/master/` except `deep_edit.rs`.
- **Spec**: [Mastering board](design/components-racks.md#mastering-board-and-deep-edit),
  [motifs](design/colors.md#mastering-board-and-fx-rack),
  [guide](user-guide/mixing.md#mastering).
- **Captures**: `master`, `master-active`, `master-reordered`, `master-end`,
  `master-metering`, `master-bypass`.

### B3: FX returns

- **Opens**: FX returns in the rail.
- **Palette**: Marine.
- **Holds**: four bus cards. Each card has a header (bus name, In, S, Lim,
  Edit), the effect and preset selectors, up to four main dials, the return
  meters, and Clear tail. An empty bus shows a key for each effect.
- **Edge**: Clear all FX tails (B0), FX deep edit (T6), the return strips of
  the Mixer (B1), and the return lanes (M10).
- **Code**: `src/ui/fx.rs`, `src/ui/fx/faces.rs`, `src/ui/fx/unit.rs`.
- **Spec**: [FX returns board](design/components-racks.md#fx-returns-board-and-deep-edit),
  [guide](user-guide/fx-returns.md).
- **Captures**: `fx-board`.

### B4.1: Step synth: Notes

- **Opens**: Step synth in the rail. Notes in the top row comes back from
  Effects.
- **Palette**: Olive.
- **Holds**: the settings column with Source, Pattern, Tempo, and Voice, the
  bar strip, the pitch grid, the note lanes, and the play strip. The Source
  mode keys change the Source section. Sample mode shows the source name,
  Palette sound, Source file…, Start, Find start, and Loop source. Synth mode
  shows Saw, Sq, Tri, Octave, Sub, and the pitch readout. Check both modes.
- **Edge**: the top row (B0), the board hint in the status bar (M3), and
  Import details (U6).
- **Code**: `src/ui/step_synth.rs`, `src/ui/step_synth/`.
- **Spec**: [Step synth](design/components-step-synth.md),
  [grid, tempo, and actions](design/components-step-synth-controls.md),
  [guide](user-guide/tools-and-files.md#step-synth).
- **Captures**: `step-synth`, `missing-step-synth`.

### B4.2: Step synth: Effects

- **Opens**: Effects in the top row of the Step synth board.
- **Palette**: Olive.
- **Holds**: the six effect bays (Filter, Modulation, Echo, Robotize, Reverb,
  Distortion / output), the Filter Curve and Drive Curve scopes, and the
  play strip beside Listen.
- **Edge**: the settings column, which stays as in B4.1. The bays are shared
  with Effect Studio (T3), so a change in `src/ui/effects_rack.rs` changes
  both screens.
- **Code**: `src/ui/effects_rack.rs`, `src/ui/step_synth/`.
- **Spec**: [Effect Studio](design/components-tools.md#effect-studio),
  [guide](user-guide/tools-and-files.md#step-synth).
- **Captures**: `step-synth-effects`.

## Sound tool windows

These floating windows make a new sample. They use the shared window shell
(S1). Sample editor and Time Stretcher use the Studio hardware style.

### T1: Sample editor

- **Opens**: Edit in the Sound group of the rail.
- **Palette**: Granite.
- **Holds**: the Source sound picker with its search, the Trim range bay
  (duration and sample rate, the waveform trim editor, and the Start time and
  End time fields), the Pitch & speed bay with its slider and speed readout,
  Listen edit, Save edited sound, and the feedback footer.
- **Edge**: Sample editor help (U5.6), Import details (U6), and the native
  save picker.
- **Code**: `src/ui/sample_editor.rs`. Its actions are in `src/ui/tools.rs`.
- **Spec**: [Sample Editor](design/components-tools.md#sample-editor),
  [guide](user-guide/tools-and-files.md#sound-tools-and-recording).
- **Captures**: `edit`, `missing-edit`.

### T2: Time Stretcher

- **Opens**: Stretch in the Sound group of the rail.
- **Palette**: Marine.
- **Holds**: the Source sound picker with its search, the Original BPM bay
  with its number field and Use detected, the Target BPM bay with its stepped
  slider, the speed and length readout, the Saved lamp, Listen or Stop
  listening, Save, and the feedback.
- **Edge**: Time Stretcher help (U5.1), Import details (U6), and the native
  save picker.
- **Code**: `src/ui/stretch.rs`. Its actions are in `src/ui/tools.rs`.
- **Spec**: [Time Stretcher](design/components-tools.md#time-stretcher).
- **Captures**: `stretch`, `missing-stretch`.

### T3: Effect Studio

- **Opens**: Effects in the Sound group of the rail.
- **Palette**: Red.
- **Holds**: the source bar, the Effect preset selector, the tail modes
  Trim, Wrap, and Ring, the six effect bays with their scopes, Listen, Save
  sound, Reset, and the feedback.
- **Edge**: Effect Studio help (U5.2), Import details (U6), and the bays
  that it shares with B4.2.
- **Code**: `src/ui/effects.rs`, `src/ui/effects_rack.rs`.
- **Spec**: [Effect Studio](design/components-tools.md#effect-studio).
- **Captures**: `effects`, `effects-expanded`, `missing-effects`.

## Mixing windows

These floating windows edit one track, one pedal, or one bus in full.

### T4: Track N EQ

- **Opens**: EQ on a Mixer track strip, or the EQ curve on the Inspector
  track page. The title names the track, for example "Track 1 EQ".
- **Palette**: Utility.
- **Holds**: the header with the track selector, the state lamps, and the
  EQ reset; the scope row (EQ response, Drive transfer curve, compressor and
  ducker gain reduction); the EQ bay with its bands and cut slope; and the
  Drive, Compressor & Stereo, and Filter & Ducker sections.
- **Edge**: the Mixer strip (B1) and the Inspector track page (M11.2).
- **Code**: `src/ui/eq.rs`, `src/ui/eq/`.
- **Spec**: [Channel Strip window](design/components-boards.md#channel-strip-window),
  [guide](user-guide/mixer-processing.md).
- **Captures**: `mixer-eq`.

### T5: Mastering deep edit

The window shows one pedal at a time. Each pedal is a separate screen.

- **Opens**: Edit on a pedal card, a click on the Booster EQ mini-curve, or
  a double-click on a chip of the signal-order strip. Alt+Left and Alt+Right
  step between the pedals.
- **Palette**: Indigo. The window has a fixed size, without resize handles or
  scroll bars.
- **Shared frame**: the signal-order ribbon with a key for each pedal, the
  pedal power, move left and move right, Reset, Bypass all, the Master
  telemetry column with Clear OVER, and Help (`?`), which opens U5.4.
- **Edge**: the pedal card on the board (B2).
- **Code**: `src/ui/master/deep_edit.rs`. `PedalKind::knobs` in
  `src/master/knobs.rs` lists the dials of each pedal.
- **Spec**: [Mastering deep edit](design/components-racks.md#mastering-board-and-deep-edit),
  [guide](user-guide/mixing.md#mastering).

| ID | Pedal | Controls | Scope | Captures |
| --- | --- | --- | --- | --- |
| T5.1 | Booster EQ | Ten band sliders, 60 Hz to 12 kHz | EQ magnitude response | `master-deep-edit-eq` |
| T5.2 | Booster compressor | Drive, Speed, Gain, Key | None | None |
| T5.3 | Booster wide | Spread | None | None |
| T5.4 | Soft clip | Amount, Ceiling | Transfer curve | `master-deep-edit` |
| T5.5 | Tube | Drive, Mix | Transfer curve | None |
| T5.6 | Trim EQ | High pass, Mud, Harsh | EQ magnitude response | `master-deep-edit-trim` |
| T5.7 | Bus compressor | Threshold, Ratio, Attack, Release, SC HPF, Mix, Makeup, Key | Gain-reduction history | `master-deep-edit-comp` |
| T5.8 | Maximizer | Boost | Transfer curve | None |
| T5.9 | Lift EQ | Low, Air | EQ magnitude response | `master-deep-edit-lift` |
| T5.10 | Tape | Drive, Tape speed | Transfer curve | `master-deep-edit-tape` |
| T5.11 | Stereo imaging | Width, Mono below | M/S vectorscope and correlation bar | `master-deep-edit-imaging` |
| T5.12 | Multiband | Low, Mid, High, Key | Low, mid, and high gain reduction | `master-deep-edit-multiband` |
| T5.13 | Limiter | Gain, Ceiling, Key, Style (Transparent, Punchy, Modern) | Gain-reduction history | `master-deep-edit-limiter` |

### T6: FX deep edit

The window shows one bus at a time, with the tabs FX 1 to FX 4. The body
depends on the effect of the bus. Each effect is a separate screen.

- **Opens**: Edit on an FX returns card, or Edit on a Mixer return strip.
- **Palette**: Marine. The window has a fixed size, without resize handles or
  scroll bars.
- **Shared frame**: the bus tabs, the effect keys, the power (Active), Solo,
  and limiter switches, Reset, Clear tail, the return meters, the tail
  status, the folding ducker section, and Help (`?`), which opens U5.5.
- **Edge**: the bus card on the board (B3).
- **Code**: `src/ui/fx/deep_edit.rs`.
- **Spec**: [FX deep edit](design/components-racks.md#fx-returns-board-and-deep-edit),
  [guide](user-guide/fx-returns.md).

| ID | Effect | Body | Captures |
| --- | --- | --- | --- |
| T6.1 | Emberform Drive | Type, Drive, Level match, Asym, Low cut, High cut, Bits and Rate for Bitcrush | `fx-deep-edit` |
| T6.2 | Echoform Delay | Free and Sync times, Link L/R, the Tap & Decay scope, Mode keys, Smear, Resonance | `fx-deep-edit-delay` |
| T6.3 | Aetherform Reverb | Decay, Bass, Treble, the Decay & Space scope, Early, Shimmer | `fx-deep-edit-reverb` |
| T6.4 | Empty bus | A key for each effect | None |

## Options and Sample libraries

### U1: Options

Options has four pages. Each page is a separate screen.

- **Opens**: Ctrl+, or the gear in the status bar.
- **Palette**: Utility.
- **Shared frame**: the page selector with its change dots, the scrolling
  body, and the footer with Restore all defaults, the status, Apply, and
  Cancel.
- **Edge**: Discard changes? (D3) and Sample libraries (U2).
- **Code**: `src/ui/options.rs`, `src/ui/options/`.
- **Spec**: [Options](design/components-dialogs.md#options),
  [page spec](options-spec/pages.md), [guide](user-guide/options.md).

#### U1.1: Options: Audio

- **Holds**: the Playback quality section (Drive playback oversampling,
  Master playback oversampling, Sample playback quality, and their help
  lines), Playback buffer target with the Device details disclosure and Save
  audio capture, and the Monitoring section (Preview level, Mute previews,
  Meter display rate). The page also shows the transport-must-stop notice.
- **Captures**: `options-audio`, `options-unapplied`.

#### U1.2: Options: Workspace

- **Holds**: Theme, Lane height, Follow playhead on startup, Show section
  bookmarks, Starting module, and Show tooltips.
- **Captures**: `options-workspace`.

#### U1.3: Options: Files

- **Holds**: Song dialog folder (Last used or Fixed folder), the fixed
  folder field and picker, and the Sample libraries section that opens U2.
- **Captures**: `options-files`.

#### U1.4: Options: Visualizer

- **Holds**: the Picture section (Frame rate, Film grain, Grain opacity,
  Shutter motion blur, Frame blending, FPS counter, FPS counter position),
  the Party and Sample section (Auto-advance and its bars), and the Analyzer
  section (Reset on Play).
- **Captures**: `options-visualizer`.

### U2: Sample libraries

- **Opens**: the Sample libraries section of Options: Files. It also opens by
  itself at startup when the library is empty.
- **Palette**: Utility.
- **Holds**: the folder list with Remove, Add library folder, Scan again, the
  scan progress and Cancel, Tempo for files without one, the Folder tempos
  and skipped-WAV reports, and the optional product providers. The window
  has no footer.
- **Edge**: the native folder picker.
- **Code**: `src/ui/libraries.rs`.
- **Spec**: [Files and Sample libraries](design/components-dialogs.md#files-and-sample-libraries),
  [guide](user-guide/libraries-and-options.md).
- **Captures**: `libraries`, `library-tempos`, `library-expanded`,
  `library-providers`, `first-run`.

## Album Review

### U3: Album Review

Album Review has two views. Each view is a separate screen.

- **Opens**: Review in the Library group of the rail.
- **Palette**: Utility.
- **Code**: `src/ui/album_review.rs`, `src/ui/album_review/`.
- **Spec**: [Album Review](design/components-tools.md#album-review),
  [guide](user-guide/tools-and-files.md#album-review).

#### U3.1: Album Review: grid

- **Holds**: the search, the sort, the "visible / total albums" count, the
  artist and genre filters with "+N more", the active filter chips, Clear
  filters, the album cards (cover or record placeholder, artist, title, year,
  track count), and the empty states.
- **Edge**: the cover images, which are review content.
- **Code**: `src/ui/album_review/grid.rs`.
- **Captures**: `album-review`, `album-review-filtered`,
  `album-review-missing`.

#### U3.2: Album Review: album page

- **Opens**: a card in the grid.
- **Holds**: the cover column, the title, the metadata grid, the listening
  links, the overview, the timeline chart with one row for each track, and
  the track list with energy labels.
- **Code**: `src/ui/album_review/page.rs`, `src/ui/album_review/chart.rs`.
- **Captures**: `album-review-page`.

## Help

### U4: Help

Help has one page for each topic. Each page is a separate screen.

- **Opens**: F1, or Help in the top bar.
- **Palette**: Utility.
- **Shared frame**: the topic list at the left (or above the page in a narrow
  window) and the scrolling page.
- **Code**: `src/ui/help.rs`, `src/ui/help/`, and the window in
  `src/ui/modals.rs`.
- **Spec**: [Empty states and feedback](design/components-dialogs.md#empty-states-and-feedback),
  [guide](user-guide/interface.md#top-bar-and-score-toolbar).
- **Captures**: `help` shows U4.1 only.

A page uses facts, numbered steps, terms, and key caps under its headings.
Most pages start with a short text before the first heading.

| ID | Page | Headings |
| --- | --- | --- |
| U4.1 | Shortcuts | Song, Playback, Clips, By keyboard, View. Each line is an action with its key caps in a column |
| U4.2 | Arrange | Place sounds, Edit clips, Playback and loop, Sections, Boards and view |
| U4.3 | Automation | A list of the lanes, then Points, Return lanes |
| U4.4 | Recording | No headings: numbered steps, then facts about the take |
| U4.5 | Mixer | Level and pan, Outputs, Mute, and Solo, Channel window, Sends and export |
| U4.6 | Mastering | Presets, Input and Output, Pedals, Order, Bypass and songs, Knobs, Mastering deep edit |
| U4.7 | FX returns | Emberform Drive, Echoform Delay, Aetherform Reverb, FX deep edit controls |
| U4.8 | Workspace | Inspector, Panels, Files |
| U4.9 | Time Stretcher | Controls |
| U4.10 | Effect Studio | Knobs |
| U4.11 | Step synth | Source, Listen and save, Grid, Notes, Pattern, Undo, Keyboard, Synth mode and envelopes |
| U4.12 | Sample editor | Controls |
| U4.13 | Album Review | Find an album, Album page, Covers and files |
| U4.14 | Visualizer | Modes, Keys, Analyzer, Sample and Party |

### U5: Tool Help

A tool or a board opens only its own Help page, beside it, in its own
palette. Each one is a separate window and a separate screen. Its text is the
same as the matching U4 page.

- **Opens**: the Help button (`?`) of the tool or board.
- **Shared frame**: one page, 480 points wide, placed beside the tool or
  above the lower panel.
- **Code**: `src/ui/help/page.rs`, `src/ui/help/topics.rs` (palette and
  placement), and the windows in `src/ui/modals.rs`.
- **Captures**: None.

| ID | Window | Opened from | Palette | Text |
| --- | --- | --- | --- | --- |
| U5.1 | Time Stretcher help | T2 | Marine | U4.9 |
| U5.2 | Effect Studio help | T3 | Red | U4.10 |
| U5.3 | Step synth help | B0 (Step synth) | Olive | U4.11 |
| U5.4 | Mastering help | B0 (Mastering), T5 | Indigo | U4.6 |
| U5.5 | FX returns help | T6 | Marine | U4.7 |
| U5.6 | Sample editor help | T1 | Granite | U4.12 |

## Notices

### U6: Import details

- **Opens**: Import details in a tool or board with missing audio, or the
  Import details notice in the status bar.
- **Palette**: Utility.
- **Holds**: the compatibility notices, the Saved MixJam source controls and
  Saved settings disclosures, the missing sounds with Resolve manually, and
  the saved source metadata as text that you can select.
- **Edge**: the native file picker of Resolve manually.
- **Code**: `src/ui/tools.rs`.
- **Spec**: [Empty states and feedback](design/components-dialogs.md#empty-states-and-feedback),
  [guide](user-guide/importing.md).
- **Captures**: `import-details`, `missing-details`.

### U7: Recorded take

- **Opens**: the end of a recording.
- **Palette**: Utility.
- **Holds**: the take message, Save take, and Discard take. Discard take
  changes the same window to Confirm discard and Keep take. Check both
  states.
- **Edge**: the native save picker.
- **Code**: `src/ui/tools.rs`.
- **Spec**: [Utility windows and blocking dialogs](design/components-dialogs.md#utility-windows-and-blocking-dialogs),
  [guide](user-guide/tools-and-files.md#recording).
- **Captures**: `recorded-take`.

## Blocking dialogs

A blocking dialog stops input to the window behind it. D2 to D7 use the
shared shell (S1). D1 has its own frame.

### D1: Command list

- **Opens**: Ctrl+K, or the magnifier in the status bar.
- **Palette**: workspace roles, over a dimmed window.
- **Holds**: the search field with its hint, the grouped rows (on dot, name,
  description, shortcut), the current-row bar, and the "Nothing matches"
  message.
- **Code**: `src/ui/commands.rs`.
- **Spec**: [Command list](design/components-commands-and-status.md#command-list),
  [guide](user-guide/interface.md#command-list).
- **Captures**: `command-list`.

### D2: Save your changes?

- **Opens**: New, Open, a recent song, a dropped song file, or a close of the
  application while the song has unsaved changes.
- **Palette**: Utility.
- **Holds**: the message, Save changes, Discard changes, and Cancel.
- **Code**: `src/ui/modals.rs`, `src/ui/actions.rs`.
- **Spec**: [Utility windows and blocking dialogs](design/components-dialogs.md#utility-windows-and-blocking-dialogs).
- **Captures**: `unsaved`.

### D3: Discard changes?

- **Opens**: Escape, close, or Cancel in Options while changes wait.
- **Palette**: Utility.
- **Holds**: Apply changes (disabled with its reason when a value blocks
  Apply), the Danger button Discard changes, and Keep editing.
- **Code**: `src/ui/options.rs`.
- **Spec**: [Options](design/components-dialogs.md#options).
- **Captures**: `options-discard`.

### D4: Sample conflicts

- **Opens**: by itself when an opened song has unconfirmed duplicate sample
  matches, or Sample conflicts in the status bar.
- **Palette**: Utility.
- **Holds**: each conflict with its candidate paths, the play and choose
  buttons, Keep choices, and the error line.
- **Code**: `src/ui/modals.rs`.
- **Spec**: [guide](user-guide/importing.md#sample-conflicts).
- **Captures**: `sample-conflicts`.

### D5: Import sound

- **Opens**: Import in the rail, after you choose a WAV file.
- **Palette**: Utility.
- **Holds**: the file name, Source BPM with its help line, Import into Wave,
  and Cancel.
- **Code**: `src/ui/tools.rs`.
- **Spec**: [guide](user-guide/tools-and-files.md#sound-tools-and-recording).
- **Captures**: `import`.

### D6: Choose path

- **Opens**: a file request while an agent drives the application. It takes
  the place of the native file picker.
- **Palette**: Utility.
- **Holds**: the request title, the instructions, the suggested name, the
  path field, Confirm path, and Cancel.
- **Code**: `src/ui/paths.rs`.
- **Spec**: [Agent control](AGENT-CONTROL.md).
- **Captures**: None.

### D7: Recent files

- **Opens**: the clock with an arrow in the status bar, Ctrl+Shift+O, or the
  command list.
- **Palette**: Utility.
- **Holds**: one row for each of the last ten songs (file name over folder),
  the disabled "File not found" row, the empty message, Clear list, and
  Cancel.
- **Code**: `src/ui/recent_files.rs`.
- **Spec**: [Recent files list](design/components-commands-and-status.md#recent-files-list),
  [guide](user-guide/interface.md#recent-files).
- **Captures**: None.

## Popups and menus

A popup belongs to the screen that opens it, but it has its own content.
Give it a separate pass. The lists of plain combo boxes stay with their
parent screen: the Sounds sort and filters (M4), the source selector (T2),
the effect preset (T3), the effect and preset selectors (B3), the track
selector (T4), the album sort (U3.1), and the Visualizer presets (V1).

### P1: Clip menu

- **Opens**: a right-click on a clip, or Shift+F10.
- **Holds**: Resolve manually (missing audio only), Preview, Duplicate,
  Delete, and the clip property fields.
- **Code**: `src/ui/view/score_lanes.rs`, `src/ui/controls/clip_fields.rs`.
- **Captures**: None.

### P2: Section menu and rename field

- **Opens**: a right-click on the ruler.
- **Holds**: Rename section, Delete section, or Add section here, and the
  inline field that renames a section.
- **Code**: `src/ui/view/sections.rs`.
- **Captures**: None.

### P3: Automation menu

- **Opens**: the Automation selector in the score toolbar.
- **Holds**: the grouped list of the track automation lanes and the FX
  return lanes, with muted uppercase group headings.
- **Code**: `src/ui/view/score_toolbar.rs`.
- **Captures**: `automation-menu`.

### P4: Message history

- **Opens**: a click on the status text, or Enter when it has focus.
- **Holds**: the full current message, and up to eight messages with their
  age.
- **Code**: `src/ui/view/status_bar.rs`.
- **Captures**: None.

### P5: Fade curve menu

- **Opens**: a fade curve button in the Inspector clip page or the clip menu.
- **Holds**: the fade curve choices.
- **Code**: `src/ui/controls/clip_fields.rs`.
- **Captures**: None.

### P6: Mastering preset list

- **Opens**: the preset selector in the Mastering top row.
- **Holds**: Subtle, Revive, and Loud, a rule, then the genre presets. It
  shows 560 points of rows and scrolls.
- **Code**: `src/ui/master/board.rs`.
- **Captures**: None.

## Visualizer

### V1: Visualizer

The Visualizer is a separate operating-system window. It has three modes,
which toolbar tabs and the keys 1, 2, and 3 select. Each mode is a separate
screen.

- **Opens**: F9, or Visualizer in the View group of the rail.
- **Palette**: the active theme. In Studio, each mode's toolbar is hardware.
- **Shared frame**: the toolbar with the mode tabs, and fullscreen (F11 or a
  double-click), which hides the toolbar.
- **Code**: `src/ui/visualizer.rs`, `src/ui/visualizer/`.
- **Spec**: [Visualizer](design/components-visualizer.md),
  [guide](user-guide/visualizer.md),
  [architecture](architecture/visualizer.md).
- **Captures**: None. `tools/verify-ui.ps1` captures only the main window.

#### V1.1: Analyzer

- **Holds**: the slim toolbar (Mid or Side, smoothing, tilt, Reset on Play),
  the plot (20 Hz to 20 kHz, dB grid, Live, Average, Max hold, Ref, and hover
  readout), and the MIX ADVICE panel with up to five hint cards. The panel
  moves below the plot in a narrow window.
- **Code**: `src/ui/visualizer/analyzer.rs`.

#### V1.2: Sample

- **Holds**: the Party stage and toolbar, plus floating sound labels with a
  two-letter category chip. The labels fade in and out with each track.
- **Code**: `src/ui/visualizer/sample.rs`, `src/ui/visualizer/party.rs`.

#### V1.3: Party

- **Holds**: the 31 visuals across Gate Travel, Winter, and Landscape realms,
  the grouped preset selector, Auto-advance (`Sections`, `8`, `16`, or `32`
  bars), and the optional FPS counter.
- **Code**: `src/ui/visualizer/party.rs`, `src/ui/visualizer/shaders.rs`,
  `src/ui/visualizer/gate_shaders.rs`, `src/ui/visualizer/winter_shaders.rs`,
  `src/ui/visualizer/realm_shaders.rs`, `src/ui/visualizer/drivers.rs`,
  `src/ui/visualizer/fps.rs`.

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
| Collapsed window | T1 to T6, U1 to U7, D2 to D7 | None |
| Unapplied Options changes | U1.1 to U1.3 | `options-unapplied` |
| Mastering board on bypass | B2, B1 Master strip | `master-bypass` |

The panel room rules are in
[Room for the panels](design/components-score.md#room-for-the-panels) and
`src/ui/room.rs`. The collapsed state is in [Windows](design/layout.md#windows).

## Shared parts

These parts are not screens. Many screens use them, so a change in one of
them changes all of those screens. Give a shared part its own pass, and then
capture all views.

| ID | Part | Used by | Code | Spec |
| --- | --- | --- | --- | --- |
| S1 | Window shell: header, collapse, resize, focus, modal names | T1 to T6, U1 to U7, D2 to D7 | `src/ui/dialog.rs` | [Windows](design/layout.md#windows), [shared shell](design/components-boards.md#shared-shell-and-controls) |
| S2 | Shared controls: buttons, header icons, rotaries, sliders, value fields, switches, footer status text | All screens | `src/ui/controls.rs`, `src/ui/controls/` | [shared controls](design/components-boards.md#shared-shell-and-controls) |
| S3 | Studio hardware painters: panels, knobs, keys, faders, lamps, displays | M1, B1 to B4.2, T1 to T6.4, U7, V1 in Studio | `src/ui/hardware.rs`, `src/ui/hardware/` | [Overview](DESIGN.md#overview) |
| S4 | Themes, materials, and grain | All screens | `src/ui/theme.rs`, `src/ui/grain.rs`, `src/ui/mixer/material.rs`, `src/ui/master/enclosure.rs` | [Themes](design/themes.md), [Colors](design/colors.md), [Typography](design/typography.md), [Elevation and shapes](design/elevation-and-shapes.md) |
| S5 | Effect bays and response scopes | T3, B4.2 | `src/ui/effects_rack.rs` | [Effect Studio](design/components-tools.md#effect-studio) |
| S6 | Brand mark and rail icons (prepared PNGs) | M1, M2, M3, B4.1, B4.2 | `assets/` | [Visual assets](DEVELOPMENT.md#visual-assets) |

## Outside the inventory

These surfaces are not in the scope of a design pass:

- The native file and folder pickers of Windows: Open, Save as, Import,
  Export, library folders, and Resolve manually.
- The title bar and the taskbar of the operating system. The window icon has
  its own [asset steps](../assets/app/README.md).
- The album covers of Album Review. They are review content.

## Keep this page current

When you add, remove, or rename a screen, a tab, or a popup, update this page
in the same change. These code sites list the windows:

- The calls of `dialog::window`, `dialog::tool`, and `dialog::modal` list
  every window that uses the shared shell.
- `help::Topic` in `src/ui/help/topics.rs` lists the Help pages.
- `PedalKind::ALL` in `src/master/knobs.rs` lists the Mastering pedals.
- `fx::Module` in `src/fx.rs` lists the FX effects.
- The `-Views` set of `tools/verify-ui.ps1` lists the capture views.
