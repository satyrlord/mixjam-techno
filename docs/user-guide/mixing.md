# Mixer and Mastering

## Contents

These parts have their own pages:

- [Channel EQ](mixer-processing.md#channel-eq)
- [Drive](mixer-processing.md#drive)
- [Compressor and width](mixer-processing.md#compressor-and-width)
- [Ducker](mixer-processing.md#ducker)
- [FX returns](fx-returns.md#fx-returns)

## Mixer

Use the Mixer for track gain, pan, L/R routing, Mute, Solo, and master volume.
Each strip shows its track number and the names of the sounds on that track.
Master stays in view while you scroll through the tracks.

- To move the fader or the effect knob under the pointer, turn the mouse
  wheel. For fine steps, hold Shift.
- To change the pan, drag it or use the arrow keys. Over a pan control, the
  wheel scrolls the view.

Gain and pan change smoothly while the song plays. This is also true when you
undo or redo them.

### Mixer strips

The Mixer board in the lower panel shows one vertical strip for each track, plus
Master and the four FX returns. To open it, select **Mixer** in the tool rail,
or set **Starting module** to Mixer.

A mixer strip holds these items:

- The track name and sound names.
- M, S, L, R, and polarity.
- The fader with its exact dB value and Unity.
- Pan with Center.
- The track state, the four sends, and EQ.

Master and its Bypass button stay in view while the track strips scroll.
Scroll past the last track to reach the four FX returns. The arrangement lane
headers also let you adjust Mute, Solo, and pan for each track.

### Gain, pan, and polarity

- Gain is from -inf dB (silence) to +12 dB. 0 dB is unity. Negative values
  make the signal quieter. The fader gives more travel to the levels that are
  most useful for a mix.
- To type an exact gain, click the gain value. To set 0 dB, select the small
  **Unity** button at the 0 dB mark of the fader. Studio labels it **U**.
- Pan shows left, center, or right. To set the pan to the center, select the
  **C** key beside the pan control in Studio, or **Center** below it in Aero
  and Vintage.
- The slashed-circle button inverts the polarity of both channels. It does not
  change the gain or the pan. The button is amber when it inverts the polarity.
  The polarity setting stays the same at silence.

### Outputs, Mute, and Solo

- **L** and **R** switch each output on or off. When both are off, the track
  shows No output.
- **M** mutes the track.
- **S** solos the track. While a track has Solo on, only the tracks with Solo on
  play. A muted track stays silent.

The M and S controls in the lane headers and in the Mixer show the same state.
These controls do not change the pan.

### Sends and FX returns

The four small knobs under the fader send the track to FX 1 to FX 4. The range
is from 0 to 100%. The sends come after the fader and the pan. A ring around a
knob shows that it has an automation lane, which sets the send during
playback.

After the tracks, there is one return strip for each bus. It sets the return
level and switches the input and the limiter of the bus. **Edit** opens the
bus on the FX returns board. A ring around a return knob, with the text Return
automated, shows that it has an FX return lane. That lane sets the level
during playback.

### Master bypass and track export

The line under **Master** tells you how many master pedals are on, or that
the board is bypassed. The bar under the fader shows the true peak of the
output, and the text under it gives the highest true peak of the playback.
**OVER** lights when the true peak passes -1 dBTP, and stays lit until you
click it, here or on Mastering.

**Bypass** on the Master strip skips Trim and all pedals except the Limiter.
It does the same as **Bypass all** on Mastering. Its lamp lights during bypass.

To export each track to its own WAV file, for a mix in a different
application:

1. Select **Export tracks…** in the Mixer toolbar.
2. Select a folder.

The application writes one file for each track that plays. It also writes one
file for the return of each FX bus that a track feeds. A track file holds the
track alone, after its EQ, drive, compressor, width, automation, fader, pan,
outputs, and ducker, without its sends. The FX return files hold the sends of
all tracks.

The files contain the tracks and returns before Mastering and the Limiter.
They have the same length as the mix export.
If one track or FX return goes above the 16-bit
range, the export stops. Make the named track or return quieter, or lower the
master gain, and then export again.

## Mastering

Select **Mastering** in the tool rail to open the master pedalboard:

1. The mix goes into the **Input** unit. Use **Trim** to set its level against
   the VU meter. After Trim, the board holds the mix to full scale. If the VU
   meter shows that the mix is above full scale, lower Trim.
2. The mix passes through each pedal that is on, from left to right.
3. The mix goes out through the **Output** unit. During playback, it shows the
   loudness in LUFS, the true peak, and an OVER lamp.

The board holds 13 pedals:

- Three Booster pedals: Booster EQ, Booster compressor, and Booster wide. They
  use the master effects of three original products.
- Ten mastering pedals: Soft clip, Tube, Trim EQ, Bus compressor, Maximizer,
  Lift EQ, Tape, Stereo imaging, Multiband, and Limiter.

The Limiter stays on and always runs last. **Gain** is the same control as
in Player. Its range is -60 dB (Mute) to +12 dB, in 0.1 dB steps. Enter
**Mute** in the value window for silence. The other pedals start off.
Drag a pedal by its name or use its arrows to move it. To scroll to a pedal,
click it in the strip below the board.

Select **Edit** on a pedal, or click the **Booster EQ** curve, or double-click
its name in the strip, to open **Mastering deep edit**. Press **Alt+Left** or
**Alt+Right** to step between pedals, or select a pedal in the signal-order
strip. Select **Reset** on a bay to restore that pedal's defaults. The window
shows the master meters and a scope for some pedals:

- Soft clip, Tube, Maximizer, and Tape show a preview of the transfer curve.
- Booster EQ, Trim EQ, and Lift EQ show a 20 Hz to 20 kHz magnitude response
  curve.
- Bus compressor and Limiter show the gain reduction of the last seconds of
  playback.
- Multiband shows the gain reduction of its low, mid, and high bands.
- Stereo imaging shows a live M/S vectorscope and stereo correlation bar.

The Bus compressor has three more dials in this window. **SC HPF** removes
low frequencies from the compressor detector, so the kick does not lower the
full mix. **Mix** blends the compressed mix with the dry mix. **Makeup** adds
level after the compression. The Limiter has a **Style** selector.
**Transparent** only limits. **Punchy** and **Modern** also shave the loudest
peaks softly before the limiter, and recover faster after a transient.

### Key dials

The dynamics pedals (Booster compressor, Bus compressor, Multiband, and
Limiter) each have a **Key** dial. At **Own**, the pedal listens to the mix.
If you set Key to a track number, the pedal listens to that track after its
fader:

- The compressors duck the full mix while the track plays.
- The Multiband keeps each band below its ceiling while the same band of the
  track is loud.
- The Limiter keeps the louder of the mix and the track below the ceiling.

A muted key track is silent.

### Presets and Bypass all

The **Preset** selector loads a factory board: Subtle, Revive, Loud, or one of
sixteen genre boards. A preset sets all pedals and their order, and it
switches the Booster pedals off. It keeps your Trim, so a mix that you lowered
stays at that level. It also keeps the keys of the pedals. Undo restores the
board before the preset.

**Bypass all** skips Trim and the optional pedals for playback and export.
The Limiter stays active and adjustable. Bypassed pedals keep their settings
and appear dim. Presets leave the bypass switch unchanged.
