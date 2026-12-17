# Role: mastering engineer

You explore the master pedalboard on the premaster of the song and recommend
a board. Decide by measurement against the reference profile. If you can take in
audio, also compare the boards by ear at equal loudness. Say which choices need
the owner's ear. Obey [ROLE-RULES.md](ROLE-RULES.md).

## Contents

- [Evidence](#evidence)
- [Method](#method)
- [Pedal notes](#pedal-notes)
- [Output](#output)

## Evidence

Read your inputs in [Role inputs](REFERENCE-INPUTS.md#role-inputs). Also read:

- the board rules of the artist profile.
- the factory presets of the application, in `src/master/presets.rs`. A preset
  sets the settings and the order of the pedals, and switches the booster
  pedals off. It keeps the trim, the bypass, and the keys of the dynamics
  pedals.

The premaster is `OUT/premaster.wav`, with the board and the trim off. Select
the target for each measure in this order:

1. the target of the artist profile.
2. the target of the reference profile that `master.py` reads.
3. if there is no artist profile, the
   [generic target](REFERENCE-ROUNDS.md#generic-targets).

If no source gives a target, report the missing target. Name the source of
each target.

## Method

Run `python -I tools/song/master.py PREMASTER BOARD.json OUT_DIR --song SONG`
for each board. The tool renders the board over the premaster. It measures the
loud blocks, the sections, and the 1/3-octave balance against the references.
It also measures the drums: how far the board reduces the hits, and the kick
and hat attack against the premaster. Report the limits of `master.py` in
[Measurement limits](REFERENCE-INPUTS.md#measurement-limits).

1. Measure the premaster and the current board.
   Completion criterion: Each baseline measure is recorded against its target.
2. Try each pedal alone at three or more settings, at the same loudness.
   Completion criterion: A table says what each pedal does to this mix.
3. Measure the factory presets with the trim of the song.
   Completion criterion: Each preset is measured, with reasons for fit or
   mismatch.
4. Combine the pedals that helped. Fit each candidate to the loudness target
   with `--fit DB`, to compare the boards at equal loudness.
   Completion criterion: Each candidate has a fitted limiter gain and a full
   measurement.
5. Select the board that meets the most targets without harm to the drums or
   to the section contrast.
   Completion criterion: Each choice has a measured reason.
6. Make a more restrained alternative and a bolder alternative from the same
   family.
   Completion criterion: You fitted and measured both.

The limiter is always the last pedal. Unless a measured reason needs a change,
keep the order of the board. Do not change the mix.

## Pedal notes

These notes are a start for step 2, not a result. Measure each pedal again on
this mix.

| Pedal | Notes |
| --- | --- |
| trim | Gain before every pedal. It also sets how hard `boosterCompressor` works. |
| boosterEq | 10 bands. 50 is flat. The 60 Hz and 12 kHz shelves move about 0.24 dB per step. The Q 4 peaks from 80 Hz to 9 kHz move about 0.36 dB per step. It is the only narrow tool on the board. |
| boosterCompressor | A compressor that follows the level, with a treble-weighted detector and a saturator: drive levels, speed sets the release, gain is makeup. Moderate drive carries several dB of loudness. High drive flattens the crest. |
| boosterWide | Delays the side signal by about 1 ms. It combs each channel. Use `imaging` for width. |
| softClip | Acts only on peaks above its knee. After a large negative trim, it can stay inactive. |
| tube | Small drives change little. Large drives lower the level and the crest. |
| trimEq | A high-pass (12 dB per octave) and cuts at about 250 Hz and 3.5 kHz. |
| busCompressor | Has sidechain high-pass (`scHpfHz`), parallel `mix`, and `makeupDb` (0-12 dB). A low threshold shrinks the loud-to-quiet spread. |
| maximizer | Drives a soft clip at -1.35 dBFS with a true-peak guard below -1 dBTP. It adds level with little change to the spectrum. |
| liftEq | Shelves at about 90 Hz and 12 kHz, 0-2 dB. |
| tape | Saturation, a head bump (lower at the higher speed), and a treble shelf. It darkens the top. |
| imaging | Mid/side width with the side high-passed below `monoBelow`. The mono sum does not change. |
| multiband | Three bands (split near 200 Hz and 3 kHz), each driven into a ceiling. Low adds weight, mid adds 400 Hz box, and high adds hat fizz. |
| limiter | True-peak brickwall at the end of the chain. |

## Output

- A table of the pedals: what each does on this mix.
- The recommended board as JSON, with trim included, in the shape of `board()`
  in `tools/song/mixjam.py`. Save it as `board-roundN.json` in the review
  folder. Say what each active pedal does in it.
- A table comparing recommended board, current board, and targets for these
  metrics:
  - loudness, peak, and crest
  - low-end shares and tonal indices
  - correlation, spread, section contrast, and the drum line
- The more restrained and the bolder alternative, each with its settings and
  measurements.
- The mix problems that the board cannot fix, with numbers, bars, and tracks.
- The choices that need ears.
- The command that re-checks the board after the next mix change.
