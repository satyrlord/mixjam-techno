# Visualizer

## Separation from the audio thread

The Visualizer lives across three layers, so live analysis and OpenGL rendering
never block the audio callback:

1. `src/audio/flight.rs` writes each mixed block into the preallocated `Ring`
   source buffer. `MasterControl` gives each playback run a number, and it
   holds the output peak of each track. A peak counts Mute, Solo, and the
   track fader, but not the master fader.
2. `src/analysis/` reads `Ring.source` through `Flight::copy_source` on a
   background thread (`src/analysis/worker.rs`) with the shared FFTs of
   `src/fft.rs`. It computes:
   - Live and long-term STFT spectra (`src/analysis/spectrum.rs`, `LIVE_FFT_SIZE`
     `4096` and `ACCUM_FFT_SIZE` `8192`) of the `Mid` or `Side` signal, with
     fractional octave smoothing (`1/3`, `1/6`, `1/12`) and display tilt (`0`,
     `+3`, `+4.5 dB/oct`).
   - Advice hints (`src/analysis/hints.rs`) for narrow resonances, spiky peaks,
     broad buildups, and tilt against the reference slope. The display tilt and
     the display smoothing do not change them.
   - Four frequency bands (`fast` and `slow`), transient `punch`, RMS `level`,
     flux, and a 64-bin log spectrum (`src/analysis/bands.rs`). They always come
     from the mid signal. The channel mode and Freeze do not change them.
   - A `BeatClock` from the song position and the section bookmarks
     (`src/analysis/beat.rs`).
   - Clip envelopes (`src/analysis/clip_envelope.rs`), which `src/ui/waveform.rs`
     also draws.
3. `src/application/visualizer.rs` exposes the `Session` methods that open and
   close the worker, and read `VisualizerSnapshot`, `LiveBeatClock`,
   `LiveTrackPeaks`, and `SampleTrackMap`. `src/application/settings.rs` writes
   `VisualizerOptions`. The frontend never reads audio or ring state directly.

When the window closes, the worker stops and the session parks its analysis. A
window that opens again continues from it. A new run resets the accumulation
if Reset on Play is on. A seek during playback does not.

## Separate OS window and GL resources

`src/ui/visualizer.rs` hosts a secondary deferred viewport
(`ctx.show_viewport_deferred`) titled `Visualizer`. The two windows share an
`Arc<Mutex<...>>` state, and each opening has a new `ViewportId`. The window
sends edits to the main window, which writes the options. A close, by any
route, and the exit of the application first write the edits that remain.

- **Analyzer** (`src/ui/visualizer/analyzer.rs`): plots the filled average, the
  live trace, the max hold trace, and the reference line. It also has a hover
  readout (`Hz`, note, `dB`) and the `MIX ADVICE` panel.
- **Sample** (`src/ui/visualizer/sample.rs`): shares the GL stage, presets, and
  controls of Party through `party::draw_backdrop_stage`. It adds labels that
  `LiveTrackPeaks` and `SampleTrackMap` drive.
- **Party** (`src/ui/visualizer/party.rs`, `src/ui/visualizer/shaders.rs`):
  renders 8 original `#version 330 core` fragment shaders through
  `egui_glow::CallbackFn`, with ping-pong `RGBA8` FBOs, a `64x1` spectrum
  texture, the bundled tribal mask texture (`u_mask`), and a crossfade at each
  bar-aligned auto-advance.
- **Flash limiter** (`src/ui/visualizer/flash.rs`): limits the values that light
  the full screen to three flashes in each second, before the shaders get them.
- **Keys** (`src/ui/visualizer/keys.rs`): each key acts once for each press,
  without modifiers. An open list keeps all keys.
- **Placement** (`src/ui/visualizer/placement.rs`): writes the window place to
  the options when the window stops moving. It restores the place only if a
  monitor shows the title bar.

When the window closes or switches to Analyzer mode, `MixJamApp` schedules a
cleanup callback on `ViewportId::ROOT` (and `MixJamApp::on_exit`) to release
all FBOs, textures, programs, and VAOs on the shared OpenGL context.
