# Playback and the prepared mix

## Contents

These parts have their own page,
[Voices and sample reading](voices-and-sample-reading.md):

- [Voices, reversal, and the Pitch
  lane](voices-and-sample-reading.md#voices-reversal-and-the-pitch-lane)
- [Band-limited sample
  reading](voices-and-sample-reading.md#band-limited-sample-reading)

## Playback preferences

Before an Apply of the Audio preferences, playback, pending playback, previews,
and recording must stop. Workspace and Files changes do not need a stopped
transport. A playback-quality change makes the prepared mixes invalid and
advances the render revision. Thus an older worker result cannot replace the
new quality. `src/playback_quality.rs` supplies the Drive quality, the master
saturation quality, and the sample read quality. These three values are
explicit and independent, and they are outside `Project` and `MasterChain`.

Exports always prepare at full quality, also when a playback mix at reduced
quality exists. A mix prepared at reduced quality refuses to export. The
preview gain applies only to previews. The meter display throttle keeps the
peaks between displayed readings and does not change the audio analysis.

## Track levels and polarity

Track gain is a nonnegative amplitude. Polarity is a separate persistent
boolean. Playback and export use `Project::effective_track_gain()` to apply
the sign and multiply each member track by the gain of its lane group. This
level affects the dry mix, FX sends, and keys. A group fader uses the same
playback glide as a track fader.
The Mixer shows the gain as `20 * log10(amplitude)` dB, and zero amplitude is
negative infinity. The model admits track, group, and master gains from 0
through 4.
New Mixer edits usually stop at +12 dB (about 3.9811 amplitude). An exact
track value of 4 in a saved song stays the same through load and focus. Clip
gain is 0 through 2.

A polarity change ends a gain or pan gesture and makes a discrete undo step.
Silence keeps the polarity. Unity changes only the amplitude. L/R, Mute, Solo,
the channel EQ switch, and the channel EQ Reset are also discrete undo steps.
`Project::track_silence()` applies the track and group switches for playback
and export. When a track or group has Solo on, tracks with Solo on and members
of each soloed group can play. Track and group Mute have priority over Solo.
Group names, roles, member order, and collapse state can change without
rebuilding the prepared mix when each track keeps the same routing and gain.

## The prepared mix

Selecting **Edit** keeps the playback source, clock, Limiter Gain and live
processors. The Editor attaches its catalog without calling Stop or starting
a new playback run. A saved loop stays inactive for a run from Player until
Stop, the natural end, or an explicit loop command. The device keeps its own
decoded sources for this run. The session invalidates its cached mix so
that a later Play or seek uses the newly resolved sources.

Returning to Player with a saved song keeps the device voice and its clock.
For a loop, the callback lets the queued audio play out and extends the
current pass to the end of the song. It publishes the final loop boundary
in elapsed song frames. The transport and Visualizer clocks use that boundary
to account for every wrap, including those already in the master delay.

Discarding edits restores the file on the open worker. During playback the
worker also prepares the replacement mix. The session samples the current
position just before switching to the saved arrangement. This can change the
sound and resets effect history. An open failure leaves the Editor active.

`audio::Mix` is a project that the application prepares for rendering. It
resolves the clips to output frames, with their decoded sources. It mixes any
range of the song on demand. The player reads it in blocks on the audio thread,
without allocation or locks. Export writes it block by block. Thus neither of
them holds a buffer of the whole song, and only the timeline limits the song
length. The mix itself is dry.

`Project::sample_playback_bpm` chooses the nearest tempo octave for factual
source tempos. MixJam v7 sources keep their saved-span timing instead. The
importer calculated their tempo to fit the saved duration. It did not measure
the tempo from a loop. The adapter's `MixJam` group, together with its v7
source-controls notice, identifies these imported sources, also in saved
projects. Missing sources keep the explicit `mixjam-span` timing policy, and
conflicts keep their source spans. Rendering, new placement, and clip handles
use this same rule.

Playback, render, and the sample editors read sample audio through
`Library::read_pcm`, which hides a stray end. Many original product samples end
on one or two frames that jump to a large value. `Library::read_pcm` gives the
value of the frame before them to these frames:

- A run of at most four last frames of a channel that are far above all frames
  in the 10 ms before them. If the frames just before them are near silence,
  twice as loud is sufficient. A run must also exceed 1% of full scale.
- A single last frame whose step is more than four times each step in that
  window.

Sample identity and digests read `Library::read_original_pcm`, which keeps the
data as stored.

## Output device and the audio thread

Player changes the Gain of the live output limiter. Playback, pause and seek
keep that setting. Opening a song replaces it with the song's saved Gain.
Selecting Edit transfers the live setting to the project as one discrete
master edit. The Editor can then undo, save or export that change.

`Player` owns a cpal stream through `src/audio/output.rs`. The stream callback
plays the device mixer of the application (`src/audio/device_mixer.rs`). Options
select Automatic, 20 ms, or 40 ms (the default). A fixed target requests the
related frame count at the current device rate. A known unsupported range
rejects the target. If a target fails at startup, the startup uses the system
default buffer and gives the reason. If that buffer also fails, the error keeps
both causes. If the default output device does not open, the fallback tries the
other devices, not the failed default again. Its reason names the failure and
the device in use.

When no playback runs, Apply opens a silent replacement on the same device and
format. It keeps the old stream until the settings persistence succeeds, and it
rejects opening failures. The output status shows the requested frames
separately from the observed callback frames and the last measured callback
interval. CPAL does not expose the negotiated buffer capacity, so that value is
not available.

A WASAPI stream error stops playback. On the next playback or preview request,
the player opens the current default output with the same buffer target. It
uses the same fallback rules as at startup. If opening fails, the request gives
an error and can be retried.

`audio::flight` keeps the latest 30 seconds of device and mixer samples in
preallocated atomic rings for the first two channels of the output. The output
callback writes to them without allocation or locks. A worker examines fresh
audio for sustained loud broadband noise. It
also records non-finite samples and stream errors, startup faults included. An
automatic capture waits four seconds after a fault, and the worker saves at most
one each five minutes. An output replacement saves its pending capture early. A
process exit can stop the worker before a pending save is complete.

`Session` publishes the song and transport context at most once each second.
While an output exists, it polls at least once each 250 ms, also while idle.
F12, the Options action, and the agent `capture` request use one Session
operation. It saves the rings and the diagnostic state under the data folder. A
capture records the callback output, not the downstream driver or speaker audio.

The device controls the WASAPI shared-mode callback cadence. A 40 ms request
does not promise 40 ms callbacks. The device mixer reads `PlaybackSource` one
frame at a time inside the device callback. The callback that reaches the end of
a block renders the next block in its own period. Thus playback renders short
blocks (`PlaybackSource::BLOCK_FRAMES`, 256 frames, 5.8 ms). A callback renders
one or more blocks for each device request. Export uses its own 65,536-frame
blocks.

The level glides, FX tails, and meters keep their own 1024-frame timing.
Playback uses the same block schedule as export (`src/audio/schedule.rs`). Thus
a change of the block size leaves the tail boundaries and the samples intact.
Playback from the start at full quality matches the export samples before PCM16
encoding and device conversion. This needs fixed settings and no loop.

A playback source makes a priority request once for each thread, at its first
read on that thread. It asks the system to run the thread as the "Pro Audio"
task of the multimedia class scheduler. If the system refuses, it asks for the
highest priority of the process class. cpal 0.15.3 also makes a request. But it
gives a thread id where the call needs a handle, so the system refuses that
request. If both requests of the source fail, playback continues and the window
reports the failure one time.

The callback never locks, waits, allocates, or frees:

- The window prepares each playback as a voice. It allocates the voice on its
  own thread. It gives the voice to the callback through a wait-free ring of
  preallocated slots, with a single producer (`src/audio/handoff.rs`). At the
  start of its next buffer, the callback moves the queued voices into a fixed
  set of eight places.
- Each voice shares its stop switch, pause, volume, and played frames with the
  `Playback` handle of the window as atomics. Thus play, stop, pause, seek (a
  new playback), loop regions, and preview gain need no message and no lock.
  The callback reads the volume and the pause once for each buffer.
- To replace the primary voice, the window sets the stop switch of its
  handle. The new voice then enters the callback. The old voice plays out
  its block alongside the new voice for up to 5.8 ms. It renders no other
  block. A paused voice ends immediately when it stops.
- A momentary Step synth audition uses its own voice and the preview gain.
  After the transport blend, the mixer adds all auditions before limiting
  the sum to full scale. Muted auditions leave the song level unchanged. A new
  audition starts while the previous note fades over 3 ms at the device
  rate. A note replaced before it starts has no release. Audio options
  wait until the last audition and its release end.
- Ended voices return through a second ring to the retired-playback thread. That
  thread frees them every 20 ms. A replaced mix can hold hundreds of megabytes
  of samples, and the callback must not free them. If the ring is full, the
  callback keeps the voice for the next buffer. If that thread does not exist,
  the callback frees the voice. The master pedals of a source stay with it after
  its last frame, so that thread also frees them.
- The mixer converts each voice to the device rate. It interpolates along a
  straight line between source frames. It reduces the source-to-device ratio to
  whole numbers, so the blocks have no seam. A mono source plays on the first
  two channels. A mono device takes the left channel, and other channels stay
  silent. The mixer blends overlapping frames at equal weights to avoid
  doubling peaks during a seek. It then writes the sample format of the
  device. It writes a non-finite
  sample as silence and gives each sample to the flight recorder.
- The settings of the master pedalboard and of the FX buses reach playback
  through `audio::Latest`, a lock-free latest-value cell. The window writes a
  slot that no reader holds and publishes it. The audio thread pins the
  published slot and copies it. Only writers take turns, under a lock that no
  reader uses. Track levels, tail clears, meters, and compressor histories are
  atomics.

The `device_mixer` tests guard these rules. A test with an allocator that counts
asserts that the callback does not allocate or free after warm-up. It writes
float and 16-bit buffers and covers these cases:

- steady playback
- live edits of the board, the buses, and the levels
- a replacement, a loop, and a pause
- the end of a song and the silence after it

A scan of the callback modules asserts that they hold no lock, wait, or channel.
It also asserts that the master control holds no `try_lock`.
