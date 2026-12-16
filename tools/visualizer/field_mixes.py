"""Prepare extra field examples over music from the existing training split."""
import argparse
import json
from pathlib import Path
import wave

import numpy as np

from augment_audio import mix, music_crops, read_crop, views
from collect_audio import source_hash
from train_director import EVENTS, paired_crops


def training_fields(manifest):
    families = {}
    seen = set()
    for row in manifest:
        family, split = row["family"], row["split"]
        if split not in ("train", "test") or families.setdefault(family, split) != split:
            raise ValueError(f"Check the split for recording family {family}.")
        if row["key"] in seen or row["label"] not in EVENTS[:3]:
            raise ValueError("Check for duplicate recordings or invalid field labels.")
        seen.add(row["key"])
        if split == "train":
            yield row


def field_views(row, beds, rng):
    key, label = row["key"], row["label"]
    with wave.open(row["source"]) as wav:
        if source_hash(wav) != key:
            raise ValueError(f"Recording does not match the PCM hash {key}.")
        rate = wav.getframerate()
        total = wav.getnframes()
        size = min(total, 4 * rate)
        if size < 1024:
            raise ValueError(f"Recording {key} is too short.")
        count = max(1, min(6, total // size))
        for i, offset in enumerate(np.linspace(0, total - size, count, dtype=int)):
            pcm = read_crop(wav, int(offset), size)
            # The original field collector already included these dry crops.
            if offset not in row.get("offsets", []):
                yield from views(pcm, rate, label, key)
            bed, bed_rate, _ = beds[rng.integers(len(beds))]
            mixed = mix(pcm, rate, bed, bed_rate, (9, 6, 3)[i % 3])
            if mixed is not None:
                yield from views(mixed, bed_rate, label, key)


def prepare(data, files, manifest):
    music = set(data["group"][(data["split"] == "train") & (data["y"] == "music")])
    beds = list(music_crops(files, set()))
    if not beds or any(key not in music for _, _, key in beds):
        raise ValueError("Use full four-second music crops from the training split.")
    rng = np.random.default_rng(6928)
    rows = [crop for row in training_fields(manifest) for crop in field_views(row, beds, rng)]
    if not rows:
        raise ValueError("Supply at least one usable field recording.")
    extra = {key: np.asarray(values) for key, values in
             zip(["x", "y", "group", "split"], zip(*rows), strict=True)}
    paired_crops(data, extra)
    return extra


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("audio", type=Path)
    parser.add_argument("music", type=Path)
    parser.add_argument("fields", type=Path)
    parser.add_argument("out", type=Path)
    args = parser.parse_args()
    files = json.loads(args.music.read_text(encoding="utf-8-sig"))
    manifest = json.loads(args.fields.read_text(encoding="utf-8-sig"))
    with np.load(args.audio, allow_pickle=False) as data:
        extra = prepare(dict(data), files, manifest)
    with args.out.open("xb") as file:
        np.savez(file, **extra)
    print(len(extra["x"]), "field crops from", len(set(extra["group"])), "training recordings")


if __name__ == "__main__":
    main()
