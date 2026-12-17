"""Learn the stereo texture of sustained outdoor recordings for the native director."""
import json
from math import gcd
import wave

import numpy as np
from scipy.signal import resample_poly
from scipy.special import expit

from collect_audio import decode, source_hash

RATES = (44100, 48000)
EDGES = (5000, 7500, 10500, 14000, 17500)
FEATURES = 12


def describe(pcm, rate):
    """Match the native four-second stereo spectrum and one-second rise measurements."""
    if rate not in RATES or pcm.shape != (4 * rate, 2) or not np.isfinite(pcm).all():
        return None
    size = 1024
    starts = np.arange(48) * (len(pcm) - size) // 47
    frames = pcm[starts[:, None] + np.arange(size)].transpose(2, 0, 1)
    left, right = np.fft.rfft(frames * np.hanning(size))
    mid = np.abs((left + right) / 2)**2
    side = np.abs((left - right) / 2)**2
    power = mid + side
    peak = power.max()
    if peak < 1e-6 or min(mid.sum(), side.sum()) < 1e-6 * power.sum():
        return None

    def level(values):
        return 10 * np.log10(np.maximum(values / peak, 1e-10))

    bands = []
    bounds = np.ceil(np.array(EDGES) * size / rate).astype(int)
    for lo, hi in zip(bounds, bounds[1:]):
        p = power[:, lo:hi]
        z = level(p)
        s = level(side[:, lo:hi])
        cross = (left[:, lo:hi] * right[:, lo:hi].conj()).mean(axis=1)
        coherence = np.abs(cross) / (p.mean(axis=1) + peak * 1e-10)
        bands.append(np.stack([
            z.mean(1), z.std(1), s.mean(1), s.std(1), coherence,
            (s-level(mid[:, lo:hi])).std(1), level(p.mean(1))-z.mean(1),
            np.abs(np.diff(z, axis=0, prepend=z[-1:])).mean(1), (s-level(mid[:, lo:hi])).mean(1),
        ], axis=1))
    bands = np.stack(bands)
    means = bands.mean(1)
    features = np.r_[means.mean(0)[:8], bands.std(1).mean(0)[[0, 2]], means.std(0)[[4, 8]]]
    seconds = bands.mean(0).reshape(4, 12, -1).mean(1)
    low = np.argmin(seconds[:3, 2])
    return features, seconds[3, 2]-seconds[low, 2], seconds[low, 4]


def fit(examples):
    """A robust center and spread limit the influence of occasional loud calls."""
    x = np.asarray(examples)
    if x.ndim != 2 or x.shape[1] != FEATURES or len(x) < 2 or not np.isfinite(x).all():
        raise ValueError("Supply finite stereo features from multiple outdoor excerpts.")
    center = np.median(x, axis=0)
    scale = np.median(np.abs(x-center), axis=0)
    if np.any(scale < .0001):
        raise ValueError("Supply more varied stereo field recordings.")
    return center, scale


def support(profile, pair):
    center, scale = profile
    distance = np.sqrt(np.mean(((pair-center)/scale)**2, axis=(-2, -1)))
    return expit(6*(2-distance))


def excerpts(data, rows):
    allowed = set(data["group"][(data["split"] == "train") & (data["y"] == "nature")])
    allowed.difference_update(data["group"][(data["split"] != "train") | (data["y"] != "nature")])
    for row in rows:
        key = row["key"]
        if key not in allowed or row["label"] != "nature":
            raise ValueError("Use distinct nature sources from the training split.")
        allowed.remove(key)
        with wave.open(row["wav"]) as wav:
            if wav.getnchannels() != 2 or source_hash(wav) != key:
                raise ValueError(f"Check the stereo recording with PCM hash {key}.")
            rate = wav.getframerate()
            for _ in range(wav.getnframes() // (4*rate)):
                x = decode(wav.readframes(4*rate), wav.getsampwidth(), 1).reshape(-1, 2)
                for target in RATES:
                    divisor = gcd(rate, target)
                    audio = x if rate == target else resample_poly(
                        x, target//divisor, rate//divisor, axis=0)
                    observation = describe(audio, target)
                    if observation is not None:
                        yield observation[0]


def train(data, path):
    rows = json.loads(path.read_text(encoding="utf-8-sig"))
    examples = list(excerpts(data, rows))
    print(len(examples), "stereo ambience examples")
    return fit(examples)
