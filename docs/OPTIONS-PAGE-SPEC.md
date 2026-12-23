# Options page specification

This document owns the Options contract. Options do not change the song format.
[OPTIONS-VERIFICATION.md](OPTIONS-VERIFICATION.md) gives the verification
procedures. This specification does not establish release readiness or a
supported hardware limit.

## Purpose and boundaries

The Options window gives the user one place to select playback quality and
application preferences. The defaults keep the full sound quality. A lower CPU
mode is available for a project that does not play reliably on the user's
computer.

Options is a native window with five pages: Audio, Workspace, Libraries,
Visualizer, and Updates. It uses the shared Utility shell and controls in the
current theme, and opens from both Player and Editor. Audio, Workspace, and
Visualizer use a draft with Apply and Cancel. Libraries and Updates take effect
immediately. Options is not a web page, a replacement for the Mixer, or a new
song editor.

In scope: the controls in [Options pages](options-spec/pages.md), preference
persistence, safe application of changes, synchronization with existing
controls, agent access, and verification.

Out of scope:

- Device selection, ASIO or exclusive audio, and sample-rate changes.
- Plugins and autosave.
- Theme editing, custom themes, and arbitrary UI scaling.
- New song DSP parameters and changes to the song format.

Do not show an internal block size for processing as a device latency control.
Options use their own schema, separate from the song format.

## Implementation owners

| Area | Behavior and owner |
| --- | --- |
| Track Drive | `8x` FIR ADAA2 in offline export (`src/drive.rs`, 71-frame per-track lead through `fx::oversample::BatchUp8x` and `BatchDown8x`). Live playback uses zero-lookahead `2x` polyphase IIR (`HalfBandIir2x`) or `1x` base-rate ADAA2. |
| Master saturation | Soft clip, Tube, Maximizer, and Tape use antiderivative antialiasing with 4x FIR oversampling or at the base rate in playback. Export uses 8x FIR oversampling. The other master processors have their own algorithms and timing. |
| Master timing | `MasterProcessor` in `src/master/processor.rs` keeps a fixed live delay across pedal changes. Export compensates the active delays. |
| Playback work | `PlaybackSource` in `src/audio/source.rs` renders 256-frame blocks. This is not the callback size of the audio device. |
| Output buffering | `src/audio/output.rs` requests the selected output buffer from CPAL, bounded by the limits that the device reports, with a system-default fallback. The request and the callback interval are separate values. |
| Preferences | `src/options.rs` defines `AppOptions` and its file. `Session` validates, applies, and persists the active values. Its options operations are in `src/application/settings.rs`. |
| Native controls | `ui/src/options.rs` owns the window. `ui/src/options/draft.rs` owns the draft, `ui/src/options/pages.rs` the pages, and `ui/src/options/labels.rs` the labels. `ui/src/dialog.rs` owns the window shells, and `ui/src/controls.rs` owns the shared controls. The application API of the frontend is `Session`. |

Oversampling costs CPU and adds a signal delay. The application compensates
that delay. Off decreases CPU work. The page must not promise lower device
latency. [Options verification](OPTIONS-VERIFICATION.md) gives the procedure to
measure the buffer targets and the CPU cost.

## Options

The contract for each page is in [Options pages](options-spec/pages.md).
The interaction rules, the DSP implementation contract, and the preference
ownership and persistence are in [Options rules](options-spec/rules.md).

## Agent and accessibility contract

- Expose the window and each control through the existing named UI channel.
- Use stable names that match the option labels, with the selected values,
  units, disabled reasons, and keyboard operation.
- Add the active preference values and an audio-apply-blocked reason to agent
  `state`, separate from the song state.
- Agent Apply must use the same validation, stop requirements, history
  exclusion, and error path as a click.
- A direct change to the JSON file is not a replacement for the UI.

Test keyboard-only page navigation, value editing, Apply, Cancel, Restore
defaults, and focus restoration. Inspect the accessibility tree. When a screen
reader is available, test with it. A screenshot alone does not prove
accessibility.

## Verification and acceptance

When a behavior changes, update the product, architecture, design, user-guide,
agent-control, and development contracts. Any new quality control requires
passing processor and export-isolation tests.

Run the current commands in [DEVELOPMENT.md](DEVELOPMENT.md):

- Both Cargo feature sets.
- Clippy with warnings denied.
- Both format checks.
- The Python tests.
- The release build.
- The applicable asset checks.
- The native captures.

Follow [ARCHITECTURE.md](ARCHITECTURE.md), [DESIGN.md](DESIGN.md), and
[AGENT-CONTROL.md](AGENT-CONTROL.md). Keep the public raster-asset rule.

For each quality combination, test the preparation and the active processing
of these cases:

- Drives that are off, zero Mix, and maximum Drive.
- The four master saturation pedals alone and together.
- Sidechain keys.
- Short loops, discontinuous seeks, and source gaps.
- Stem summation.
- A preference change while an old job completes.

Verify that a sample-rate conversion by the device cannot change the selected
internal quality or the musical timing. Run the saved full-quality
artifact fixtures with different preference files, and compare the output
samples and the duration.

Measure an optimized release with the callback harness in
`src/audio/realtime_bench.rs`:

- Include sparse and dense Drive use, a master-heavy case, and a 64-track
  stress case, built as synthetic arrangements.
- Measure starts, seeks, replacements, and continuous playback after all
  relevant lanes have played.
- Report the CPU, the OS, and the device or callback model.
- Report the output rate, the workload, the duration, the mean, p99, maximum,
  and missed deadlines.
- Do the measurement again on a quiet machine to separate sustained overload
  from single scheduling spikes.

Off must have a lower measured CPU cost in a DSP-bound case. Do not claim that
Off makes each project fit a 10 ms deadline. Before you claim release
readiness for a hardware capacity, choose the minimum supported test machine
with the owner.

Listen to the Off-mode tradeoff on bass, bright tones, drums, and dense mixes.
Check clicks, delay alignment, seeks, loop boundaries, and physical playback at
44.1 and 48 kHz. Record the microphone, native-picker, screen-reader, and
clean-machine checks separately as passed, failed, or not available.

## Baseline and scope boundaries

Accepted baseline:

- Separate Drive (`2x` / `Off`) and master (`4x` / `Off`) playback switches.
- Exports always at full quality: `8x` track Drive and `8x` master saturation.
- Audio changes apply only while playback, previews, and recording are
  stopped.
- A supported output buffer target, with truthful reports of the actual
  period.
- No device picker.

Outside the baseline (requires an explicit owner decision before expansion):

- Draft exports.
- Live quality switching.
- The minimum supported performance machine.

Do not infer approval from this specification.
