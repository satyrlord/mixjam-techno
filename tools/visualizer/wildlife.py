"""Extend a private director dataset with field recordings and listening controls.

Use the existing validation directory and a fresh private output directory.
Labels are weak annotations from the library. Keep numbered takes of a
recording family together. Never add a control, correction or project sample.
"""

import argparse
from hashlib import sha256
import json
from math import gcd
from pathlib import Path
import wave

import numpy as np
from scipy.signal import resample_poly

from augment_audio import read_crop, views
from collect_audio import features, source_hash

# Each tuple selects one recording series. An empty index list means a
# single unnumbered title. Omit sound designs, voices and mixed labels.
LIFE = {
    'train': {
        'nature': [
            ('Chickens', range(1, 7)), ('Goats', range(1, 7)), ('Pigs', range(1, 5)),
            ('Birds Chirping', range(1, 4)), ('Forest', range(1, 3)),
        ],
        'water': [
            ('Waves - Heavy', range(1, 7)), ('Waves - Light', range(1, 9)),
            ('River - Light', range(1, 5)), ('River - Heavy', range(1, 5)),
        ],
        'urban': [
            ('Atlanta Traffic', range(1, 10)), ('Light Traffic', range(1, 5)),
            ('Medium Traffic', range(1, 6)), ('Motorcycle', []),
        ],
    },
    'test': {
        'nature': [('Guinea Fowls', range(1, 5)), ('Ducks', []), ('Donkey', [])],
        'water': [('Waterfall', range(1, 4)), ('Rain - Light', range(1, 4))],
        'urban': [('Car Driving on Metal Bridge', range(2, 6)), ('Sirens', range(1, 3))],
    },
}
SONNISS = [
    (2024, 'AMBFarm_Ranch Horse Pasture', 'nature'),
    (2024, 'VEHCar_1967 Corvette EXT', 'urban'),
    (2024, 'VEHCar_Renault R4 GTL', 'urban'),
    (2026, 'VEHCar_Various Driving at Slow Speed', 'urban'),
]


def read(path):
    return Path(path).read_text(encoding='utf-8-sig')


def candidates(library):
    folder = library / 'Cymatics/LIFE - Ambient Recordings'
    by_name = {p.stem.removeprefix('Cymatics - LIFE - '): p for p in folder.rglob('*.wav')}
    for split, labels in LIFE.items():
        for label, series in labels.items():
            for title, numbers in series:
                for name in [f'{title} {n}' for n in numbers] or [title]:
                    yield by_name[name], title, label, split
    for year, prefix, label in SONNISS:
        path, = (library / f'Sonniss GDC {year}').rglob(prefix + '*.wav')
        yield path, prefix, label, 'train'


def reserves(validation, projects):
    controls = json.loads(read(validation / 'controls/manifest.json'))['tracks']
    keys = {row['key'] for row in controls}
    files = {Path(row['wav']) for row in controls}
    for name in ('training_sources', 'corrections', 'source_labels'):
        files.update(Path(row['wav']) for row in json.loads(read(validation / f'{name}.json')))
    paths = set(projects)
    for name in ('manifest', 'clean', 'controls'):
        for record in json.loads(read(validation / f'projects/{name}.json')):
            paths.add(Path(record['resolved']))
    for project in paths:
        files.update(Path(s['path']) for s in json.loads(read(project))['samples'] if s.get('path'))
    for path in sorted({p.resolve() for p in files}):
        with wave.open(str(path)) as wav:
            keys.add(source_hash(wav))
    return keys


def control(pcm, rate, folder, index, info):
    """Make an eight-second, mono 48 kHz probe for native replay."""
    uid = f'W{index:02}'
    path = folder / f'{uid}.wav'
    divisor = gcd(rate, 48000)
    converted = resample_poly(pcm, 48000 // divisor, rate // divisor)
    frames = np.resize(converted, 8 * 48000)
    with path.open('xb') as file, wave.open(file, 'wb') as wav:
        wav.setparams((1, 2, 48000, 0, 'NONE', 'not compressed'))
        wav.writeframes((np.clip(frames, -1, 1) * 32767).round().astype('<i2').tobytes())
    return dict(info, id=uid, title=Path(info['source']).stem, wav=str(path.resolve()),
                wav_sha256=sha256(path.read_bytes()).hexdigest(), condition='solo',
                split='probe', bpm=120, bed=None, repeated=len(converted) < len(frames))


def collect(args):
    blocked = reserves(args.validation, args.project)
    with np.load(args.validation / 'final.npz', allow_pickle=False) as data:
        base = dict(data)
    if set(base) != {'x', 'y', 'group', 'split'}:
        raise ValueError('Check the input dataset fields.')
    blocked.update(base['group'])
    vectors = {x.tobytes() for x in base['x']}
    families, rows, sources, probes = {}, [], [], []
    for path, family, label, split in candidates(args.library):
        if families.setdefault(family, split) != split:
            raise ValueError(f'The recording series {family} occurs in both splits.')
        with wave.open(str(path)) as wav:
            key = source_hash(wav)
            if key in blocked:
                raise ValueError(f'Duplicate or reserved source {key}')
            blocked.add(key)
            rate, total = wav.getframerate(), wav.getnframes()
            # The native eJay catalog uses 44.1 kHz mono PCM16.
            if (rate, wav.getnchannels(), wav.getsampwidth()) == (44100, 1, 2):
                raise ValueError('Check this source against the native sample catalog.')
            n = min(total, 4 * rate)
            offsets = [0, total - n] if split == 'train' and total >= 2*n else [0]
            info = dict(key=key, source=str(path.resolve()), family=family, label=label,
                        split=split, sample_rate=rate, frames=total, offsets=offsets)
            sources.append(info)
            for offset in offsets:
                pcm = read_crop(wav, offset, n)
                if split == 'train':
                    crops = list(views(pcm, rate, label, key))
                else:
                    x = features(pcm, rate)
                    if x is None:
                        raise ValueError(f'No audio in {family} at frame {offset}.')
                    crops = [(x, label, key, split)]
                    probes.append((read_crop(wav, 0, min(total, 8*rate)), rate, info))
                if not crops:
                    raise ValueError(f'No usable crop for {family}.')
                for row in crops:
                    fingerprint = row[0].tobytes()
                    if fingerprint in vectors:
                        raise ValueError(f'Duplicate crop in {family}.')
                    vectors.add(fingerprint)
                    rows.append(row)
    fields = ['x', 'y', 'group', 'split']
    result = {k: np.concatenate([base[k], np.asarray(values, dtype=base[k].dtype)])
              for k, values in zip(fields, zip(*rows), strict=True)}
    for split, expected in [('train', 22), ('test', 6)]:
        for label in ('nature', 'water', 'urban'):
            count = sum(r['split'] == split and r['label'] == label for r in sources)
            if count != expected:
                raise ValueError(f'Check the {split} recording count for {label}.')
    controls = args.out / 'controls'
    args.out.mkdir(parents=True, exist_ok=False)
    controls.mkdir()
    tracks = [control(pcm, rate, controls, i, info)
              for i, (pcm, rate, info) in enumerate(probes, 1)]
    (controls / 'manifest.json').write_text(json.dumps({'tracks': tracks}, indent=2), encoding='utf-8')
    (args.out / 'sources.json').write_text(json.dumps(sources, indent=2), encoding='utf-8')
    np.savez(args.out / 'audio.npz', **result)
    print(len(sources), 'additional sources,', len(rows), 'rows,', len(tracks), 'controls')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('library', type=Path)
    parser.add_argument('validation', type=Path)
    parser.add_argument('out', type=Path)
    parser.add_argument('--project', action='append', type=Path, required=True)
    collect(parser.parse_args())
