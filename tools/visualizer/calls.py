"""Learn how quiet calls change over time in mixed recordings."""
import json
from math import gcd
from pathlib import Path
import wave

import numpy as np
from scipy.ndimage import uniform_filter1d
from scipy.optimize import minimize
from scipy.signal import resample_poly
from scipy.special import expit

from collect_audio import source_hash

EDGES = (1500, 3200, 5000, 7500, 10500)
RATES = (44100, 48000)
CROPS = {"nature": 14, "music": 1, "urban": 3, "water": 3}
FEATURES = 104


def band_features(level, contrast):
    """Match the native director. Each row is a time step, each column a frequency."""
    mean = level.mean(axis=1)
    top = level.max(axis=1)
    high = contrast.max(axis=1)
    movement = np.abs(np.diff(contrast, axis=0))
    stationary = np.minimum(contrast[1:], contrast[:-1])
    rising = np.minimum(contrast[1:, 1:], contrast[:-1, :-1])
    falling = np.minimum(contrast[1:, :-1], contrast[:-1, 1:])
    drift = np.maximum(rising, falling)
    average = level.mean(axis=0)
    spread = level.std(axis=0)
    floor = average - spread
    return [
        mean.mean(), mean.std(), top.mean(), top.std(),
        high.mean(), high.std(), high.max(), np.sqrt((contrast**2).mean(axis=0)).std(),
        contrast.mean(axis=0).max(), contrast.std(axis=0).max(),
        movement.mean(), movement.mean(axis=0).max(),
        stationary.max(axis=1).mean(), drift.max(axis=1).mean(),
        np.abs(np.diff(mean)).mean(), average.std(), spread.mean(),
        np.abs(contrast[4:] - contrast[:-4]).mean(),
        np.abs(contrast[12:] - contrast[:-12]).mean(),
        (contrast > 12).mean(), (contrast > 18).mean(),
        floor.max(), floor.std(), average.max(), spread.min(), spread.std(),
    ]


def describe(pcm, rate):
    """Describe a four-second recording at a supported analysis rate."""
    if rate not in RATES or len(pcm) != 4 * rate or not np.isfinite(pcm).all():
        return None
    size = 1024
    count = 160
    starts = np.arange(count) * (len(pcm) - size) // (count - 1)
    frames = pcm[starts[:, None] + np.arange(size)] * np.hanning(size)
    spectrum = np.abs(np.fft.rfft(frames))
    peak = spectrum.max()
    if not np.isfinite(peak) or peak < .001:
        return None
    db = 20 * np.log10(np.maximum(spectrum / peak, 1e-5))
    contrast = np.clip(db - uniform_filter1d(db, 17, axis=1), 0, 30)
    bounds = np.ceil(np.array(EDGES) * size / rate).astype(int)
    return np.array([value for lo, hi in zip(bounds, bounds[1:])
                     for value in band_features(db[:, lo:hi], contrast[:, lo:hi])])


def checked_sources(data, rows):
    """Use only previously assigned training recordings, including the music beds."""
    pairs = set(zip(data["group"], data["y"], strict=True))
    if len(pairs) != len(set(data["group"])):
        raise ValueError("Check the training split, duplicate recordings and sound labels.")
    allowed = dict(pairs)
    reserved = set(data["group"][data["split"] != "train"])
    for row in rows:
        key, label = row["key"], row["label"]
        expected = "music" if label == "bed" else label
        if expected not in CROPS or key in reserved or allowed.get(key) != expected:
            raise ValueError("Check the training split, duplicate recordings and sound labels.")
        with wave.open(row["wav"]) as wav:
            if source_hash(wav) != key:
                raise ValueError(f"The PCM hash has changed for recording {key}.")
        reserved.add(key)
    if {r["label"] for r in rows} != {*CROPS, "bed"}:
        raise ValueError("Supply all four sound classes and training music beds.")
    return rows


def convert(pcm, rate, target):
    if rate == target:
        return pcm
    divisor = gcd(rate, target)
    return resample_poly(pcm, target // divisor, rate // divisor)


def examples(rows):
    from augment_audio import mix, music_crops, read_crop

    rng = np.random.default_rng(832)
    beds = [(x, rate) for x, rate, _ in
            music_crops([r["wav"] for r in rows if r["label"] == "bed"], set())
            if np.mean(x*x) > 1e-8]
    if not beds:
        raise ValueError("Supply music with a full four-second excerpt.")
    for i, (x, rate) in enumerate(beds):
        target = RATES[i % 2]
        yield convert(x, rate, target), target, "bed", None
    for row in rows:
        label = row["label"]
        if label == "bed":
            continue
        with wave.open(row["wav"]) as wav:
            rate, frames = wav.getframerate(), wav.getnframes()
            for _ in range(CROPS[label]):
                start = int(rng.integers(max(1, frames - 4*rate + 1)))
                x = read_crop(wav, start, min(frames, 4*rate))
                if len(x) < 1024 or np.mean(x*x) < 1e-10:
                    continue
                target = int(rng.choice(RATES))
                dry = convert(np.resize(x, 4*rate), rate, target)
                yield dry, target, label, None
                levels = (0, -6, -12, -15) if label == "nature" else (-3, -9)
                for db in levels:
                    bed, br = beds[rng.integers(len(beds))]
                    music = convert(bed, br, target)
                    mixed = mix(dry, target, music, target, db)
                    if mixed is not None:
                        yield mixed, target, label, db


def fit(x, labels):
    """Regularized logistic output. Give extra weight to clean instruments and songs."""
    if x.shape != (len(labels), FEATURES) or not np.isfinite(x).all():
        raise ValueError("Supply 104 finite temporal features per example.")
    if set(labels) != {*CROPS, "bed"}:
        raise ValueError("Check the temporal training labels.")
    center = x.mean(axis=0)
    scale = x.std(axis=0).clip(.0001)
    z = np.column_stack([np.clip((x-center)/scale, -4, 4), np.ones(len(x))])
    y = (labels == "nature").astype(float)
    weight = np.where(np.isin(labels, ["music", "bed"]), 2., 1.)

    def objective(w):
        logits = z @ w
        loss = weight @ (np.logaddexp(logits, 0) - y*logits) + w @ w
        grad = z.T @ ((expit(logits)-y)*weight) + 2*w
        return loss, grad

    result = minimize(objective, np.zeros(FEATURES+1), method="L-BFGS-B", jac=True)
    if not result.success:
        raise ValueError(f"Temporal training failed. {result.message}")
    return center, scale, result.x


def support(params, x):
    center, scale, weights = params
    z = (x-center)/scale
    excess = np.maximum(np.abs(z)-4, 0).sum(axis=-1)
    score = np.clip(z, -4, 4) @ weights[:-1] + weights[-1] - .1*excess
    bands = x.reshape(*x.shape[:-1], 4, FEATURES // 4)
    narrow = ((bands[..., 6] >= 18) | (bands[..., 8] >= 3)).any(axis=-1)
    return expit(4*(score-2.4)) * narrow


def include_calls(classes, params, x):
    """Update four-class recording probabilities using the native confidence limit."""
    result = classes.copy()
    nature = classes[:, 0]
    evidence = np.minimum(support(params, x), 3 * classes[:, :3].sum(axis=1))
    changed = evidence > nature
    result[changed, 0] = evidence[changed]
    result[changed, 1:] *= ((1-evidence[changed]) / (1-nature[changed]))[:, None]
    return result


def train(data, path: Path):
    rows = checked_sources(data, json.loads(path.read_text(encoding="utf-8-sig")))
    training, stress = [], []
    for pcm, rate, label, level in examples(rows):
        x = describe(pcm, rate)
        if x is not None:
            # At -15 dB the event can be inaudible. Do not fit these weak labels.
            (stress if level == -15 else training).append((x, label))
    if not training or not stress:
        raise ValueError("Supply usable calls and music for the temporal fit.")
    x, y = zip(*training)
    params = fit(np.stack(x), np.array(y))
    scores = support(params, np.stack([x for x, _ in stress]))
    print(len(training), "temporal examples.", int(sum(scores >= .85)), "of", len(stress),
          "training-source stress mixtures at -15 dB have strong scores.")
    return params
