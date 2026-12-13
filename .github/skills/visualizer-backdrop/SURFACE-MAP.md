# Visualizer surface maps

This file gives step 6 of the [backdrop skill](SKILL.md). The
[generator](../../../tools/assets/generate-surface-maps.py) reads each
calibrated gate with `depth: Some(..)` from
[the preset table](../../../ui/src/visualizer/shaders/presets.rs).
The shader reads `<stem>-depth.png` as linear data on `u_depth_map`.

## Setup

- Use a private Python environment with numpy, pillow, scipy, torch, and
  transformers. Keep it outside version control, for example in `local-data/`.
- Use a local Hugging Face model for monocular depth. It must give relative
  inverse depth. Near objects have larger values.
- Check that the license permits the output in the public repository.
- The model must be available offline. CUDA is optional.

## Generate and inspect

1. Set the model ID or folder with `--model` or `VISUALIZER_DEPTH_MODEL` in
   `.env.local`.
   Completion criterion: The tool can load the model offline.
2. Check the meaning of channel `R` in the semantic mask.
   If it does not mark open sky, add the stem to `NO_SKY_PIN` in the
   generator. Otherwise, start without an entry for a new scene.
   Completion criterion: The generator excludes non-sky masks from sky
   correction.
3. Generate the map and its contact sheet from the project root.

   ~~~powershell
   python tools/assets/generate-surface-maps.py --scenes <stem> --sheets
   ~~~

   For several scenes, give more stems after `--scenes`. For a comparison
   run, use `--out-dir` to keep output separate from `assets/visualizer/`.
   Completion criterion: The tool writes a `1920x1080` RGBA8 surface map.
   It prints the portal depth and channel ranges.
4. Inspect the contact sheet in `tmp/visualizer-backdrop/surface-sheets/`.
   If a ridge, roof, or canopy appears flat against the sky, add the stem to
   `NO_SKY_PIN`. Repeat steps 3 and 4.
   Completion criterion: The sheet meets all the conditions below.

   - Depth has dark sky, bright foreground, sharp silhouettes, and a flat
     mid-gray gate. It has no fine photo texture such as bricks or windows.
   - Normals follow the terrain. Sky is neutral lavender-blue.
   - Ambient occlusion is white on sky and open ground. Only creases and
     contact shadows are darker.

Continue at step 7 of the [backdrop skill](SKILL.md).
`backdrop_loader.rs` tests decoding and channel ranges.

## Channel calculations

The generator works at `1920x1080` in backdrop UV coordinates, with `y` up.
These values describe the generator. Do not maintain a second scene list.

- **Depth estimate**. The model uses the scaled color backdrop.
  The generator resizes the prediction with bicubic interpolation.
  Normalization uses the 1st and 99.5th percentiles outside gate radius `1.35`.
- **R, occlusion depth**. A self-guided filter uses radius 5 and epsilon
  `0.0025` to preserve silhouettes. For scenes outside `NO_SKY_PIN`,
  confident sky pixels approach zero. A gamma curve puts the median gate
  rim depth at `0.5`. The rim spans normalized radii `1.35` to `2.15`.
  Depth is `0.5` through radius `1.10` on the middle particle tier.
  The blend ends at radius `1.90`.
- **G and B, tangent normal X and Y**. Sobel slopes combine blurred depth
  (sigma `4.5`, gain `18`) and luminance (sigma `1.3`, gain `2.2`).
  The generator normalizes with `z = 1` and flattens sky to neutral.
  The encoding is `n * 0.5 + 0.5`. Positive X points right. Positive Y points
  up.
- **A, ambient occlusion**. The generator multiplies two cavity terms.
  Depth below its sigma-18 blur has gain `2.4` and maximum reduction `0.55`.
  Luminance below its sigma-10 blur has gain `0.65` and maximum reduction
  `0.25`.
  The result stays between `0.25` and `1.0`. Sky approaches `1.0`.
