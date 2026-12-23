# FX buses, master pedalboard, and export

## Contents

[Library replacement and song
opening](library-replacement.md#library-replacement-and-song-opening) has its
own page.

## FX buses

`src/fx.rs` owns the buses:

- `FxBuses` is the saved settings.
- `DelayParam`, `ReverbParam`, and `DistortionParam` name each continuous
  control with its range.
- `ReturnsProcessor` (`src/fx/processor.rs`) runs the buses on the feeds and
  adds their returns to the dry sum, before the master pedalboard. Each bus
  has two halves. `Source` holds the effect, and `Output` holds the return
  level, the safety stage, and the ducker. An export runs each half on its own
  thread (`src/fx/processor/stages.rs`).
- `src/fx/settings/` holds the settings of each effect, with their controls,
  ranges, and factory presets: `delay.rs`, `reverb.rs`, `drive.rs`, and the
  shared `range.rs`.

`Module::presets` gives the factory presets of an effect, each with the return
level that it sets. `FxBus::load_preset` sets each control but the duck key,
and the return level. `FxBus::matching_preset` gives the preset that the
settings and the return level of the bus agree with. The FX returns board
shows Custom when no preset agrees.

The processor sizes and allocates its delay lines at creation. Thus the audio
thread never allocates, also when a limiter resets.

The return lane of a bus (`Project::return_automation`, which the mix resolves
into `ReturnLanes`) replaces its return level frame by frame. The mix gives the
lanes and the song frame of the block to `ReturnsProcessor::process_at` and
`split`. The bus multiplies the output of its effect by the straight-line value
of the lane just before its safety stage. Live delay and reverb read the lane
`LOOKAHEAD` frames ahead. Live drive reads it at the current frame. Offline, the
processor reads the lane at the time of the effect sample before latency
compensation. A lane that moves after the end of the song shapes the tail. The
state of the effect runs independently of the lane, as it does behind a Return
knob at zero.

A bus with no input and no remaining internal tail sleeps. The delay sleep gives
a pending long echo enough time. Bypass does not hide internal tail activity
from this check. Clear tail and effect changes fade the return over 12 ms after
the safety stage, then clear the effect state. Returns run at
`RenderQuality::Live` during playback and `RenderQuality::Offline` during export
and stems:

- `RenderQuality::Live` keeps the dry path at zero latency compensation.
  Emberform Drive uses polyphase IIR oversampling at 2x and an instant soft
  ceiling for safety. Delay and Reverb use a 220-frame lookahead limiter with
  internal pre-delay or tap compensation. Echoform Delay uses 2x IIR saturation
  and cubic delay interpolation.
- `RenderQuality::Offline` runs Emberform Drive with linear-phase FIR
  oversampling at 8x or 16x and ADAA2. It runs Echoform Delay with 8x FIR
  saturation on its input (ADAA2) and 16-tap Blackman-sinc interpolation
  (`323` frames total). The safety limiter uses 4x true-peak lookahead with a
  -1.02 dBTP target when enabled. The dry path and master key tracks use the
  same delay (`ReturnsProcessor::latency_samples`, up to 324 frames).

The post-limiter ducker runs after the safety stage and aligns to delayed dry or
key transients within 2 ms. Live playback publishes per-bus peak, RMS, Ducker GR,
Limiter GR, and tail state through lock-free atomics in `MasterControl`. The
rack and editor share one display reading. Reduced mode holds the display for
at least 1/15 second and keeps the largest observed peaks and gain reduction
until the next update. The window shows idle readings when playback stops.
The monitoring solo mask starts clear for each song. An empty slot cannot hold
a solo.

Export, stem export, and playback share one block schedule
(`src/audio/schedule.rs`). After the song ends, it feeds silence in 1024-frame
steps (`Mix::TAIL_BLOCK`) while a bus rings, up to `TAIL_LIMIT`. It then drains
offline FX and master delays. The fixtures in `src/audio/tests/render_paths.rs`
pin separate offline and live digests. They also check live block-size
invariance, RMS within 0.5 dB, and onset alignment within two samples.

If an FX type change completes inside a processing block, its sidechain key
changes on that same frame. When the same inputs enter blocks of different
sizes, the new key must not wait until the next block. A linked delay uses the
uses the left tap time on both sides. Smear spreads feedback inside the loop,
and Resonance shapes the loop filters. The reverb's Bass and Treble controls
adjust decay in their bands. Each has a neutral value of 1. The reverb mixes
sixteen delay lines with a fast Hadamard transform. Offline renders read them
with a windowed sinc, and live playback uses cubic reads. The shimmer is a
stereo phase vocoder. Its hop grid depends only on the elapsed frame count, so
the block size does not change it. A bus that slept wakes on the same grid.

A reverb delay change crossfades from a snapshot of all current delay
positions. Each read head limits its own modulation during the transition.
When the old positions stop their fade, the modulation returns to the
requested depth, within the bounds of the new space.

In live playback, the bus ducker uses a 220-frame (~5 ms) lookahead, so delay
times and reverb pre-delays below ~5 ms are clamped to the live floor instead
of playing ahead of the dry path. Offline export uses zero lookahead
compensation and plays sub-5 ms times at their exact offset.

## Master pedalboard

The [master pedalboard](master-pedalboard.md#master-pedalboard) and its meters
have their own page.

### Meters

See [meter readings and timing](master-pedalboard.md#meters).

## Stems, render worker, and export

### The export on threads

`Mix::render_song` (`src/audio/export/pipeline.rs`) renders the song as a
pipeline. Each of these stages has its own thread:

1. The mix, which divides its tracks among more threads
   ([The mix of an export](track-chains.md#the-mix-of-an-export)).
2. For each bus with an effect, the effect.
3. For the same bus, the return level, the safety stage, and the ducker.
4. The sum of the dry mix and the returns, and the master pedalboard.

The calling thread writes the file. Each stage processes the blocks in order
and is the only one that changes its histories. The returns add in the order of
the buses. Thus the threads do not change a bit of the output. A maximum of two
blocks wait between two stages, so the memory does not increase with the length
of the song. If a write fails, each stage stops when its next stage is gone.

After the song, one thread renders the tail and the flush with the same
histories. Live playback and stems do not use the pipeline.
`an_export_on_threads_matches_one_pass_after_the_other` compares the two paths.

The slowest stage sets the render time. This is often a reverb. A reverb feeds
its output back into its input, so more threads cannot divide its work.

### Stems

`Mix::write_stems` exports the premaster in parts, in one pass over the song.
Each sounding track mixes alone through its own `RenderState`, and its sends add
into the feeds of the buses. `ReturnsProcessor::split` gives the return of each
bus separately, without a clamp. The parts follow the block schedule of
`render`, without the delay of the master pedals. The render state of the first
track measures every key and keeps the key audio for the returns. The other
render states measure only the key of their own ducker. Thus each file has the
same length as the mix export, and the parts skip the master pedalboard. PCM16
stem export rejects a non-finite or out-of-range part before it publishes files,
instead of clipping each part separately. The parts sum before the master
limiter, which still processes a bypassed mix. `atomic_file::write_many` stages
each file before it replaces a file.

### Render worker

The render worker prepares the mix. It keeps the decoded sources of the last
mix, and discards them when the application replaces the library. With audio
output, `Session` asks the worker for each new revision when a song opens or the
application accepts a render edit. Thus the mix is ready when the user selects
Play. If the preparation of a revision fails, the revision waits for Play, which
asks again and reports the error.

`Session::start_export` renders and writes on its own thread and reports
through `poll`. `Session::export` stays synchronous for headless callers, such
as the `render` command. `Session::start_track_export` and
`Session::export_tracks` do the same for the parts. `export_tracks` makes the
folder and returns the number of track and return parts (`audio::Stems`). Only
one export of either type runs at a time.
