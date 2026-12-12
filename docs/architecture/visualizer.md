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
     `+3`, `+4.5 dB/oct`). Max hold keeps the peaks of both spectra, so the
     live trace never goes above it.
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
   - Clip envelopes (`src/analysis/clip_envelope.rs`), which `ui/src/waveform.rs`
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

The toolbar's **Export MP4** dialog and the agent's `export_video` request
use the project's tempo and section bookmarks. A worker prepares the project
mix or reads the supplied WAV, then samples its band features at the requested
frame rate. The root window runs the Party renderer with a separate sequencer
and offscreen framebuffer. The dialog can choose its own starting scene and
filter the export cycle. Export timing comes from the frame index.

The renderer passes frames to `ffmpeg` for H.264 video and AAC audio. The
encoder publishes the completed MP4 from a sibling staging file. The dialog
requires confirmation to replace an existing destination. Cancellation keeps
the export active until the worker and any OpenGL resources and encoder have
finished cleanup.

## Frame pacing

`frame_interval` is 1/30 or 1/60 s from the Frame rate option. Reduced Meter
display rate holds the window at 30 FPS at most. `next_frame_due` keeps a
fixed cadence: a frame that is a little early or late keeps the phase, a
frame for input between two due frames keeps the due one, and a frame that is
more than one interval late starts the cadence again. An idle Party or Sample
stage draws at 30 FPS at most. A stopped Analyzer draws four times a second.
