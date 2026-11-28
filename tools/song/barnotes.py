"""Notes per bar of a sound as it plays in the song: barnotes.py [--song-bpm N] PATH BPM CENTS [...]

python -I tools/song/barnotes.py [--song-bpm 140] PATH BPM CENTS [PATH BPM CENTS ...]

BPM is the sound's own tempo and CENTS is the clip pitch. The tool measures each bar as the song
plays it. The total shift is the varispeed to the song tempo (default 140) plus the clip's cents.
Each bar gets its strongest pitch classes from spectral peaks. It also gets its lowest strong
note, which is the root candidate (40-400 Hz). Use the tool for a WAV without a MIDI file.
"""
import math
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from cli import pop_option  # noqa: E402
from harmony import NOTES  # noqa: E402
from mixjam import playback_bpm, read_wav  # noqa: E402


def shift_semitones(source_bpm, song_bpm, cents):
    """The pitch shift in semitones of a sound varispeeded from source_bpm to song_bpm, plus cents.
    The engine reads source_bpm in the octave nearest song_bpm, so the tempo change shifts pitch
    by at most half an octave."""
    return (cents + 1200 * math.log2(song_bpm / playback_bpm(source_bpm, song_bpm))) / 100


def bar_notes(segment, rate, shift):
    """(strongest pitch classes, root candidate) of one bar."""
    channels = segment.reshape(len(segment), -1)
    windowed = channels * np.hanning(len(segment))[:, None]
    spectrum = np.abs(np.fft.rfft(windowed, axis=0)).mean(axis=1)
    freqs = np.fft.rfftfreq(len(segment), 1 / rate) * 2 ** (shift / 12)
    peaks = np.where((spectrum[1:-1] > spectrum[:-2]) & (spectrum[1:-1] > spectrum[2:]))[0] + 1
    # Ignore components more than 80 dB below the loudest spectral bin.
    # Quantization noise from an out-of-band sound can otherwise supply every note.
    peaks = peaks[spectrum[peaks] > spectrum.max() * 1e-4]
    peaks = peaks[(freqs[peaks] >= 40) & (freqs[peaks] <= 2500)]
    if len(peaks) == 0:
        return '', ''
    levels = spectrum[peaks]
    midi = np.rint(69 + 12 * np.log2(freqs[peaks] / 440)).astype(int)
    low = (freqs[peaks] <= 400) & (levels > levels.max() * 0.25)
    root = NOTES[midi[low][0] % 12] if np.any(low) else ''
    tonal = freqs[peaks] >= 60
    if not np.any(tonal):
        return '', root
    tonal &= levels > levels[tonal].max() * 0.08
    chroma = np.zeros(12)
    np.add.at(chroma, midi[tonal] % 12, levels[tonal])
    top = [NOTES[i] for i in np.argsort(chroma)[::-1][:4] if chroma[i] > chroma.max() * 0.25]
    return ' '.join(top), root


def main():
    args = sys.argv[1:]
    song_bpm = pop_option(args, '--song-bpm', float, 140.0)
    if not args or len(args) % 3:
        raise SystemExit(__doc__)
    for path, bpm, cents in zip(args[::3], args[1::3], args[2::3]):
        bpm, cents = float(bpm), float(cents)
        shift = shift_semitones(bpm, song_bpm, cents)
        rate, data = read_wav(path)
        bar = int(rate * 240 / playback_bpm(bpm, song_bpm))
        print(f'{Path(path).name}  (shift {shift:+.2f} st)')
        for i in range(len(data) // bar):
            top, root = bar_notes(data[i * bar:(i + 1) * bar], rate, shift)
            print(f'  bar {i + 1}: root {root:3s} notes {top}')


if __name__ == '__main__':
    main()
