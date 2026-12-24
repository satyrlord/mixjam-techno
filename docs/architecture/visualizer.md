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

Player and the separate Visualizer share one analysis worker. Player groups
the 64 log-spaced frequency bins into 32 pairs and shows the stronger signal
in each pair. The peak marks hold for 260 ms before falling. Closing the
separate window in Player keeps the worker running. In the Editor, the worker
stops when the window closes and the session parks its analysis. A window
that opens again continues from it. A new run resets the accumulation if
Reset on Play is on. A seek during playback does not.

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
mix or reads the supplied WAV. It advances the band analyzer to each video
frame's midpoint and keeps the last completed block at that time. For an
external WAV with Semantic matching, the director analyzes the same audio
in parallel. The root window runs the Party renderer with a separate
sequencer and offscreen framebuffer. The dialog can choose its own starting
scene and filter the export cycle. Export timing comes from the frame index.

After the final fade and grain, the GPU converts the top-down picture to
limited-range BT.709 NV12. One `RG8` texture holds the luma rows followed by
the interleaved chroma rows. Each chroma pair aligns with the left pixel
of a 2×2 block, halfway between its rows. Two pixel buffers alternate so
the GPU can read the next frame while the previous frame goes to the writer.
If all writer buffers are busy, rendering resumes on a later paint callback
at the same frame index.

`ffmpeg` receives 1.5 bytes per pixel and encodes H.264 video and AAC audio.
The encoder probes NVENC at the requested resolution and frame rate and uses
`libx264` if the probe fails. It publishes the completed MP4 from a sibling
staging file. The dialog requires confirmation to replace an existing
destination. Cancellation keeps the job active until the worker and encoder
stop and the renderer releases its OpenGL resources.

## Semantic director

The [director](../../src/application/visualizer/director.rs) embeds the
weights at build time. [Training](../../tools/visualizer/README.md)
requires Python. Playback needs no model installation or network service.

The [clip worker](../../src/application/visualizer/director_audio.rs)
reads source audio off the UI and playback threads. The clip map owns
the results. Replacing the map isolates old results. Repeated placements
share a crop. A live opening can use metadata immediately and update
while stopped or early in the opening fade. Entering a tunnel locks its
destination. A project export waits for clip analysis before frame zero.
An external WAV supplies its own sound evidence during audio preparation.
Project tempo and section bookmarks still apply.

For Semantic export with an external WAV, the preparation worker can
[verify a quiet nature source](../../src/application/visualizer/director_audio/verified.rs)
against the recording. It checks the first four seconds of up to 64
eligible placements, longest first. It skips reversed, pitched and
tempo-shifted sources. The same director must recognize the source as
nature with a score of at least 0.85. It must have sustained energy
across multiple frequency bins. Correlation must peak at the placed
position in both halves of the window. This limits false matches on
shared harmonics. Only the matched interval receives the stronger score.
Clip names and project titles do not enter the WAV analysis.

For a complete four-second window at 44.1 or 48 kHz, the director
also tracks [narrow peaks over time](../../src/application/visualizer/director_audio/calls.rs).
This can increase nature evidence for a quiet bird or insect over music.
Other rates and short tails keep the original spectral analysis.
The same processing applies when a project has one eligible placement
longer than eight bars. The worker takes up to 256 four-second windows
across that source. It spaces them farther apart for recordings longer
than 1,024 seconds. A new sound within the placement can trigger a cue.
Ordinary arrangements keep the separate sample and section analysis.

For stereo recordings the director also compares the background with a
[learned outdoor profile](../../src/application/visualizer/director_audio/ambience.rs).
Two adjacent four-second windows can confirm a fade that started up
to eight seconds earlier. The worker keeps at most four observations
and publishes them in order. Silence, missing audio and gaps between
source crops break the sequence. Mono and short windows still use
the existing sound features. No extra work runs on the playback thread.

The director combines the environmental sound estimates at each arrival
with title, section and clip tags, energy and brightness. The same
spectrum supplies evidence for drums, bass, pads, leads and voices.
An explicit instrument group such as Pads reduces the environmental
probabilities of a placed sample to one quarter. It also prevents that
sample from triggering a field recording cue. Single long recordings
keep their full audio evidence.

The director weights climax and outro bookmarks by their share of the
audible window. Energy strengthens the climax input and weakens the
outro input. These inputs affect scene attributes. They do not schedule
changes. The sequencer applies exclusions and recent history.
For automatic landscape choices, the sequencer checks the planned arrival
against the last start of each landscape. Starts must be separated by at
least the configured repeat cooldown (180 seconds by default, 60–1200 seconds).
The filter applies before scoring and to ordered tours. A manual
choice bypasses this filter and counts as a start.

For directed playback and export, the same cooldown rule applies to
each of the 32 travel passages. The sequencer checks the first frame of
the entry dissolve separately from the destination arrival. If no tunnel
is eligible, it preserves the arrival time and uses a direct morph.
In directed **Abstract & 3D**, a tunnel also counts when shown as a
full scene. An exhausted selection waits for a later change. A pause or
filter change preserves history. Rewinding or starting a new song clears
it. Ordered tours keep their tunnel sequence.

Each of the 105 scene profiles uses the same 18 model tags and the same
energy and brightness tiers. A section name that matches a scene name adds
a preference before the recency penalty. Filters still apply. The Semantic
Voyage ranks 60 landscapes and 13 landscape variants as destinations.
Each variant has its own profile. It shares the host landscape's exclusion
and configured repeat cooldown (180 seconds by default, 60–1200 seconds).
Excluding just the variant leaves the host available.

For the 32 passages, the director combines the outgoing section's profile
scores with 17 learned motion scores, and applies the same decaying recency
penalty used for landscapes over the last 6 passages. Water Dragon shares the
motion score of Celestial Vortex. Jade Cyclone shares the motion score of
Astral Conduit.
Their individual profiles let the director distinguish them. In Abstract
& 3D, all 45 shaders use the arrival window for profile scoring and each
included scene plays once per cycle.
Live lookahead estimates energy from clip density and categories. Export
uses measured audio per bar. Only **Semantic** timing uses the predicted
hold. Live frames can refine it once after the first bar. **Each section**
and fixed intervals override the prediction. The **Semantic** Voyage
updates the travel decision until ignition with any timing choice.
With both settings on **Semantic**, the sequencer can move a scene
arrival to a prominent new sound. It leaves at least 12 bars between
arrivals and checks up to 12 bars beyond the planned arrival.
It leaves time for ignition and travel and keeps the
configured repeat cooldowns. It skips a cue if the gate is committed.
Fixed and section timing retain their schedules.

## Semantic replay tests

The [director replay](../../ui/src/visualizer/director_replay_tests.rs) compares
confirmed scene arrivals with the scheduled windows. It uses the
export analyzer for external WAVs and, on request, for rendered projects.
Project runs can hide the names and categories while retaining the
placed audio. See the [training guide](../../tools/visualizer/README.md)
for the inputs and test command.

The [replay tests](../../ui/src/visualizer/semantic_replay_tests.rs) run the
native matcher and sequencer without a window. Synthetic cases check section
and fixed timing, excluded scenes, direct transitions, tunnel previews and
tints. The trace distinguishes a planned destination from an arrival. A plan
past the end of the song has no arrival.

The optional recording test reads a project and a WAV through the application
test API. It checks their hashes and uses the export analyzer at 30 FPS.
Project runs keep clip timing and can hide all names and categories. WAV runs
omit the sample map and can hide bookmark names. All runs keep the bookmarks
for timing. The replay samples the sequence every sixteenth of a bar, uses
silence as the live fallback and compares tint at shader time zero.

The baseline test compares the current picker with absent and zero-weight
evidence. The [comparison tests](../../ui/src/visualizer/semantic_fusion_tests.rs)
accept calibrated confidences from an offline fixture. They compare the
baseline, mix cues, placed sample cues and both sources together. First they
reuse each original history and tie break. Then they let each variant build
its own history. This separates a change in ranking from the effect of an
earlier choice on later scenes.

Mix cues use the overlap with each arrival window. Repeated placements of the
same audio crop count once over their combined coverage. Only the strongest
sample contribution per concrete tag counts. A recognized concrete section
or clip name, or an explicit tag negation, blocks additional weights in that
window. The WAV modes receive no sample cues. Raw cosine scores never enter
the picker. The replay, comparison and recording reader are test code only.

## Frame pacing

`frame_interval` is 1/30 or 1/60 s from the Frame rate option. Reduced Meter
display rate holds the window at 30 FPS at most. `next_frame_due` keeps a
fixed cadence: a frame that is a little early or late keeps the phase, a
frame for input between two due frames keeps the due one, and a frame that is
more than one interval late starts the cadence again. An idle Party or Sample
stage draws at 30 FPS at most. A stopped Analyzer draws four times a second.
