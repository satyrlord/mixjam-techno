"""Trim a render's silent tail for delivery: trim.py IN.wav OUT.wav [--floor -90] [--tail 0.25]

python -I tools/song/trim.py r1/master.wav delivery.wav

The application renders the FX buses until they ring below 1e-6, so a master
can end with up to a minute of near-silence. The tool cuts the file --tail
seconds (default 0.25) after its last frame above --floor dBFS (default -90),
and fades those last --tail seconds out linearly. Use --tail 0 for no fade.
It keeps the format (16-, 24- or 32-bit PCM) and prints the old and new length.
It replaces the output file after the write succeeds. Other hard links keep
their original audio.
"""
import argparse
import math
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from wavio import read_pcm, write_pcm  # noqa: E402


def read(path):
    try:
        params, ints = read_pcm(path)
    except ValueError as error:
        raise SystemExit(str(error)) from None
    return params, ints.astype(np.float64), float(1 << (8 * params.sampwidth - 1))


def write(path, params, data):
    ints = np.round(data).astype(np.int64)
    if params.sampwidth == 3:
        ints = ints.reshape(-1) & 0xFFFFFF
        raw = np.stack([ints & 0xFF, (ints >> 8) & 0xFF, (ints >> 16) & 0xFF], axis=1).astype(np.uint8).tobytes()
    else:
        raw = ints.astype('<i2' if params.sampwidth == 2 else '<i4').tobytes()
    write_pcm(path, params.nchannels, params.sampwidth, params.framerate, raw)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('source', type=Path)
    parser.add_argument('output', type=Path)
    parser.add_argument('--floor', type=float, default=-90.0)
    parser.add_argument('--tail', type=float, default=0.25)
    args = parser.parse_args()
    floor, tail = args.floor, args.tail
    if not math.isfinite(floor) or floor > 0:
        parser.error('--floor must be a finite value at or below 0 dBFS.')
    if not math.isfinite(tail) or tail < 0:
        parser.error('--tail must be a finite value at or above 0 seconds.')
    params, data, full = read(args.source)
    loud = np.nonzero(np.abs(data).max(axis=1) > full * 10 ** (floor / 20))[0]
    if not len(loud):
        raise SystemExit(f'{args.source} has no frame above {floor:g} dBFS.')
    q = int(min(tail, len(data) / params.framerate) * params.framerate)
    end = min(len(data), loud[-1] + 1 + q)
    out = data[:end].copy()
    q = min(q, end)
    if q:
        out[end - q:] *= np.linspace(1, 0, q + 1)[1:, None]
    write(args.output, params, out)
    print(f'{len(data) / params.framerate:.2f} s -> {end / params.framerate:.2f} s')


if __name__ == '__main__':
    main()
