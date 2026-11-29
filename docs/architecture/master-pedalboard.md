# Master pedalboard

The [FX buses, stems, and
export](buses-and-master.md#fx-buses-master-pedalboard-and-export) have their
own page.

`src/master.rs`, with its `src/master/` modules, owns the master pedalboard:

- `MasterChain` (`chain.rs`) is the saved settings.
- `Knob` (`knobs.rs`) names each continuous setting with its range.
- `MasterProcessor` (`processor.rs`) runs the board over the summed stereo mix
  in blocks, with state that continues from block to block.
- `booster` holds the DSP of the Booster pedals.
- `pedals` holds the mastering pedals of this application.
- `meters` holds the playback meters.
- `dsp` holds the shared parts:
  - the setting glide (`Smoothed`)
  - the biquad filters and a chain of them (`cascade`)
  - oversampling and true-peak interpolation
  - the lookahead limiter gain (`LookaheadGain`) and its ramp (`Ramp`)

The Maximizer's output guard and the limiters of the FX buses use
`LookaheadGain`, which recovers with one release. The Multiband and the
Limiter use `DualStageGain` in `pedals/dynamics.rs`. It applies a fast release
after a transient and a slow release after sustained reduction, through the
same `Ramp`. The Limiter's Punchy and Modern styles also shave peaks softly
before the lookahead gain. A style change fades that shave in or out over
the setting glide, because the shave has no zero depth that leaves loud
peaks unchanged.

The two `TrimEq` peaks, at 250 Hz and 3.5 kHz, and the `LiftEq` 12 kHz air
shelf use matched pole-zero biquads. Their poles match the analog design,
and their gains match it at DC, at Nyquist, and at the center frequency. Thus
the response does not cramp near 20 kHz. `sample_master_eq_curve` calculates
the magnitude curve of Booster EQ, Trim EQ, and Lift EQ from 20 Hz to 20 kHz
for the UI.

`MasterChain` is `Copy`. Its `order` is a fixed array that names each pedal one
time. Thus a settings copy never allocates on the audio thread, and the state of
the whole board has a fixed size. A pedal that is off passes the signal
unchanged. Each pedal keeps its own state when the order changes.

Master processors prepare the shared oversampling and true-peak filter tables
before playback reaches the audio thread. The callback must not initialize or
wait for those tables, at first playback or at later pedal switches. The
mastering playback quality option changes only Soft clip, Tube, Maximizer, and
Tape. Their saturation uses second-order antiderivative antialiasing. Playback
uses a 4x FIR oversampler, or runs at the base rate with the option set to Off.
Both playback paths have a 69-frame stage delay. Export uses an 8x
linear-phase FIR oversampler with a 71-frame stage delay. The Maximizer
uses a shorter 4x filter during playback to fit its output peak guard within
the same stage delay. Its export delay is 107 frames with the guard.
The option does not change these items:

- the limiter lookahead
- the true-peak interpolation
- the metering
- the other processors
- the fixed live delay

The mastering pedals glide to new settings over about 20 ms. During playback, if
you switch or move a pedal, the application copies the board. Playback then
crossfades from the old copy to the new copy over 30 ms. Live playback pads the
two paths to a fixed 593-frame delay. It fills the new path before the fade
starts. Thus a pedal switch keeps the timeline alignment of the pedals and the
end of the song.

`MasterProcessor` applies the trim, then holds the mix to full scale, and then
runs the pedals. Thus a lower trim prevents clipping of a hot mix. The mix and
the FX returns reach it without a clamp. Playback without a board holds the mix
to full scale. The `Mix::read` test helper also holds it to full scale.

`MasterChain::bypass` skips the trim and each pedal. `MasterChain::runs` is
false for each pedal, the trim glides to unity, and the board latency is zero.
Thus export has no pedal delay. During playback, the bypassed board still pads
to the fixed delay and still feeds the meters. A bypass switch crossfades as a
pedal switch does. When the board leaves bypass, the pedals that are on start
from a clear state.

`MasterChain::latency` is the sum of active offline pedal delays, in frames.
`MasterChain::latency_ms` gives the export delay in milliseconds. `Mix::to_pcm`
and `Mix::write_wav` run the pedals past the end by that delay and cut it from
the start. Playback drops its fixed delay before the first sample and drains the
same number of frames at the end. Thus the two stay on the timeline. Export and
`Mix::to_pcm` take the chain of the project explicitly. `Mix::to_pcm` holds the
whole result and has no length limit. It reserves the memory first, and reports
a plain error if the memory is not available. `Mix::write_wav` and
`Mix::write_stems` render in blocks. Their length limit is `Mix::MAX_WAV_FRAMES`
(about 6.7 hours). It fits the 32-bit WAV size fields, with 36 bytes of RIFF
header. Both check it before they open a destination file.

Mix playback reads a `MasterControl` that `Session` keeps equal to the project.
The audio thread takes new settings at its next block through the lock-free
`audio::Latest` cell, so it never waits. An edit or history step that changes
only the pedalboard or the FX buses keeps the prepared mix and the playback.
This holds when the set of necessary key tracks stays the same. A changed set of
keys prepares the mix again. The same `MasterControl` carries the settings of
the FX buses and the Clear Tail requests. The `ReturnsProcessor` polls them in
the same way. Tool previews play without the pedalboard. Each playback and
export starts the pedalboard in the same settled state.

## Meters

A live processor also measures. Each 1024 frames, it publishes a `MeterReading`
and 32 stereo vectorscope pairs (decimated) through atomics in `MasterControl`.
`Session::master_meters` and `Session::master_vectorscope` read them without a
wait. Each playback gives a number to its readings, and only the start of a
playback changes that number. The reading includes stereo phase correlation
(smoothed, post-board) from -1 to +1 alongside LUFS, true peak, and gain
reductions. A stopped playback that is still in its last block can show its
levels for one block. But the readings of the next playback still reach the
window. The cumulative OVER count carries its playback number in the same atomic
value. Thus a stale count cannot become the lamp baseline of the new playback.

Readings change more than 30 times a second. Each reading covers the same frames
for each playback block size. Thus the block size does not change the true peak
shown or the OVER count. At the end, playback publishes the frames since the
last reading and finishes the peak detector. It adds no audio frames and no
loudness time. The output meters skip the initial 593 frames that playback
removes, so the loudness windows follow the audible program. Export does not
measure.

The moving minimum of the Multiband keeps exactly the active lookahead window,
also when the gain requirements increase for longer than its fixed queue. It
removes old entries before it adds a new entry, so a full queue cannot overwrite
its live minimum.
