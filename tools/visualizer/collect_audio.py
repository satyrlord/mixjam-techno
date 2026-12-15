"""Build private training and project evaluation arrays from local PCM WAVs.

Run Python 3.12 with NumPy. Pass a sample root, a private output directory
and one --project LABEL=FILE argument for each evaluation project.
Only use recordings for which you have permission to train a model.

The collector uses folder and file metadata for weak labels. The model
receives audio features only. A 20 percent split by source digest reserves
whole recordings for tests. Different files can contain related takes.
The evaluation array uses all placements before mix processing. It retains
project and sample names for error analysis. Keep the output private.
"""

import argparse
from collections import Counter
from hashlib import sha256
import json
import math
from pathlib import Path
import re
import wave

import numpy as np


def features(mono, rate):
    """Keep the geometry and normalization identical to the native director."""
    count = min(48, len(mono) // 1024)
    if not count:
        return None
    starts = np.arange(count) * (len(mono) - 1024) // max(count - 1, 1)
    frames = mono[starts[:, None] + np.arange(1024)]
    spectrum = np.abs(np.fft.rfft(frames * np.hanning(1024), axis=1))
    hz = np.arange(513) * rate / 1024
    mask = (hz >= 62.5) & (hz < 16000)
    index = np.floor(4 * np.log2(hz[mask] / 62.5)).astype(int)
    bands = np.zeros((count, 32))
    np.maximum.at(bands.T, index, spectrum[:, mask].T)
    peak = bands.max()
    if peak < 0.001:
        return None
    scaled = 1 + np.log10(np.maximum(bands / peak, 1e-4)) / 4
    return np.concatenate([scaled.mean(axis=0), scaled.std(axis=0)]).astype('f4')


def decode(raw, width, channels):
    if width == 3:
        data = np.frombuffer(raw, 'u1').reshape(-1, 3).astype('i4')
        pcm = data[:, 0] + (data[:, 1] << 8) + ((data[:, 2] << 24) >> 8)
    elif width == 1:
        pcm = np.frombuffer(raw, 'u1').astype('i2') - 128
    else:
        pcm = np.frombuffer(raw, f'<i{width}')
    return pcm.reshape(-1, channels).mean(axis=1) / (1 << (8 * width - 1))


def source_hash(wav):
    """Hash PCM without RIFF tags or container headers."""
    digest = sha256(str(wav.getparams()[:3]).encode())
    while raw := wav.readframes(262144):
        digest.update(raw)
    wav.rewind()
    return digest.hexdigest()


def extract(wav, offset, length, reverse=False):
    if length <= 0:
        return None
    size = min(length, wav.getframerate() * 4)
    wav.setpos(offset + length - size if reverse else offset)
    mono = decode(wav.readframes(size), wav.getsampwidth(), wav.getnchannels())
    return features(mono[::-1] if reverse else mono, wav.getframerate())


def field_label(path):
    stem = path.stem.lower()
    if re.search('^(ambforst|bird(song|prey|misc)|ambbird|ambrurl|ambswmp|ambtrop)', stem):
        return 'nature'
    if re.search('forest edge|forest crickets|_rbh_.*(bird|cricket)', stem):
        return 'nature'
    if re.search('^(amburbn|ambtraf|ambtran|ambtown|trnelec|trnmisc|trnsbwy|ambpubl_metro)', stem):
        return 'urban'
    if re.search('subway station|^ambcnst_baltimore|^car passing|traffic-stereo', stem):
        return 'urban'
    if re.search('^(rain|watr(flow|lap|wave|surf)|stream -|river_|small_creek|calm_river)', stem):
        return 'water'
    if '_rbh_rain' in stem:
        return 'water'
    return 'unknown'


def effects_label(path):
    stem = path.stem.lower()
    folder = path.parent.name.lower()
    if folder in ('animals', 'nature') and re.search('bird|cricket|frogs|owl|bee|cuckoo', stem):
        return 'nature'
    if folder in ('water', 'nature') and re.search(
            'creek|rill|runnel|beach|waterfall|river|tide|rain|ocean|surf|rapids|cascade|flow by', stem):
        return 'water'
    if folder in ('traffic', 'citynoise') and re.search(
            'car passing|train|tram|cars passing|street|motorcycle|accelerate|fastleave', stem):
        return 'urban'
    return 'unknown'


def ambience_key(path):
    # A project's stereo conversion can omit the category and add the rate.
    return re.sub('-stereo[0-9]+$', '', re.sub('^amb[a-z]+_', '', path.stem.lower()))


def library(root, reserved):
    for folder in [root / 'Nature', *sorted(root.glob('Sonniss*'))]:
        for path in sorted(folder.rglob('*.wav')):
            label = field_label(path)
            # Omit alternate mixes and microphone channels of the same event.
            if label == 'unknown' or ambience_key(path) in reserved:
                continue
            if not re.search(' - MKH[0-9]+ - L[a-z]+_R[a-z]+$', path.stem):
                yield path, label
    pools = root / 'Magix'
    for path in sorted(pools.glob('*/Bonus Material/FX/*/*.wav')):
        label = effects_label(path)
        if label != 'unknown':
            yield path, label
    for folder, groups in [
        (root / 'eJay/_original/Rave', ['Drum', 'Loop', 'Layer', 'Seq', 'Bass']),
        (root / 'eJay/Ambient', ['Beats', 'Keys', 'Sphere', 'Loop']),
        (pools / 'Soundpool DVD Collection 20/Chillout Vol. 8', ['Pad', 'Drums', 'Synth']),
        (pools / 'Soundpool DVD Collection 17/MovieScore Vol. 8', ['Choir', 'Strings', 'GrandPiano']),
    ]:
        for group in groups:
            files = sorted((folder / group).glob('*.wav'), key=lambda p: sha256(p.name.encode()).digest())
            for path in files[:24]:
                yield path, 'music'


def project_data(projects, blocked, reserved):
    rows = []
    for spec in projects:
        song, file = spec.split('=', 1)
        data = json.loads(Path(file).read_text(encoding='utf-8-sig'))
        clips = [clip for lane in data['lanes'] for clip in lane['placements']]
        for sample in data['samples']:
            path = Path(sample['path'])
            reserved.add(ambience_key(path))
            with wave.open(str(path)) as wav:
                blocked.add(source_hash(wav))
                tempo = sample['sourceBpm']
                speed = tempo * 2 ** round(math.log2(data['song']['bpm'] / tempo))
                crops = set()
                for clip in clips:
                    if clip['sampleId'] != sample['id']:
                        continue
                    offset = clip['offsetFrames']
                    span = int(clip['durationTicks'] * 240 * wav.getframerate() / (256 * speed))
                    size = min(span, wav.getnframes() - offset)
                    reverse = bool(clip.get('reverse'))
                    start = offset + max(0, size - wav.getframerate() * 4) if reverse else offset
                    crop = start, min(size, wav.getframerate() * 4), reverse
                    if crop not in crops:
                        crops.add(crop)
                        x = extract(wav, *crop)
                        if x is not None:
                            rows.append((x, field_label(path), str(sample['id']), song, sample['name'], *crop))
        print(song, 'project crops', sum(r[3] == song for r in rows), flush=True)
    return rows


def training_data(root, blocked, reserved):
    rows = []
    skipped = Counter()
    for path, label in library(root, reserved):
        try:
            wav = wave.open(str(path))
        except wave.Error:
            skipped['unsupported'] += 1
            continue
        with wav:
            key = source_hash(wav)
            if key in blocked:
                skipped['duplicate or reserved'] += 1
                continue
            blocked.add(key)
            total = wav.getnframes()
            n = min(total, wav.getframerate() * 4)
            count = max(1, min(8, total // max(n, 1)))
            split = 'test' if int(key, 16) % 5 == 0 else 'train'
            for i in range(count):
                offset = i * (total - n) // max(count - 1, 1)
                x = extract(wav, offset, n)
                if x is not None:
                    rows.append((x, label, key, split))
    print('Skipped', dict(skipped))
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('library', type=Path)
    parser.add_argument('out', type=Path)
    parser.add_argument('--project', action='append', required=True, metavar='LABEL=FILE')
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    sine = np.sin(np.arange(4 * 48000) * (2 * np.pi * 375 / 48000))
    np.savez(args.out / 'parity.npz', x=features(sine, 48000))
    blocked = set()
    reserved = set()
    crops = project_data(args.project, blocked, reserved)
    names = 'x y group song name offset frames reverse'.split()
    np.savez(args.out / 'projects.npz', **dict(zip(names, zip(*crops), strict=True)))
    rows = training_data(args.library, blocked, reserved)
    for split in ['train', 'test']:
        subset = [(y, key) for _, y, key, part in rows if part == split]
        print(split, 'sources', Counter(y for y, _ in set(subset)), 'crops', Counter(y for y, _ in subset))
        if {y for y, _ in subset} != {'nature', 'water', 'urban', 'music'}:
            raise ValueError(f'The {split} set lacks one or more labels. Check the sample library.')
    np.savez(args.out / 'audio.npz', **dict(zip(['x', 'y', 'group', 'split'], zip(*rows), strict=True)))


if __name__ == '__main__':
    main()
