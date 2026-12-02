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
     (`src/analysis/beat.rs`). `BeatClock::from_ticks` takes a fractional
     tick, so the phases move smoothly between ticks.
   - The band features of each block of 256 frames, stamped with the ring
     frame that ends the block. The worker keeps one second of them in a
     shared `FeatureTimeline`.
   - Clip envelopes (`src/analysis/clip_envelope.rs`), which `src/ui/waveform.rs`
     also draws.
3. `src/application/visualizer.rs` exposes the `Session` methods that open and
   close the worker, and read `VisualizerSnapshot`, `LiveBeatClock`,
   `LiveTrackPeaks`, and `SampleTrackMap`. `src/application/settings.rs` writes
   `VisualizerOptions`. The frontend never reads audio or ring state directly.

When the window closes, the worker stops and the session parks its analysis. A
window that opens again continues from it. A new run resets the accumulation
if Reset on Play is on. A seek during playback does not.

## Synchronization with the sound

The Visualizer shows the sound that the listener hears when the frame is on
the screen, not the sound that the analysis read last:

1. Each audio callback stamps the `Flight` with the time and the count of
   device frames that it wrote (a seqlock `DeviceStamp`). The latency is the
   requested queue, or two callback periods for the system default, plus one
   callback period.
2. `DeviceTime::heard_offset(now, lead, rate)` gives the device frame that
   plays at `now + lead`, relative to the last stamp. The time since the
   stamp counts at most one and a half callback periods, so a stalled stream
   does not run ahead.
3. `LiveBeatClock::heard(lead)` converts the offset to song frames for the
   `PlaybackCursor` and to ring frames for the `FeatureTimeline`. It retries
   if a callback writes between its two reads. It returns a `HeardMoment`:
   the smooth `BeatClock` and the band features at that frame. Without a
   device stamp, it falls back to the cursor position.
4. The lead is the display delay: one 60 Hz refresh plus half a frame
   interval (`display_lead`).

The stamp, the offsets, the timeline, and the clock are tested without an
audio device.

## Frame pacing

`frame_interval` is 1/30 or 1/60 s from the Frame rate option. Reduced Meter
display rate holds the window at 30 FPS at most. `next_frame_due` keeps a
fixed cadence: a frame that is a little early or late keeps the phase, a
frame for input between two due frames keeps the due one, and a frame that is
more than one interval late starts the cadence again. An idle Party or Sample
stage draws at 30 FPS at most. A stopped Analyzer draws four times a second.

## Picture pipeline

Each Party and Sample frame goes through these passes:

1. **Scene**: the preset's `scene()` draws into the ping-pong `RGBA16F`
   feedback textures, which have mipmaps. Half floats let the trails fall to
   true black, where 8 bits would keep a stuck glow. The shader reads the
   last frame sharp or blurred through its mip levels. The feedback is time
   based: `u_frame_scale` is the frame length in 60 FPS frames, and
   `keep(x)` raises each per-frame keep factor to that power. So the trails
   last the same time at 30 and 60 FPS. A NaN or an infinite value is
   written as black, so it cannot stay in the feedback.
2. **Shutter** (Shutter motion blur): four sub-frames, evenly spread over
   half the frame time, add into the feedback texture with a constant blend
   weight of 1/4. The sub-frames move the shader clock, the beat phase, and
   the beat index, not the audio.
3. **Comp**: the preset's `comp()` grades the new feedback frame into an
   `RGBA8` display texture: bloom from the mip levels, a filmic tone curve,
   and a vignette. The comp is never fed back, so its glow does not build up.
4. **Compose**: a curl field and the brightness gradients of both pictures warp
   the images during a preset change. The morph lasts four bars on auto-advance
   or 3.2 seconds on a manual switch. If another switch interrupts the morph,
   it starts from the picture already on screen. With Frame blending, half of
   the previous composed frame stays at 60 FPS. The share follows frame time.
5. **Present**: with Film grain, a monochrome Gaussian grain (Box-Muller,
   sigma 0.05 at full Grain opacity). It is strongest in the midtones and
   zero on black. Its cell follows the height of the window and its seed
   changes each frame.

No pass lights the whole screen at once. The kick moves the pictures and the
slow band energy sets their brightness. Each preset is one GLSL body with a
`scene()` and a `comp()`, compiled twice with a different `main()`.

The Analyzer gets none of these passes. Uniform locations are cached when a
program links.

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
- **Party** (`src/ui/visualizer/party.rs`, `src/ui/visualizer/shaders.rs`,
  `src/ui/visualizer/winter_shaders.rs`): renders 10 original `#version 330
  core` presets through `egui_glow::CallbackFn`, with the passes above, a
  `64x1` spectrum texture, the bundled `1024x1024` tribal mask texture
  (`u_mask`), runtime PNG backdrops and RGBA semantic masks from
  `assets/visualizer/` (`u_backdrop`, `u_scene_mask`). Each winter preset loads
  its pair on first use. If a pair cannot load, the stage shows the error and
  the other presets remain available.
- **Drivers** (`src/ui/visualizer/drivers.rs`): the band values that the
  shaders get, and the energy that sets the speed of the shader clock.
- **FPS counter** (`src/ui/visualizer/fps.rs`): counts the frames of the last
  second and shows the rate in the chosen corner, in every mode. The number
  changes twice a second.
- **Keys** (`src/ui/visualizer/keys.rs`): each key acts once for each press,
  without modifiers. An open list keeps all keys.
- **Placement** (`src/ui/visualizer/placement.rs`): writes the window place to
  the options when the window stops moving. It restores the place only if a
  monitor shows the title bar.

When the window closes or switches to Analyzer mode, `MixJamApp` schedules a
cleanup callback on `ViewportId::ROOT` (and `MixJamApp::on_exit`) to release
all FBOs, textures, programs, and VAOs on the shared OpenGL context.
