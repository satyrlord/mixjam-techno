---
name: visualizer-backdrop
description: >
  Build or replace a Visualizer landscape backdrop with a legal 4K photo, a
  crop-and-composite Realm Gate archway, an RGBA semantic mask, an RGBA
  surface map, and calibrated shader metadata.
---

# Visualizer landscape backdrops

This skill produces one legal 4K landscape backdrop set in
`assets/visualizer/`: one lossless `3840x2160` color PNG (`<stem>.png`), one
matching RGBA semantic mask (`<stem>-mask.png`), and one `1920x1080` RGBA8
surface map (`<stem>-depth.png`). It also calibrates `RealmGate` and updates
preset records.

Read [REFERENCE.md](REFERENCE.md) for source queries, inpaint prompt rules,
the composite script, coordinate formulas, and VRAM notes. Read
`assets/visualizer/README.md` for the RGBA channel contract of each scene
group.

Do not pass a full 4K landscape straight into the image generator. The
generator downscales the full frame and alters untouched areas. Crop a native
patch, edit only the patch, and composite only the archway onto the untouched
4K base.

## Branches

| Request | Branch | Differences |
| --- | --- | --- |
| Replace a current landscape preset | Replace | Run all steps. Delete replaced artwork and legacy IP names. |
| Add a new landscape preset | Add | Run all steps. Update `VISUALIZER_PRESETS` and `LANDSCAPE_CYCLE`. |
| Add a gate to a local photo from the owner | Local photo | Skip web search in step 1. |
| Replace several presets in one pass | Batch | Run steps 1 to 6 for each scene. Run steps 7 to 9 once. |
| Rebuild surface maps only | Surface map | Run step 6, then steps 7 to 9. |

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
4. Inspect `base.png` visually and pick a grounded spot for the archway away
   from the frame edges.
   Completion criterion: The gate center leaves clear margin on all four
   sides.

## Step 2: Crop and paint the unlit archway

1. Crop a native `1024x1024` patch around the chosen spot. Save it to
   `tmp/visualizer-backdrop/<stem>/crop_orig.png`.
   Completion criterion: `crop_orig.png` is `1024x1024` and matches `base.png`
   pixels inside the crop box.
2. Inspect `crop_orig.png` visually.
   Completion criterion: The planned archway stays inside the middle 60% of
   the patch with an unobstructed 20% border.
3. Invoke the `image-generator` subagent on `crop_orig.png` with the rules in
   the Inpaint prompt contract section of [REFERENCE.md](REFERENCE.md). Paint
   an unlit dark archway interior instead of a baked-in vortex.
   Completion criterion: The subagent returns an edited patch file.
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
   Completion criterion: Sky, water or emitters, archway opening, and depth
   align with the color backdrop.

## Step 5: Calibrate `RealmGate` and update records

1. Measure the painted archway opening on `assets/visualizer/<stem>.png`.
   Compute `uv`, `half`, and `round` with the Coordinate formulas section of
   [REFERENCE.md](REFERENCE.md).
   Completion criterion: All `RealmGate` coordinates come from pixel
   measurements.
2. Update the `PartyPreset` entry (`name`, `backdrop`, `gate`) in
   `ui/src/visualizer/shaders/presets.rs`. Set `depth: Some("<stem>-depth.png")`
   in `BackdropFiles`. For the `Replace` branch, delete the old backdrop files
   and replace legacy IP names. For the `Add` branch, update
   `VISUALIZER_PRESETS` and `LANDSCAPE_CYCLE` in `ui/src/visualizer/shaders.rs`.
   Completion criterion: Code references `<stem>.png`, `<stem>-mask.png`,
   `<stem>-depth.png`, and the measured `RealmGate`.
3. Record the file name, license, author, and source URL in `CREDITS.md` and
   `assets/visualizer/README.md`. Update changed preset names in
   `docs/design/components-visualizer.md`, `docs/user-guide/visualizer.md`,
   and `ui/src/help/content.rs`.
   Completion criterion: Every edited file agrees on the preset name, file
   paths, and license record.

## Step 6: Generate the surface map

Generate the surface map after the gate is calibrated, because the tool reads
the gate from `presets.rs`. Read the Surface map section of
[REFERENCE.md](REFERENCE.md) for the setup, channel recipe, and sky-pin list.

1. Confirm that a local depth-estimation model is set in `--model` or in
   `VISUALIZER_DEPTH_MODEL` in `.env.local`, and that the Python environment
   has the packages that the tool names.
   Completion criterion: The tool loads the model offline.
2. Decide whether mask `R` is open sky that the tool may pin to the far plane.
   If not, add the stem to `NO_SKY_PIN` in
   `tools/assets/generate-surface-maps.py`.
   Completion criterion: The sky-pin choice for `<stem>` is recorded in the
   tool.
3. Generate the map and its contact sheet from the project root:

   ~~~powershell
   python tools/assets/generate-surface-maps.py --scenes <stem> --sheets
   ~~~

   Completion criterion: `assets/visualizer/<stem>-depth.png` is a
   `1920x1080` RGBA PNG, and the tool prints the portal depth and channel
   ranges.
4. Inspect the contact sheet in `tmp/visualizer-backdrop/surface-sheets/`.
   Completion criterion: Depth is dark on sky and bright on the foreground,
   silhouettes are crisp with no photo texture in depth, the gate area is
   mid gray, normals are flat on sky, and AO darkens only creases.

## Step 7: Check raster rules and PNG quality

1. Run `python tools/assets/check-raster-assets.py`.
   Completion criterion: The check prints `PASS` with zero SVG findings.
2. Verify that `assets/visualizer/<stem>.png` and
   `assets/visualizer/<stem>-mask.png` decode as lossless `3840x2160` PNGs,
   and that `assets/visualizer/<stem>-depth.png` decodes as a `1920x1080`
   RGBA PNG. Optimize lossless PNG compression without a pixel change.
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
   with the painted archway.

## Step 9: Remove temporary files

1. Delete `tmp/visualizer-backdrop/<stem>/`, the contact sheets, and any
   verification previews from this run.
   Completion criterion: No temporary scratch files from this run remain in
   `tmp/`.
2. Run `git status --short`.
   Completion criterion: Only intended asset, code, and documentation files
   appear as changed.

## Completion criterion

The work is complete when these conditions are true:

- `assets/visualizer/<stem>.png` and `assets/visualizer/<stem>-mask.png` exist
  as lossless `3840x2160` PNGs with verified license provenance.
- `assets/visualizer/<stem>-depth.png` exists as a `1920x1080` RGBA surface
  map from `tools/assets/generate-surface-maps.py`.
- More than 90% of `assets/visualizer/<stem>.png` pixels stay bit-identical to
  the untouched 4K base.
- `RealmGate` aligns visually with the painted archway during still, glow,
  entry, and exit frames.
- Asset, Markdown, Visualizer test, and release build checks pass.
- Temporary scratch files in `tmp/visualizer-backdrop/` are deleted.
