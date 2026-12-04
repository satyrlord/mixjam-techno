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

## Offline video export

The agent's `export_video` request takes the project's tempo and section
bookmarks. A worker prepares the project mix or reads the supplied WAV, then
samples its band features at the requested frame rate. The root window runs
the Party renderer with a separate sequencer and offscreen framebuffer. It
passes the frames to `ffmpeg` for H.264 video and AAC audio. Export timing
comes from the frame index, so it is independent of playback and repaint rate.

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
4. **Compose**: joins the outgoing and the incoming picture, and lights the
   **Realm Gate** of each one. See [The edit](#the-edit) for the three
   passages. A radial blur follows the speed of the camera push, if Shutter
   motion blur is on. With Frame blending, half of the previous composed frame
   stays at 60 FPS. The share follows frame time.
5. **Present**: applies the song fade after frame blending, so the stored
   picture retains its brightness. With Film grain, it adds monochrome
   Gaussian grain (Box-Muller,
   sigma 0.05 at full Grain opacity). It is strongest in the midtones and
   zero on black. Its cell follows the height of the window and its seed
   changes each frame.

No pass lights the whole screen at once. The kick moves the pictures and the
slow band energy sets their brightness. Each preset is one GLSL body with a
`scene()` and a `comp()`, compiled twice with a different `main()`.

The Analyzer gets none of these passes. Uniform locations are cached when a
program links.

## The edit

`src/ui/visualizer/sequencer.rs` decides which preset shows, when it changes,
and where the camera stands. It has no GL calls, so its tests run without a
window.

Auto-advance tours the landscapes and the six gate-travel shaders that have a
vanishing point (`GATE_CYCLE`), in turn. In **Sections** mode, each new realm
opens on the next song section's downbeat. Sections shorter than six bars
morph directly to the next landscape. The final section holds its landscape to
the end. Songs without sections use the 16-bar cadence. At a
fixed bar cadence, a landscape holds for that cadence and a gate-travel shader
for half of it, with each swap midpoint on the half-cadence grid. The morph
lasts one bar, or half a bar at the 8-bar cadence or short sections.

The shader clock speed follows a smoothed blend of loudness and transient
activity (`flux` and `punch`) so sustained pads glide slowly and percussive
drops accelerate. Opening fade-ins, closing fade-outs, and explicit `Fade`
sections fade from or to black while mid-song quiet breaks stay visible.

Before the swap that leaves a landscape:

1. From the middle of the hold, the Realm Gate shimmers faintly on downbeats.
2. Three bars before the swap, the gate ignites on a downbeat.
3. Two bars before the swap, the camera starts one push into the gate. Its zoom
   grows evenly in its logarithm, until the opening fills most of the frame.

The compose pass then uses one of three passages:

- **Into the gate**: the gate-travel shader shows only inside the opening,
  which grows past the frame.
- **Out of the tunnel**: the reverse of **Into the gate**. The next landscape
  starts zoomed into its glowing Realm Gate, the gate-travel shader contracts
  back into that opening, and the camera reaches the full view two bars after
  the swap midpoint. The gate light fades over the next bar.
- **Morph**: all other pairs. A curl field, a radial swirl, and the brightness
  gradients of both pictures warp them into one another.

A visual picked by hand starts on the next beat and takes eight beats. While
playback is stopped, it takes 6 seconds. A pick during a switch starts a
1-second morph from the picture on screen.

On a landscape, `backdrop_uv` shows the camera. The camera drifts forward a
little after it arrives. During a push, the mask areas behind the gate come
closer more slowly than the gate. The gate-travel shaders take a color grade
that goes from the tint of the last realm to the tint of the next one.

`src/ui/visualizer/backdrop_loader.rs` decodes the backdrop PNGs of the next
landscape on its own thread, so the downbeat of the swap does not wait.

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
  `LiveTrackPeaks` and `SampleTrackMap` drive. `StageGate` tells the labels
  where the gate is: they move above or below it, and dim during a passage.
- **Party** (`src/ui/visualizer/party.rs`, `src/ui/visualizer/shaders.rs`,
  `src/ui/visualizer/gate_shaders.rs`, `src/ui/visualizer/winter_shaders.rs`,
  `src/ui/visualizer/realm_shaders.rs`): renders 31 `#version 330 core` presets
  through `egui_glow::CallbackFn`, with the passes above, a `64x1` spectrum
  texture, the bundled `1024x1024` tribal mask texture (`u_mask`), and runtime
  PNG backdrops and RGBA semantic masks from `assets/visualizer/` (`u_backdrop`,
  `u_scene_mask`). Presets compile lazily on first use, the next one before its
  swap. An LRU cache keeps at most four backdrop texture pairs on the GPU, and
  never drops one that is on screen or next. If a preset cannot compile or
  load, the stage shows the error and the other presets remain available.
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
