"""Give the samples of songs built by mixjam.py the groups the application gives them.

mixjam.py once wrote the song's title as every sample's group, so every clip had the
same color. This rewrites such a group as the sample's folder name, as a song built by
hand stores it. A group is rewritten only when it starts with a track name: the first
word of the title of a song that mixjam.py wrote in the given paths. Groups from the
application or from imported product songs stay.

    python -I tools/song/regroup_samples.py PATH... [--write]

Without --write it lists the changes only.
"""

import json
import sys
from collections import Counter
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from mixjam import atomic_write_text, sample_group  # noqa: E402

RESERVED_GROUPS = {'step synth', 'mixjam', 'wave', 'imported', 'resolved samples'}


def song_files(paths):
    seen = set()
    for raw in paths:
        target = Path(raw)
        if not target.exists():
            raise ValueError(f'{target} does not exist.')
        if target.is_file():
            if target.suffix.lower() != '.mixjam':
                raise ValueError(f'{target} is not a .mixjam song.')
            candidates = [target]
        else:
            candidates = sorted(target.rglob('*.mixjam'))
        for path in candidates:
            key = path.resolve()
            if key not in seen:
                seen.add(key)
                yield path


def read(path):
    try:
        data = json.loads(path.read_text(encoding='utf-8'))
    except (OSError, UnicodeError, ValueError):
        return None
    return data if isinstance(data, dict) else None


def track_word(song):
    if song.get('appVersion') != 'tools-song':
        return None
    header = song.get('song')
    if not isinstance(header, dict):
        return None
    words = str(header.get('title') or '').split()
    if not words:
        return None
    word = words[0]
    if not any(c.isalpha() for c in word) or word.casefold() in RESERVED_GROUPS:
        return None
    return word


def main(argv):
    if '-h' in argv or '--help' in argv:
        print(__doc__)
        return 0
    unknown = [arg for arg in argv if arg.startswith('-') and arg != '--write']
    if unknown:
        print(f'Unknown option: {unknown[0]}', file=sys.stderr)
        return 2
    write = '--write' in argv
    targets = [arg for arg in argv if arg != '--write']
    if not targets:
        print(__doc__)
        return 2
    try:
        files = list(song_files(targets))
    except ValueError as error:
        print(error, file=sys.stderr)
        return 2
    songs = [(path, song) for path in files if (song := read(path)) is not None]
    # The track names: the first word of each title that mixjam.py wrote, such as "Postcards"
    # of "Postcards - stage 1". Groups of earlier auditions start with them too.
    tracks = {word for _, song in songs if (word := track_word(song)) is not None}

    def from_title(group):
        return any(group == track or (len(group) > len(track) and group.startswith(track)
                                      and not group[len(track)].isalnum())
                   for track in tracks)

    total = Counter()
    for path, song in songs:
        samples = song.get('samples')
        if not isinstance(samples, list):
            continue
        changed = Counter()
        for sample in samples:
            if not isinstance(sample, dict) or sample.get('origin') is not None:
                continue
            current = sample.get('groupName')
            sample_path = sample.get('path')
            if (not isinstance(current, str) or current.strip().casefold() in RESERVED_GROUPS
                    or not isinstance(sample_path, str) or not sample_path.strip()):
                continue
            if from_title(current):
                group = sample_group(sample_path)
                if group != current:
                    changed[group] += 1
                    sample['groupName'] = group
        if not changed:
            continue
        total.update(changed)
        print(f'{path}: {sum(changed.values())} samples')
        if write:
            # Keep the file's own indent: mixjam.py writes one space, the application two.
            text = path.read_text(encoding='utf-8')
            second = text.split('\n', 2)[1] if text.count('\n') > 1 else ''
            indent = len(second) - len(second.lstrip(' ')) or 1
            end = '\n' if text.endswith('\n') else ''
            atomic_write_text(path, json.dumps(song, indent=indent, ensure_ascii=False) + end)
    print(f'{"Rewrote" if write else "Would rewrite"} {sum(total.values())} samples:',
          dict(total.most_common()))
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
