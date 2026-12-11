# Visualizer backdrop reference

## Contents

- [External owners](#external-owners)
- [Source query](#source-query)
- [Inpaint prompt contract](#inpaint-prompt-contract)
- [Composite script](#composite-script)
- [Coordinate formulas](#coordinate-formulas)
- [Surface map](#surface-map)
- [Resolution and VRAM](#resolution-and-vram)

## External owners

Read these files for authoritative project rules instead of copying them:

- `assets/visualizer/README.md`: runtime asset layout and RGBA mask channel
  contract.
- `ui/src/visualizer/shaders.rs` and `ui/src/visualizer/shaders/presets.rs`:
  `PartyPreset`, `BackdropFiles`, `RealmGate`, `PRESETS`, and `LANDSCAPE_CYCLE`.
- `ui/src/visualizer/backdrop_loader.rs`: vertical flip, matching-size rule,
  and decode tests.
- `docs/architecture/visualizer.md`: picture pipeline, Realm Gate passages,
  and GPU cache limits.
- `docs/DEVELOPMENT.md`: raster asset check and release build commands.

## Source query

Prefer **CC0** or **Public Domain** photos so distributed builds carry zero
attribution burden. Use **CC BY** only when the owner approves attribution in
`assets/visualizer/README.md`.

Use this Python query against the Wikimedia Commons API to find legal
landscape photos at 4K or higher:

```python
import json, urllib.parse, urllib.request

params = {
    "action": "query",
    "format": "json",
    "generator": "search",
    "gsrsearch": "filetype:bitmap mountain valley landscape",
    "gsrnamespace": "6",
    "gsrlimit": "20",
    "prop": "imageinfo",
    "iiprop": "url|size|mime|extmetadata",
}
url = "https://commons.wikimedia.org/w/api.php?" + urllib.parse.urlencode(params)
req = urllib.request.Request(url, headers={"User-Agent": "MixJamTechnoAssets/1.0"})
with urllib.request.urlopen(req, timeout=20) as resp:
    data = json.loads(resp.read().decode("utf-8"))

for page in data.get("query", {}).get("pages", {}).values():
    ii = (page.get("imageinfo") or [{}])[0]
    w, h = ii.get("width", 0), ii.get("height", 0)
    lic = ii.get("extmetadata", {}).get("LicenseShortName", {}).get("value", "")
    if w >= 3840 and h >= 2160 and w > h and any(
        tag in lic.upper() for tag in ("CC0", "PUBLIC DOMAIN", "PD")
    ):
        print(f"{w}x{h} | {lic} | {page.get('title')} | {ii.get('url')}")
```

## Inpaint prompt contract

Give the `image-generator` subagent only the `1024x1024` crop (`crop_orig.png`)
with these rules:

- Keep 1:1 framing, camera angle, color grade, exposure, and lens grain
  identical to `crop_orig.png`.
- Keep the outer 20% border along all four edges completely unchanged.
- Place the archway near the center of the crop, grounded on natural terrain,
  with height around 35% to 45% of the crop.
- Match the scene's light direction, shadow color, snow or moss cover, and
  weathered local material (granite, basalt, ruins, timber, or sci-fi frame).
- Keep the archway interior **unlit** (dark shadow, empty stone frame, or
  natural distant background through the opening). Do not bake in a glow swirl
  or vortex. The live GLSL shader renders the portal glow and wormhole inside
  `RealmGate`.

## Composite script

Use this pattern to align the edited patch, isolate only the archway and
shadow with a smoothed difference mask, and keep untouched 4K pixels
bit-identical:

```python
import numpy as np
from PIL import Image, ImageFilter

orig = Image.open(base_path).convert("RGB")
crop = Image.open(crop_path).convert("RGB")
gen = Image.open(gen_path).convert("RGB")
if gen.size != crop.size:
    gen = gen.resize(crop.size, Image.Resampling.LANCZOS)

a = np.asarray(crop, dtype=np.float32)
b = np.asarray(gen, dtype=np.float32)
H, W = a.shape[:2]

# 1. Align on the untouched outer border ring.
ring = np.zeros((H, W), dtype=bool)
m = 90
ring[:m, :] = True
ring[-m:, :] = True
ring[:, :m] = True
ring[:, -m:] = True

best_err, best_dx, best_dy = 1e18, 0, 0
for dy in range(-8, 9):
    for dx in range(-8, 9):
        ys0, ys1 = max(0, -dy), min(H, H - dy)
        xs0, xs1 = max(0, -dx), min(W, W - dx)
        yt0, yt1 = max(0, dy), min(H, H + dy)
        xt0, xt1 = max(0, dx), min(W, W + dx)
        mask = ring[yt0:yt1, xt0:xt1]
        err = np.abs(a[yt0:yt1, xt0:xt1][mask] - b[ys0:ys1, xs0:xs1][mask]).mean()
        if err < best_err:
            best_err, best_dx, best_dy = err, dx, dy

b_aligned = a.copy()
ys0, ys1 = max(0, -best_dy), min(H, H - best_dy)
xs0, xs1 = max(0, -best_dx), min(W, W - best_dx)
yt0, yt1 = max(0, best_dy), min(H, H + best_dy)
xt0, xt1 = max(0, best_dx), min(W, W + best_dx)
b_aligned[yt0:yt1, xt0:xt1] = b[ys0:ys1, xs0:xs1]

# 2. Isolate only the new structure and shadow with a blurred delta inside ROI.
a_blur = np.asarray(crop.filter(ImageFilter.GaussianBlur(4)), dtype=np.float32)
b_blur = np.asarray(
    Image.fromarray(b_aligned.astype(np.uint8)).filter(ImageFilter.GaussianBlur(4)),
    dtype=np.float32,
)
delta = np.linalg.norm(b_blur - a_blur, axis=2)

edit = (delta > 24.0).astype(np.uint8) * 255
roi = np.zeros((H, W), dtype=bool)
roi[roi_y0:roi_y1, roi_x0:roi_x1] = True
edit[~roi] = 0

mask_im = Image.fromarray(edit, mode="L")
mask_im = mask_im.filter(ImageFilter.MaxFilter(21))
mask_im = mask_im.filter(ImageFilter.GaussianBlur(12))
mask_arr = np.asarray(mask_im, dtype=np.float32) / 255.0
mask_arr[mask_arr < 0.004] = 0.0

# 3. Blend inside mask; copy exact original pixels outside mask.
comp = np.clip(
    a * (1.0 - mask_arr[..., None]) + b_aligned * mask_arr[..., None], 0, 255
).round().astype(np.uint8)
orig_crop = np.asarray(crop, dtype=np.uint8)
comp[mask_arr == 0.0] = orig_crop[mask_arr == 0.0]

orig_arr = np.asarray(orig, dtype=np.uint8)
final_arr = orig_arr.copy()
final_arr[box_y0:box_y1, box_x0:box_x1] = comp
Image.fromarray(final_arr, mode="RGB").save(out_png, optimize=True)
```

Also save a 1:1 close-up that extends at least 100 pixels beyond `(box_x0,
box_y0, box_x1, box_y1)` on every side, and inspect `mask_im` to confirm that
distant texture jitter did not leak into the mask.

## Coordinate formulas

`backdrop_loader.rs` flips each PNG vertically so `uv.y = 0.0` is the bottom
edge and `uv.y = 1.0` is the top edge.

Given an archway opening pixel box `(x0, y0, x1, y1)` in top-left coordinates
on a backdrop of size `(W, H)`:

```text
uv.x   = (x0 + x1) / (2 * W)
uv.y   = 1.0 - (y0 + y1) / (2 * H)
half.x = (x1 - x0) / (2 * H)
half.y = (y1 - y0) / (2 * H)
```

Both `half.x` and `half.y` are measured in **backdrop heights**, not widths.

Common `round` values:

- `[1.0, 0.0]`: round arch top with a flat threshold bottom.
- `[1.0, 1.0]`: circular or oval portal.
- `[0.0, 0.0]`: rectangular doorway.

Confirm that `every_gate_fills_most_of_the_frame_at_the_swap` passes for the
measured `half.y`. Gates with `half.y` between `0.030` and `0.100` zoom
cleanly inside the `FILL_ZOOM` bounds (`2.0` to `12.0`).

## Surface map

`tools/assets/generate-surface-maps.py` writes `<stem>-depth.png`: a
`1920x1080` RGBA8 PNG that the shaders sample as linear data on
`u_depth_map`. The tool reads every preset that has `depth: Some(..)` and a
`gate` from `ui/src/visualizer/shaders/presets.rs`, so it needs no scene table
of its own.

### Setup

- A Python environment with numpy, pillow, scipy, torch, and transformers.
  Keep it out of the repository, for example in a gitignored folder under
  `local-data/`.
- A monocular depth-estimation model in the Hugging Face format that outputs
  relative inverse depth (near is large). Download it once; the tool loads it
  offline. Set its id or folder in `VISUALIZER_DEPTH_MODEL` in `.env.local`,
  or pass `--model`. Check that the model license allows its output in the
  public repository.
- CUDA is optional. On the CPU one scene takes about a minute.

Useful options: `--scenes <stem> ...` limits the run, `--out-dir` writes
somewhere other than `assets/visualizer/` (for a comparison run), and
`--sheets` writes contact sheets of color, depth, normal, and AO to
`tmp/visualizer-backdrop/surface-sheets/`.

### Channel recipe

All work happens at `1920x1080`, in backdrop UV with `y` up.

1. **Depth estimate.** Run the model on the color backdrop scaled to
   `1920x1080` and resize the prediction bicubically. Normalize it between
   the 1st and 99.5th percentiles of the pixels outside a normalized gate
   radius of `1.35`.
2. **`R`, occlusion depth.** Smooth the normalized depth with a self-guided
   filter (radius 5, epsilon `0.0025`) so silhouettes stay sharp and photo
   texture never leaks in. Unless the stem is in `NO_SKY_PIN`, pull pixels
   that mask `R` marks as sky and the model sees as far down to depth 0. Then
   remap with a gamma curve that puts the median depth of the gate rim ring
   (normalized gate radius `1.35` to `2.15`) at `0.5`, and blend the gate and
   its surround (radius below `1.10` to `1.90`) to exactly `0.5`. The gate
   then sits on the middle particle tier.
3. **`G`/`B`, tangent normal X/Y.** Take Sobel slopes of the depth blurred
   with sigma `4.5` (gain 18), add Sobel slopes of the luminance blurred with
   sigma `1.3` (gain `2.2`), normalize with `z = 1`, flatten sky to neutral,
   and encode as `n * 0.5 + 0.5`. `+X` is right and `+Y` is up.
4. **`A`, ambient occlusion.** Multiply a depth cavity term (depth below its
   sigma-18 blur, gain `2.4`, at most `0.55`) by a luminance cavity term
   (luminance below its sigma-10 blur, gain `0.65`, at most `0.25`). Clamp to
   `0.25`–`1.0` and set sky to `1.0`.

### Sky pin

`NO_SKY_PIN` lists scenes whose mask `R` is not open sky (Old Town, Zen
Village) and scenes where the pin flattened real terrain on the skyline
(cavern ceilings, canopies, cliffs, crags). For a new scene, start without an
entry. Add one when the contact sheet shows a ridge, roof, or canopy pressed
flat into the sky.

### Review the contact sheet

- Depth: sky dark, foreground bright, crisp silhouettes, no windows, bricks,
  or timber visible in depth, and a flat mid-gray gate area.
- Normals: neutral lavender-blue on sky, with slopes that follow the terrain.
- AO: white on sky and open ground, darker only in creases and contact
  shadows.

`backdrop_loader.rs` tests that every surface map decodes, and that its
channels have plausible ranges.

## Resolution and VRAM

The standard backdrop target is lossless `3840x2160` (4K, 16:9). Repository
size is not a constraint when you replace low-resolution scenes. Do not
downscale a 4K source to 1440p or 1080p.

The GPU LRU cache holds at most four resident backdrop pairs
(`MAX_RESIDENT_BACKDROPS = 4` in `ui/src/visualizer/party.rs`). At `3840x2160`
RGBA8, four resident pairs use about 265 MB of GPU VRAM. Use `optimize=True`
or `oxipng` to compress final PNG files without a pixel change.
