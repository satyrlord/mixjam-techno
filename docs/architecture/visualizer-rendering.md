# Visualizer rendering

How the [Visualizer](visualizer.md) builds its picture, applies an
edit, and owns its operating-system window and GL resources.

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
2. **Comp**: the preset's `comp()` grades the new feedback frame into an
   `RGBA8` display texture: bloom from the mip levels, a filmic tone curve,
   and a vignette. With zero grain, the pass adds one least significant bit
   of interleaved gradient noise before rounding to 8 bits. The comp is
   never fed back, so its glow does not build up.
3. **Compose**: joins the outgoing and the incoming picture, and lights the
   **Realm Gate** of each one. See [The edit](#the-edit) for the three
   passages. With Frame blending, half of the previous composed frame stays at
   60 FPS. The share follows frame time.
4. **Present**: applies the song fade after frame blending, so the stored
   picture retains its brightness. With Film grain, it adds monochrome
   Gaussian grain (Box-Muller, sigma 0.05 at full Grain opacity). It is
   strongest in the midtones and zero on black. Its cell follows the height
   of the window and its seed changes each frame. With zero grain, the pass
   dithers the song fade and keeps pure black unchanged.

No pass lights the whole screen at once. The kick moves the pictures and the
slow band energy sets their brightness. Each preset is one GLSL body with a
`scene()` and a `comp()`, compiled twice with a different `main()`.

The Analyzer gets none of these passes. Uniform locations are cached when a
program links.

## The edit

`ui/src/visualizer/sequencer.rs` and `ui/src/visualizer/sequencer/motion.rs`
decide which preset shows, when it changes, and where the camera stands. It has
no GL calls, so its tests run without a window.

Auto-advance tours the landscapes and the 17 gate-travel and 3D space
shaders (`GATE_CYCLE`), in turn. **Voyage** selects the landscapes for that
tour, switches to **Semantic** (`ui/src/visualizer/semantic.rs`), or switches
to **Abstract & 3D** to tour all 32 non-landscape shaders (`ABSTRACT_3D_CYCLE`)
through **Morph** transitions without photographs. Each abstract scene holds
for one section or one full cadence. If the saved starting scene is a
landscape, playback starts with an included abstract scene. With Semantic
timing, the director chooses the opening and subsequent shaders. Otherwise
the tour follows the abstract cycle. Export can enable matching separately.
The **Semantic** Voyage uses the [director](visualizer.md#semantic-director) and
`assets/visualizer/scene-tags.json` for opening and scheduled arrivals.
It chooses an included tunnel and a speed multiplier from energy and BPM.
The multiplier acts before smoothing and the travel speed limit.

**Semantic** timing lets the director select 8, 16, or 32 bars for each
landscape or abstract scene. Tunnels use half the outgoing landscape's
interval. Bookmarks still supply scene cues. They do not force a swap.
This timing works with any Voyage. With
**Each section** timing, each new landscape opens on the next song section's
downbeat. Sections shorter than six bars morph directly to the next landscape,
or hold the current landscape when it is the only one in the
tour. The final section holds its landscape to the end. Without sections,
**Each section** uses a 16-bar interval for all Voyages.
At a fixed bar cadence, a landscape holds for that
cadence and a gate-travel shader for half of it, with each swap midpoint on the
half-cadence grid. The morph lasts one bar, or half a bar at the 8-bar cadence
or short sections.

The clocks in `ui/src/visualizer/sequencer/clock.rs` drive animation and fades.
The shader clock speed follows a smoothed blend of loudness and transient
activity (`flux` and `punch`) so sustained pads glide slowly and percussive
drops accelerate. The tunnel shaders also use an integrated travel clock and
four separate ornament phases. The travel rate follows the mix of the four
frequency bands and its transient activity. Each ornament phase follows its
own band. Tunnel noise wraps around each turn so the two ends of the angle
range meet smoothly. Opening fade-ins, closing fade-outs, and explicit `Fade`
sections fade from or to black while mid-song quiet breaks stay visible.

Each landscape defines a gate center, size, corner radii and rotation. An
opening can follow a photographed doorway or form in open space. At ignition
the compose pass attenuates the photograph inside the opening so the gate
stays visible against bright water, snow and sky.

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

A scene picked by hand starts on the next beat and takes eight beats. While
playback is stopped, it takes 6 seconds. A pick during a switch starts a
1-second morph from the picture on screen.

On a landscape, `backdrop_uv` maps the view through the camera. After arrival,
the camera drifts forward and sways during playback. The backdrop moves as one
rigid picture, so its lines never bend. A surface map adds depth, normals, and
ambient occlusion. Its depth decides which particles, mist layers, and light
rays pass behind scene features. Its normals let the gate glow, the sky, and
cloud shadows light the picture. Only the particle planes shift with the
camera sway. Gate travel takes a color grade that goes from the tint of the
last realm to the tint of the next one.

`ui/src/visualizer/backdrop_loader.rs` runs one background decode per loader.
Each frame checks the current selection. When a decode finishes, the loader
discards an obsolete result and starts the latest request. A failed worker
reports an error for that preset.

## Separate OS window and GL resources

`ui/src/visualizer.rs` hosts a secondary deferred viewport
(`ctx.show_viewport_deferred`) titled `Visualizer`. The two windows share an
`Arc<Mutex<...>>` state, and each opening has a new `ViewportId`. The window
sends edits to the main window, which writes the options. A close, by any
route, and the exit of the application first write the edits that remain.

Windows paints one window at a time. During playback, the Visualizer can thus
keep the main window from its turn, which also holds the requests that the
Visualizer sends to it. If the main window does not draw for 120 ms, the
Visualizer leaves out one frame (`main_window_waits`).

- **Analyzer** (`ui/src/visualizer/analyzer.rs`): plots the filled average, the
  live trace, the max hold trace, and the reference line. It also has a hover
  readout (`Hz`, note, `dB`) and the `MIX ADVICE` panel.
- **Sample** (`ui/src/visualizer/sample.rs`): shares the GL stage, presets, and
  controls of Party through `party::draw_backdrop_stage`. It adds labels that
  `LiveTrackPeaks` and `SampleTrackMap` drive. `StageGate` tells the labels
  where the gate is: they move above or below it, and dim during a passage.
- **Party** (`ui/src/visualizer/party.rs`,
  `ui/src/visualizer/party/gl_state.rs`,
  `ui/src/visualizer/party/gl_objects.rs`, `ui/src/visualizer/party/render.rs`,
  `ui/src/visualizer/shaders.rs`, `ui/src/visualizer/shaders/trails.rs`,
  `ui/src/visualizer/shaders/glsl.rs`, `ui/src/visualizer/shaders/presets.rs`,
  `ui/src/visualizer/gate_shaders.rs`, `ui/src/visualizer/winter_shaders.rs`,
  `ui/src/visualizer/realm_shaders.rs`,
  `ui/src/visualizer/expansion_shaders.rs`,
  `ui/src/visualizer/three_d_shaders.rs`):
  renders 92 `#version 330 core` presets
  through `egui_glow::CallbackFn`, with the passes above, a `64x1` spectrum
  texture, the bundled `1024x1024` tribal mask texture (`u_mask`), a shared
  deterministic `64x64x64` `R8` 3D lattice noise texture (`u_volume_noise`),
  and runtime PNGs from `assets/visualizer/`: backdrop color (`u_backdrop`),
  RGBA semantic mask (`u_scene_mask`), and RGBA surface map (`u_depth_map`:
  `R` depth, `G`/`B` normal, `A` ambient occlusion). Presets compile lazily on
  first use, the next one before its swap. An LRU cache
  keeps the textures for at most four backdrops on the GPU. It keeps both
  backdrops of a transition and the next backdrop. If a preset cannot compile
  or load, the stage shows the error and the other presets remain available.
- **Drivers** (`ui/src/visualizer/drivers.rs`): the band values that the
  shaders get, and the energy that sets the speed of the shader clock.
- **FPS counter** (`ui/src/visualizer/fps.rs`): counts the frames of the last
  second and shows the rate in the chosen corner, in every mode. The number
  changes twice a second.
- **Toolbar** (`ui/src/visualizer/toolbar.rs`): the panel, the one key form,
  the choice lists, and the rule that a group of keys stays on one row. All
  modes use it.
- **Fullscreen note** (`ui/src/visualizer/fullscreen.rs`): the text that tells
  how to leave fullscreen, for about three seconds.
- **Keys** (`ui/src/visualizer/keys.rs`): each key acts once for each press,
  without modifiers. An open list keeps all keys. `R` and `F` act only in
  Analyzer, and the scene keys only in Sample and Party.
- **Placement** (`ui/src/visualizer/placement.rs`): writes the window place to
  the options when the window stops moving. It restores the place only if a
  monitor shows the title bar.

The export controller in `ui/src/visualizer/export_controller.rs` routes dialog
and agent requests to the same job. Both live and offline frames use the same
render passes and restore shared GL state. Target creation and frame rendering
clear the selected color buffer directly to preserve the shared clear color.

When the window closes or switches to Analyzer mode, `MixJamApp` schedules a
cleanup callback on `ViewportId::ROOT` (and `MixJamApp::on_exit`) to release
all FBOs, textures, programs, and VAOs on the shared OpenGL context.
