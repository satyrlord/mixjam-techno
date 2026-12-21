# Safe frontend iteration

Put each frontend change in the module that owns it:

- Workspace layout: `ui/src/view/` and `ui/src/inspector/`.
- Mixer presentation: `ui/src/mixer/`.
- Track switch labels, accessible names, and hints for the Mixer and the
  arrangement: `ui/src/track_switch.rs`. The backend owns switch values.
- The type sizes: `theme::type_size`.
- The geometry and lifecycle of the tool shell: `ui/src/dialog.rs`.
- Shared control rendering, surfaces, and grain: `ui/src/controls/` and
  `ui/src/grain.rs`.
- Tool window bodies: `ui/src/stretch.rs`, `ui/src/effects.rs`,
  `ui/src/sample_editor.rs`, `ui/src/eq.rs` with `ui/src/eq/`,
  `ui/src/effects_rack.rs`, `ui/src/options/`, and `ui/src/album_review/`.
- Board bodies: `ui/src/mixer.rs`, `ui/src/master.rs` with `ui/src/master/`,
  `ui/src/fx.rs` with `ui/src/fx/`, and `ui/src/step_synth/`. The Step synth
  pattern edits are in `src/synth/edit.rs`, apart from the board.
- Tool action adapters: `ui/src/tools.rs`.
- Board action adapters: `ui/src/view/boards.rs`.
- File-dialog adapters: `ui/src/paths.rs`.

Use the same shell and controls for each in-app window and modal. Keep the
domain behavior in its caller.

A mixer widget draws in a `Look`. It uses `Look::Strip(scale)` on a Mixer strip
and `Look::Quiet` for FX bus mini-switches. Change how a control looks in one
place. Keep its name, keys, and hint consistent.

A mixer view edits a `TrackMix`, not a whole `Track`, and sends it as
`EditCommand::SetTrackMix`. Domain rules such as `TrackMix::silence` and
`Track::processing_on` are in the backend, so a view only shows them.

The backend also owns these rules. A view uses them and does not restate
them:

- Ranges and units: `TEMPO_RANGE`, `SOURCE_BPM`, `MAX_PITCH_CENTS`,
  `MAX_CLIP_GAIN` with the clip gain decibel functions, `TICKS_PER_BEAT`,
  `frames_per_tick_at`, `tick_seconds`, and `MIX_SAMPLE_RATE`.
- Sections: `Project::sections_with_new`, `sections_without`, and
  `sections_renamed` give the list for `EditCommand::SetSections`.
  `Project::song_span` is the whole-song loop.
- Lane groups: the Inspector and arrangement use the same `LaneGroup`
  operations to assign a track, detach it, or create a group. Open menus
  request the inferred role. Drawing closed menus needs no role scan.
- Clip edges: `Project::clip_room` is the space that a clip can grow into
  before it overlaps a neighbor. `SetClip` checks the same rule.
- Rows: `Project::occupied_tracks` gives the tracks that the views show.
- Automation: `Lane::snap` and `automation::snap_return` give the value grid.
  `automation::set_point` and `moved_point` keep one point for each tick, in
  order.
- Control ranges: `src/parameter.rs` owns the bounds, defaults, steps, and
  scaling of continuous controls. Mastering, FX, and channel controls use
  `KnobRange`. The FX range uses the same `logarithmic` field.
- FX presets: `FxBus::load_preset` and `FxBus::matching_preset`.
- FX monitoring and Deep Edit scopes: `Session::fx_meters`,
  `Session::fx_solo`, `Session::toggle_fx_solo`, `Session::fx_drive_curve`,
  `Session::fx_delay_taps`, and `Session::fx_reverb_profile`.
- Channel Strip scopes: `application::eq::sample_channel_eq_curve` and
  `application::drive::sample_drive_curve` give the curves.
  `Session::track_meters` gives the live compressor and ducker gain reduction.
- Duckers: `Ducker::set_key` stops a ducker from using its own track as its
  key.
- Mastering: `application::sample_saturation_curve` and
  `application::sample_master_eq_curve` give the static pedal curves,
  `Session::master_vectorscope` gives the live stereo vectorscope points, and
  `MasterChain::latency_ms` gives the export delay.

If a design needs new application behavior, add a typed operation in
`application.rs`. Do not expose a mutable project. Do not add a callback that
can change arbitrary application state.

## Checks

Run the commands in [Checks](../DEVELOPMENT.md#checks):

- The headless suite (`-p mixjam-techno -p legacy-format
  --no-default-features`) checks the backend without the frontend and
  without cover, update, or backdrop downloads.
- The full suite checks native pointer and keyboard input, selection,
  scrolling, and accessible actions.

The source guard is the test
`frontend_source_can_only_reach_the_application_boundary` in
`ui/src/boundary_tests.rs`. It reads each non-test file under `ui/src/`,
which covers `ui/src/main.rs` and any new frontend file. Only `ui/src/main.rs`
can use `application::workspace` for the
[startup and headless operations](startup-and-data.md#composition-root).
The guard rejects these items:

- Frontend imports and inline paths that name an implementation module, also
  in `ui/src/capture.rs`, and any alias of the backend crate.
- `application::workspace` outside `ui/src/main.rs`.
- Selected mutation and I/O patterns, such as spaced paths, `Path` queries,
  and grouped file-system imports. `ui/src/capture.rs` is exempt from this
  rule because it writes its own image. `ui/src/main.rs` can use
  `serde_json::json!` to print command results.

The test `the_backend_package_has_no_gui_dependency` checks that the backend
manifest names no GUI crate. Private session state and read-only accessors
enforce state ownership at compile time. The package split enforces the
dependency direction: the backend cannot name the frontend.

PowerShell removes a bare `--` from positional script arguments. For each
command that gives arguments after `--`, use the `-CargoArguments` form.

After asset or source changes, run the raster asset check in
[Visual assets](../DEVELOPMENT.md#visual-assets).

## Test layers

Write each test at the lowest layer that can show the behavior:

1. Pure logic: a layout function or a domain rule, with no `egui::Ui`, such as
   `TrackMix::silence`.
2. Component: one widget or row on a bare `egui::Context`, from plain values,
   with no app and no session, such as `sounds::sound_row` in `sounds_tests`.
3. Session contract: a typed command on a headless `Session`, in
   `src/application/boundary_tests/`.
4. Window: the full app in `ui/src/tests/`, for input, focus, and layout that
   need the whole window.

In tests, query a painted frame through `ui/src/tests/screen.rs`, not through
its shapes: `screen(&output).text("Muted").color()`,
`screen(&output).within(row).shows("35")`, and
`screen(&output).node("Track 1 EQ").toggled()`. `Text::color` gives the
color that the code asks for.

## Captures

To check the built window, use `tools/verify-ui.ps1` as
[UI verification](../development/verification.md#ui-verification) tells.
Native egui tests check control input and the accessibility semantics that the
controls emit. They do not replace a screen reader check of the built
executable.

## Fonts and titles

[Typography](../design/typography.md) and [Themes](../design/themes.md) own
these rules:

- The faces of each theme.
- The transliteration and uppercase rules for titles.
- The pinned heading line height.

The frontend formats titles. It does not change saved project names, paths, or
window IDs. The font check is in
[assets/fonts/README.md](../../assets/fonts/README.md).
