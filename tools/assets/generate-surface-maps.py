"""Generate the 1080p RGBA8 surface maps (`<stem>-depth.png`) of the Visualizer landscape scenes.

Channel R (depth):  self-guided occlusion depth, 0 far and 255 near, for the
                    particle tiers, mist slices and god-ray occlusion. The gate
                    rim sits at mid depth (128).
Channels G, B:      tangent-space surface normal X and Y (+X right, +Y up,
                    neutral 128): macro slope of the depth plus a light
                    luminance micro-relief, for 2D relighting.
Channel A (AO):     multi-scale cavity ambient occlusion, neutral 255 on sky.

The scene list, file names, gate centers and gate half sizes come from
`ui/src/visualizer/shaders/presets.rs`, so calibrate `RealmGate` first.

The tool needs a local monocular depth-estimation model in the Hugging Face
format. Give its id or folder with `--model`, or set VISUALIZER_DEPTH_MODEL in
`.env.local`. The model loads offline only (`local_files_only`): download it
once into the Hugging Face cache or a gitignored folder such as
`local-data/models/`. It runs on CUDA when available, else on the CPU.

Python packages: numpy, pillow, scipy, torch, transformers.
"""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw
from scipy.ndimage import gaussian_filter, sobel, uniform_filter

ROOT = Path(__file__).resolve().parents[2]
ASSETS = ROOT / "assets" / "visualizer"
PRESETS = ROOT / "ui" / "src" / "visualizer" / "shaders" / "presets.rs"
SHEETS = ROOT / "tmp" / "visualizer-backdrop" / "surface-sheets"
MODEL_KEY = "VISUALIZER_DEPTH_MODEL"

OUT_W, OUT_H = 1920, 1080

# Scenes whose mask `R` channel is not open sky (Old Town: mountain mist, Zen
# Village: pond), or where pinning `R` to the far plane flattened real terrain
# (canopy, cliff and crag skylines). Metro Escalator uses R for its ceiling.
# All other scenes pin confident sky pixels in mask `R` to depth 0.
NO_SKY_PIN = {
    "old-town",
    "zen-village",
    "realm-escalators",
    "realm-amber-loop",
    "realm-silver-current",
    "realm-aurora-canyon",
    "realm-azure-cliffs",
    "realm-storm-crag",
    "realm-cyber-canyon",
}

ENTRY = re.compile(
    r'color:\s*"(?P<color>[^"]+)",\s*mask:\s*"(?P<mask>[^"]+)",\s*depth:\s*Some\("(?P<depth>[^"]+)"\)'
    r".*?uv:\s*\[(?P<uv>[^\]]+)\],\s*half:\s*\[(?P<half>[^\]]+)\]",
    re.S,
)


def read_scenes() -> dict[str, dict]:
    """Every preset with a surface map and a gate, keyed by its color-file stem."""
    scenes = {}
    for m in ENTRY.finditer(PRESETS.read_text(encoding="utf-8")):
        stem = m["color"].removesuffix(".png")
        uv = tuple(float(v) for v in m["uv"].split(","))
        half = tuple(float(v) for v in m["half"].split(","))
        scenes[stem] = {
            "color": m["color"],
            "mask": m["mask"],
            "depth": m["depth"],
            "gate_uv": uv,
            "gate_half": half,
            "sky_chan": None if stem in NO_SKY_PIN else 0,
        }
    if not scenes:
        raise SystemExit(f"No preset with a surface map and a gate in {PRESETS}")
    return scenes


def model_id(arg: str | None) -> str:
    if arg:
        return arg
    sys.path.insert(0, str(ROOT / "tools" / "song"))
    import env  # noqa: E402 - the shared .env.local reader

    return env.require(MODEL_KEY)


def smoothstep(edge0: float, edge1: float, x: np.ndarray) -> np.ndarray:
    t = np.clip((x - edge0) / max(edge1 - edge0, 1e-6), 0.0, 1.0)
    return t * t * (3.0 - 2.0 * t)


def remap_portal_plane(depth: np.ndarray, d_gate: float) -> np.ndarray:
    """A gamma curve that moves the gate rim depth to 0.5."""
    d_gate = float(np.clip(d_gate, 0.15, 0.85))
    p = np.log(0.5) / np.log(d_gate)
    return np.power(np.clip(depth, 0.0, 1.0), p)


def self_guided_filter(src: np.ndarray, radius: int, eps: float) -> np.ndarray:
    """Edge-preserving smoothing guided by the depth itself, so silhouettes stay
    sharp and no window, timber or brick contrast of the photo leaks into depth."""
    k = 2 * radius + 1
    mean_i = uniform_filter(src, size=k, mode="nearest")
    mean_ii = uniform_filter(src * src, size=k, mode="nearest")
    var_i = np.maximum(mean_ii - mean_i * mean_i, 0.0)
    a = var_i / (var_i + eps)
    b = mean_i - a * mean_i
    mean_a = uniform_filter(a, size=k, mode="nearest")
    mean_b = uniform_filter(b, size=k, mode="nearest")
    return np.clip(mean_a * src + mean_b, 0.0, 1.0)


def mask_channel(mask_path: Path, chan: int) -> np.ndarray:
    ch = Image.open(mask_path).convert("RGBA").split()[chan]
    return np.asarray(ch.resize((OUT_W, OUT_H), Image.Resampling.BILINEAR), dtype=np.float32) / 255.0


def build_surface_map(model, processor, device: str, scene: dict) -> tuple[Image.Image, dict[str, float]]:
    import torch

    rgb_hd = Image.open(ASSETS / scene["color"]).convert("RGB").resize((OUT_W, OUT_H), Image.Resampling.LANCZOS)
    sky_chan = scene["sky_chan"]
    sky_mask = mask_channel(ASSETS / scene["mask"], sky_chan) if sky_chan is not None else None

    inputs = processor(images=rgb_hd, return_tensors="pt").to(device)
    with torch.no_grad():
        pred = model(**inputs).predicted_depth
        pred = torch.nn.functional.interpolate(
            pred.unsqueeze(1), size=(OUT_H, OUT_W), mode="bicubic", align_corners=False
        ).squeeze()
    raw = pred.detach().cpu().numpy().astype(np.float32)

    # Backdrop UV with y up, as the shaders see it after the loader's flip.
    xs = (np.arange(OUT_W, dtype=np.float32) + 0.5) / OUT_W
    ys = 1.0 - (np.arange(OUT_H, dtype=np.float32) + 0.5) / OUT_H
    ux, uy = np.meshgrid(xs, ys)
    aspect = OUT_W / OUT_H

    gx, gy = scene["gate_uv"]
    hw, hh = scene["gate_half"]
    dx = (ux - gx) * aspect
    dy = uy - gy
    rn = np.sqrt((dx / max(hw, 1e-4)) ** 2 + (dy / max(hh, 1e-4)) ** 2)

    # Normalize depth outside the painted portal ring so a sky-backed ring
    # never dominates the upper percentile and crushes the rest of the scene.
    scene_raw = raw[rn > 1.35] if np.any(rn > 1.35) else raw
    lo = float(np.percentile(scene_raw, 1.0))
    hi = float(np.percentile(scene_raw, 99.5))
    norm = np.clip((raw - lo) / max(hi - lo, 1e-5), 0.0, 1.0)

    # R: occlusion depth. Pin confident sky to the far plane.
    occ = self_guided_filter(norm, radius=5, eps=0.0025)
    sky_pin = None
    if sky_mask is not None and float(sky_mask.max()) > 0.2:
        raw_is_sky = 1.0 - smoothstep(0.06, 0.18, norm)
        sky_pin = smoothstep(0.40, 0.85, sky_mask) * raw_is_sky
        occ = np.clip(occ * (1.0 - 0.98 * sky_pin), 0.0, 1.0)

    # Put the gate surround at mid depth, and lock the gate and its surround to 0.5.
    rim_sel = (rn >= 1.35) & (rn <= 2.15)
    d_gate = float(np.median(occ[rim_sel])) if np.any(rim_sel) else 0.5
    occ = remap_portal_plane(occ, d_gate)
    lock_occ = 1.0 - smoothstep(1.10, 1.90, rn)
    occ = occ * (1.0 - lock_occ) + 0.50 * lock_occ

    # G, B: macro slope of the smoothed depth plus a light luminance micro-relief.
    occ_smooth = gaussian_filter(occ, sigma=4.5, mode="nearest")
    nx_macro = -(sobel(occ_smooth, axis=1) / 8.0) * 18.0
    ny_macro = (sobel(occ_smooth, axis=0) / 8.0) * 18.0

    luma = (np.asarray(rgb_hd, dtype=np.float32) / 255.0) @ np.array([0.2126, 0.7152, 0.0722], dtype=np.float32)
    luma_s = gaussian_filter(luma, sigma=1.3, mode="nearest")
    nx_micro = -(sobel(luma_s, axis=1) / 8.0) * 2.2
    ny_micro = (sobel(luma_s, axis=0) / 8.0) * 2.2

    nx = nx_macro + nx_micro
    ny = ny_macro + ny_micro
    n_len = np.sqrt(nx * nx + ny * ny + 1.0 + 1e-6)
    nx /= n_len
    ny /= n_len

    sky_flat = sky_pin if sky_pin is not None else (1.0 - smoothstep(0.03, 0.12, occ))
    nx = nx * (1.0 - sky_flat)
    ny = ny * (1.0 - sky_flat)

    # A: depth cavities times luminance cavities, neutral on sky.
    local_d = gaussian_filter(occ, sigma=18.0, mode="nearest")
    depth_ao = 1.0 - np.clip((local_d - occ) * 2.4, 0.0, 0.55)
    luma_m = gaussian_filter(luma, sigma=10.0, mode="nearest")
    luma_ao = 1.0 - np.clip((luma_m - luma) * 0.65, 0.0, 0.25)
    ao = np.clip(depth_ao * luma_ao, 0.25, 1.0)
    ao = ao * (1.0 - sky_flat) + sky_flat

    def u8(x: np.ndarray) -> np.ndarray:
        return np.clip(np.round(x * 255.0), 0, 255).astype(np.uint8)

    occ_u8 = u8(occ)
    nx_u8 = u8(np.clip(nx * 0.5 + 0.5, 0.0, 1.0))
    ny_u8 = u8(np.clip(ny * 0.5 + 0.5, 0.0, 1.0))
    ao_u8 = u8(ao)
    rgba = np.stack([occ_u8, nx_u8, ny_u8, ao_u8], axis=-1)

    stats = {
        "portal": float(np.median(occ[rn <= 0.8])),
        "nx_mean": float(nx_u8.mean()),
        "ny_mean": float(ny_u8.mean()),
        "ao_min": float(ao_u8.min()),
        "ao_max": float(ao_u8.max()),
    }
    return Image.fromarray(rgba, mode="RGBA"), stats


def write_sheets(scenes: dict[str, dict], out_dir: Path, sheets_dir: Path) -> None:
    """Contact sheets: color, depth, normal (as RGB) and AO side by side, 7 scenes a sheet."""
    sheets_dir.mkdir(parents=True, exist_ok=True)
    pw, ph = 360, 202
    keys = list(scenes)
    for idx in range(0, len(keys), 7):
        batch = keys[idx : idx + 7]
        canvas = Image.new("RGB", (pw * 4, ph * len(batch)), (15, 15, 18))
        draw = ImageDraw.Draw(canvas)
        for row, key in enumerate(batch):
            scene = scenes[key]
            color = Image.open(ASSETS / scene["color"]).convert("RGB").resize((pw, ph), Image.Resampling.BILINEAR)
            r_ch, g_ch, b_ch, a_ch = Image.open(out_dir / scene["depth"]).convert("RGBA").split()
            small = [c.resize((pw, ph), Image.Resampling.BILINEAR) for c in (g_ch, b_ch)]
            nx = np.asarray(small[0], dtype=np.float32) / 255.0 * 2.0 - 1.0
            ny = np.asarray(small[1], dtype=np.float32) / 255.0 * 2.0 - 1.0
            nz = np.sqrt(np.maximum(0.06, 1.0 - nx * nx - ny * ny))
            normal = np.stack([nx, ny, nz], axis=-1) * 0.5 + 0.5
            y0 = row * ph
            canvas.paste(color, (0, y0))
            canvas.paste(r_ch.convert("RGB").resize((pw, ph), Image.Resampling.BILINEAR), (pw, y0))
            canvas.paste(Image.fromarray(np.clip(normal * 255.0, 0, 255).astype(np.uint8), mode="RGB"), (pw * 2, y0))
            canvas.paste(a_ch.convert("RGB").resize((pw, ph), Image.Resampling.BILINEAR), (pw * 3, y0))
            draw.rectangle([4, y0 + 4, 240, y0 + 22], fill=(0, 0, 0))
            draw.text((8, y0 + 7), key, fill=(220, 255, 180))
        canvas.save(sheets_dir / f"surface-sheet-{idx // 7 + 1}.jpg", quality=88)


def main() -> None:
    scenes = read_scenes()
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--model", help=f"model id or folder; default: {MODEL_KEY} from .env.local")
    parser.add_argument("--scenes", nargs="+", choices=list(scenes), help="color-file stems; default: all")
    parser.add_argument("--out-dir", type=Path, default=ASSETS, help="where the maps go; default: assets/visualizer")
    parser.add_argument("--sheets", action="store_true", help="also write contact sheets for visual review")
    parser.add_argument("--sheets-dir", type=Path, default=SHEETS)
    args = parser.parse_args()

    import torch
    from transformers import AutoImageProcessor, AutoModelForDepthEstimation

    model_name = model_id(args.model)
    device = "cuda" if torch.cuda.is_available() else "cpu"
    print(f"Loading the depth model on {device} ...")
    processor = AutoImageProcessor.from_pretrained(model_name, local_files_only=True)
    model = AutoModelForDepthEstimation.from_pretrained(model_name, local_files_only=True).to(device).eval()

    chosen = {key: scenes[key] for key in (args.scenes or scenes)}
    args.out_dir.mkdir(parents=True, exist_ok=True)
    for key, scene in chosen.items():
        image, stats = build_surface_map(model, processor, device, scene)
        out_path = args.out_dir / scene["depth"]
        image.save(out_path, optimize=True)
        print(
            f"  {key:24s} -> {out_path.name:34s} portal={stats['portal']:.3f} "
            f"n=({stats['nx_mean']:.1f},{stats['ny_mean']:.1f}) ao=[{stats['ao_min']:.0f},{stats['ao_max']:.0f}]"
        )
    if args.sheets:
        write_sheets(chosen, args.out_dir, args.sheets_dir)
        print(f"Contact sheets in {args.sheets_dir}")


if __name__ == "__main__":
    main()
