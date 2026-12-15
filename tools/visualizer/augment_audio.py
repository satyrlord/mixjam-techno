"""Add full mixes and examples of foreground sounds over music to a private split."""
import argparse
from collections import Counter
import json
from math import gcd
from pathlib import Path
import wave

import numpy as np
from scipy.signal import resample_poly

from collect_audio import decode, features, library, source_hash
from train_director import EVENTS

RATES = (32000, 44100, 48000, 96000)


def read_crop(wav, offset, length):
    wav.setpos(offset)
    return decode(wav.readframes(length), wav.getsampwidth(), wav.getnchannels())


def mix(sound, rate, music, music_rate, db):
    """Match the training mix rate, then mix at a specified sound to music RMS ratio."""
    if rate != music_rate:
        divisor = gcd(rate, music_rate)
        sound = resample_poly(sound, music_rate // divisor, rate // divisor)
    n = min(len(sound), len(music))
    sound, music = sound[:n], music[:n]
    if n < music_rate:
        return None
    dry = np.sqrt(np.mean(sound**2))
    bed = np.sqrt(np.mean(music**2))
    if min(dry, bed) < 1e-5:
        return None
    result = sound / dry + music / bed * 10**(-db/20)
    return result / max(1.0, np.max(abs(result)))


def music_crops(files, reserved):
    for path in files:
        with wave.open(str(path)) as wav:
            key = source_hash(wav)
            if key in reserved:
                raise ValueError(f"Duplicate or reserved music source {key}")
            reserved.add(key)
            rate = wav.getframerate()
            size = 4 * rate
            for offset in range(0, wav.getnframes()-size+1, size):
                pcm = read_crop(wav, offset, size)
                if features(pcm, rate) is not None:
                    yield pcm, rate, key


def views(pcm, rate, label, key):
    # The native 1024-point FFT leaves different low bands empty at each
    # rate. Give every label the same rate distribution, including music.
    rows = []
    for target in RATES:
        divisor = gcd(rate, target)
        audio = pcm if rate == target else resample_poly(pcm, target//divisor, rate//divisor)
        x = features(audio, target)
        if x is None:
            return
        rows.append((x, label, key, 'train'))
    yield from rows


def source_views(wav, label, key, beds, rng, corrected):
    rate = wav.getframerate()
    size = 4*rate
    total = wav.getnframes()
    count = max(1, min(8, total//size))
    offsets = range(0, total, size) if corrected else [
        i * max(0, total-size)//max(count-1, 1) for i in range(count)]
    for i, offset in enumerate(offsets):
        sound = read_crop(wav, offset, min(size, total-offset))
        yield from views(sound, rate, label, key)
        if label == 'music' or corrected or i % 2:
            continue
        music, out_rate, _ = beds[rng.integers(len(beds))]
        result = mix(sound, rate, music, out_rate, (12, 6, 3)[i//2 % 3])
        if result is not None:
            yield from views(result, out_rate, label, key)


def augment(root, data, files, corrections):
    if not set(data['split']) <= {'train', 'test'}:
        raise ValueError("Use the original train and test splits before feedback.")
    train = data['split'] == 'train'
    targets = dict(zip(data['group'][train], data['y'][train]))
    reserved = set(data['group'])
    if set(targets) & set(data['group'][~train]):
        raise ValueError("A recording occurs on both sides of the split.")
    beds = list(music_crops(files, reserved))
    if not beds:
        raise ValueError("Supply at least one full four-second music crop.")
    rows = [(x, y, k, 'test') for x, y, k in
            zip(data['x'][~train], data['y'][~train], data['group'][~train])]
    for pcm, rate, key in beds:
        rows.extend(views(pcm, rate, 'music', key))
    rng = np.random.default_rng(501)
    for path, _ in library(root, set()):
        try:
            wav = wave.open(str(path))
        except wave.Error:
            continue
        with wav:
            key = source_hash(wav)
            if key in targets:
                rows.extend(source_views(wav, targets.pop(key), key, beds, rng, False))
    if targets:
        raise ValueError(f"Cannot find {len(targets)} original training sources.")
    for row in corrections:
        if row['label'] not in EVENTS:
            raise ValueError("Invalid corrected sound class.")
        with wave.open(row['wav']) as wav:
            key = source_hash(wav)
            if key in reserved or row.get('sha256', key) != key:
                raise ValueError(f"Duplicate, reserved or changed correction {key}")
            reserved.add(key)
            split = 'feedback' if row.get('feedback') is True else 'train'
            rows.extend((x, label, key, split) for x, label, _, _ in
                        source_views(wav, row['label'], key, beds, rng, True))
    for group in ('train', 'feedback'):
        print(group, dict(Counter(str(y) for _, y, _, split in rows if split == group)))
    return dict(zip(['x', 'y', 'group', 'split'], zip(*rows), strict=True))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("audio", type=Path)
    parser.add_argument("library", type=Path)
    parser.add_argument("music", type=Path, help="JSON array of training-only PCM WAV paths")
    parser.add_argument("out", type=Path)
    parser.add_argument("--corrections", type=Path)
    args = parser.parse_args()
    files = json.loads(args.music.read_text(encoding="utf-8-sig"))
    with np.load(args.audio, allow_pickle=False) as data:
        corrections = json.loads(args.corrections.read_text(encoding="utf-8-sig")) if args.corrections else []
        expanded = augment(args.library, data, files, corrections)
    with args.out.open('xb') as file:
        np.savez(file, **expanded)


if __name__ == "__main__":
    main()
