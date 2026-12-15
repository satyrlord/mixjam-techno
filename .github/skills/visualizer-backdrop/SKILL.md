---
name: visualizer-backdrop
description: >
  Build or replace a Visualizer landscape backdrop with a legal 4K image,
  a Realm Gate, an RGBA semantic mask, and an RGBA surface map.
---

# Visualizer landscape backdrops

This skill produces one legal 4K landscape backdrop set in
`assets/visualizer/`: one lossless `3840x2160` color PNG (`<stem>.png`), one
matching RGBA semantic mask (`<stem>-mask.png`), and one `1920x1080` RGBA8
surface map (`<stem>-depth.png`). It also calibrates `RealmGate` and updates
preset records.

Read the [asset contract](../../../assets/visualizer/README.md) for gate
placement and channel meanings. For source queries, gate measurements, or
video memory estimates, read [REFERENCE.md](REFERENCE.md).

## Branches

| Request | Branch | Differences |
| --- | --- | --- |
| Replace a current landscape preset | Replace | Follow steps 1 to 9. Remove replaced artwork and legacy IP names. |
| Add a new landscape preset | Add | Follow steps 1 to 9. Update the preset count and cycles. |
| Add a gate to a local photo from the owner | Local photo | Skip web search in step 1. |
| Replace several presets in one pass | Batch | Run steps 1 to 6 for each scene. Run steps 7 to 9 once. |
| Rebuild surface maps only | Surface map | Do steps 6 to 9. Keep the existing color images, masks, and gate settings. |

## Step 1: Prepare the 4K base landscape

1. Confirm the target preset slot and asset stem. The standard output size is
   `3840x2160` (16:9) for maximum zoom clarity.
   Completion criterion: The target stem and `3840x2160` size are recorded.
2. For a web source, find a photo at or above `3840x2160` with a verified CC0
   or Public Domain license. Use the Source query section of
   [REFERENCE.md](REFERENCE.md). Use a CC BY photo only when the owner
   approves attribution.
   Completion criterion: The source URL, author, license, and native size are
   recorded.
3. Crop the source photo to exact `3840x2160` without upscaling. Save it to
   `tmp/visualizer-backdrop/<stem>/base.png`.
   Completion criterion: `base.png` exists at exact `3840x2160`.
4. Select a gate position on `base.png`. Prefer an existing opening.
   On open ground or water, the shader can create the gate at ignition.
   Completion criterion: The gate has a clear margin on all four sides.
5. If the scene needs a painted archway, continue at step 2. Otherwise,
   copy `base.png` to `assets/visualizer/<stem>.png` and continue at step 4.
   Completion criterion: The unchanged photo is in place or you selected the
   archway procedure.

## Step 2: Crop and paint the unlit archway

Do not send the full landscape to the generator. It reduces the resolution
and changes areas outside the archway.

1. Crop a native `1024x1024` patch around the chosen spot. Save it to
   `tmp/visualizer-backdrop/<stem>/crop_orig.png`.
   Completion criterion: `crop_orig.png` is `1024x1024` and matches `base.png`
   pixels inside the crop box.
2. Inspect `crop_orig.png` visually.
   Completion criterion: The planned archway stays inside the middle 60% of
   the patch with an unobstructed 20% border.
3. Give `crop_orig.png` to the `image-generator` subagent if available.
   Otherwise, use the image generator directly. Follow the Inpaint prompt
   contract in [REFERENCE.md](REFERENCE.md).
   Completion criterion: The edited patch has an unlit archway.
4. Inspect the edited patch and measure its pixel size. If the archway touches
   the outer border, shows a baked-in vortex, or breaks perspective,
   regenerate before step 3.
   Completion criterion: The archway matches the scene terrain, light, and
   grain with clean borders.

## Step 3: Composite onto the untouched 4K base

1. Align the edited patch to `crop_orig.png` on the untouched border ring. Use
   the Composite script section of [REFERENCE.md](REFERENCE.md).
   Completion criterion: The best integer shift `(dx, dy)` and border mean
   error are measured.
2. Build a soft mask from the smoothed color difference restricted to the
   archway, its cast shadow, and its ground contact.
   Completion criterion: The mask is zero along the outer crop edge and covers
   only the new structure and shadow.
3. Blend only the masked region onto `base.png`, and copy exact original
   pixels wherever the mask is zero. Save the result to
   `assets/visualizer/<stem>.png`.
   Completion criterion: `assets/visualizer/<stem>.png` is `3840x2160`, and
   more than 90% of pixels are bit-identical to `base.png`.
4. Save a full preview and a 1:1 close-up past the crop box. Inspect both
   images visually.
   Completion criterion: Both images show no visible seam, halo, or color step.

## Step 4: Build the RGBA semantic mask

1. Read the channel table in `assets/visualizer/README.md` for the preset
   group.
   Completion criterion: You know the exact meaning of `R`, `G`, `B`, and `A`
   for this scene.
2. Generate `assets/visualizer/<stem>-mask.png` at exact `3840x2160` to match
   `assets/visualizer/<stem>.png`.
   Completion criterion: Both PNGs are `3840x2160`, and the mask has non-zero
   alpha and channel data.
3. Overlay each mask channel on `assets/visualizer/<stem>.png` in `tmp/` and
   inspect each overlay visually.
   Preserve motion masks where the shader creates the gate at ignition.
   Completion criterion: Each channel aligns with its scene features.

## Step 5: Calibrate `RealmGate` and update records

1. Measure the gate opening or target area on `assets/visualizer/<stem>.png`.
   Compute `uv`, `half`, and `round` with the Coordinate formulas section of
   [REFERENCE.md](REFERENCE.md).
   Completion criterion: All `RealmGate` coordinates come from pixel
   measurements.
2. Update the `PartyPreset` entry (`name`, `backdrop`, `gate`) in
   `ui/src/visualizer/shaders/presets.rs`. Set `depth: Some("<stem>-depth.png")`
   in `BackdropFiles`. For the `Replace` branch, delete the old backdrop files
   and replace legacy IP names. For the `Add` branch, update
   `VISUALIZER_PRESETS` in `src/options.rs`. Update `LANDSCAPE_CYCLE` and
   the thematic Voyage in `ui/src/visualizer/shaders.rs`. Keep existing IDs
   stable. The `u128` preset masks in `ui/src/visualizer/shaders.rs` hold at
   most 128 presets.
   Completion criterion: Code references `<stem>.png`, `<stem>-mask.png`,
   `<stem>-depth.png`, and the measured `RealmGate`.
3. Update the scene profile in `assets/visualizer/scene-tags.json`.
   Completion criterion: Each landscape stem has one profile.
4. Record the file name, license, author, and source URL in `CREDITS.md` and
   `assets/visualizer/README.md`. Update changed preset names in
   `docs/design/components-visualizer.md`, `docs/user-guide/visualizer.md`,
   and `ui/src/help/content.rs`.
   Completion criterion: Every edited file agrees on the preset name, file
   paths, and license record.

## Step 6: Generate the surface map

After gate calibration, use [SURFACE-MAP.md](SURFACE-MAP.md) for setup,
generation, and inspection. The generator reads the gate from `presets.rs`.
Completion criterion: Each affected scene has a verified `1920x1080` RGBA8
surface map and a contact sheet.

## Step 7: Check raster rules and PNG quality

1. Run `python tools/assets/check-raster-assets.py`.
   Completion criterion: The check prints `PASS` with zero SVG findings.
2. Verify the three PNG files in `assets/visualizer/`.
   The color image and mask must decode at `3840x2160`.
   The surface map must decode as `1920x1080` RGBA.
   Optimize only the changed PNG files. Keep each pixel unchanged.
   Completion criterion: All three PNGs stay lossless at their exact sizes.

## Step 8: Verify code, tests, and zoom motion

1. Run the Visualizer tests from the project root.

   ~~~powershell
   .\tools\runtime\cargo.ps1 -CargoArguments @('test','-p','mixjam-ui','--locked','visualizer')
   ~~~

   Completion criterion: All visualizer tests pass, including
   `backdrop_and_mask_assets_decode_with_matching_sizes`,
   `every_gate_fills_most_of_the_frame_at_the_swap`, and
   `a_narrow_window_keeps_each_resting_gate_on_screen`.
2. Run `npm run lint:md` and `python tools/check-markdown-links.py`.
   Completion criterion: Both checks report zero issues.
3. Build the release executable with
   `.\tools\runtime\cargo.ps1 build --release --locked`.
   Completion criterion: The release executable builds cleanly.
4. Check the preset in the built application with `operate-app`, or run
   `export_video` across one exit and entry. Inspect the frames visually.
   Completion criterion: Still, glow, entry, and exit frames align cleanly
   with the selected gate.

## Step 9: Remove temporary files

1. Follow the [cleanup rules](../clean-workspace/SKILL.md) for the files
   from this run in `tmp/visualizer-backdrop/<stem>/`, the contact sheets,
   and verification previews.
   Completion criterion: You removed only obsolete files from this run.
2. Run `git status --short`.
   Completion criterion: Only intended asset, code, and documentation files
   appear as changed.

## Completion criterion

The work is complete when these conditions are true:

- `assets/visualizer/<stem>.png` and `assets/visualizer/<stem>-mask.png` exist
  as lossless `3840x2160` PNGs with verified license provenance.
- `assets/visualizer/<stem>-depth.png` exists as a `1920x1080` RGBA surface
  map from `tools/assets/generate-surface-maps.py`.
- For a painted archway, more than 90% of the color pixels match the 4K
  base exactly. For other gates, all color pixels match the base.
- For a surface map rebuild, the color image and mask stay unchanged.
- `RealmGate` aligns visually with the selected gate during still, glow,
  entry, and exit frames.
- Asset, Markdown, Visualizer test, and release build checks pass.
- The report identifies any retained temporary files and their purpose.
