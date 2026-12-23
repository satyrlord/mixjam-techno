"""Render a song pass: every lane alone, then the master.

python -I tools/song/render.py SONG.mixjam OUT_DIR [--fit-gain DBFS] [--jobs N] [--no-master]
    [--cache DIR | --no-cache]

The tool renders each lane with its twin and FX returns. The lane board
uses only the unity-gain limiter.
It writes each lane to OUT_DIR/lane-NN.wav, --jobs N lanes at a time. The default is
half the number of processors, with a maximum of 4 concurrent renders. From these
files, it makes OUT_DIR/premaster.wav, one OUT_DIR/stem-ROLE.wav per named role,
and OUT_DIR/audible.txt (see audible.py). It also renders OUT_DIR/master.wav with
the board. --no-master skips the master render. The master renders beside the
lanes, unless --jobs is 1. If the gain fit changes the song, the tool stops that
render and starts it again from the saved song.

--fit-gain sets the song's master gain so that the premaster peaks at DBFS (for example -0.5) and
saves the song before the master render. Without track keys, the lane files,
premaster and stems scale to the new gain. With track keys, the tool renders the lanes again
after each gain change, up to five times. It reports any remaining difference
from the target.
A gain that is within 0.01 dB of the target stays as it is. If a lane reaches its limiter,
the tool probes at a lower gain and renders the lanes again, up to five times.
An unkeyed fit rejects a lane or role stem that exceeds full scale before
changing the song or rescaling the audio. Lower the target or adjust the lane gains.

Lane names and roles come from the `.meta.json` beside the song, which mixjam.py
writes. Each used track without a lane name is its own lane. Without the file,
the tool writes no role stems. The premaster and stems are sums of separate
lane renders. An FX return that limits or saturates can differ from a render of
the whole mix. A group with external keys uses the native track/FX stem
exporter. Direct key tracks stay separate from the output, and the render keeps
the full song's duration. Stem export rejects an out-of-range track or FX part. Lower that
part's gain before you try again.

Lane renders are cached in DIR (default: lane-cache beside OUT_DIR). A lane
whose tracks, source audio, FX buses, tempo, master gain, and renderer build did
not change since an earlier render comes from the cache. Only format-18 to 30 songs
with direct absolute imported WAV paths and no library, missing-source, or
conflict dependencies use the cache. The cache keeps the most recently used
4 GB in its own versioned subfolder. --no-cache renders every lane.
A lane file and its cache entry are hard links to one file, so an unchanged
lane takes no more disk space in a new OUT_DIR. The tools replace a lane file.
They do not write into it. Copy a lane file before you edit it in another program.

The renderer is the release build in target/release. It runs headless and plays
no sound. Each render keeps its scan cache in a `.data` folder under OUT_DIR.
Renders run below normal priority, so a game or a playing application keeps the
processor. On Windows, they stop when the tool stops, even when it is killed.
"""
import argparse
import hashlib
import json
import math
import os
import re
import shutil
import subprocess
import sys
import threading
import time
import wave
from concurrent.futures import FIRST_EXCEPTION, ThreadPoolExecutor, wait
from pathlib import Path
from tempfile import NamedTemporaryFile, TemporaryDirectory

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import audible  # noqa: E402
import env  # noqa: E402
from lanes import add, lane_groups, lane_roles, mix_down, read_meta, song_end_tick  # noqa: E402
from mixjam import (FORMAT_VERSION, IMPORTED_ID_START, MAX_BARS, TICKS_PER_BAR,
                    atomic_write_text, board_off as _board_off, read_wav, valid_section_name,
                    write_wav)  # noqa: E402
from mixjam_song import saved_lane_groups, with_active_limiter  # noqa: E402

# Lane renders kept for later rounds; the lanes of a 7-minute song take about 1.6 GB.
CACHE_LIMIT = 4 * 2 ** 30
CACHE_VERSION = 'lanes-v2'
KEYED_STEMS_SCHEMA = 1
CACHE_KEY = re.compile(r'[0-9a-f]{32}')
CACHE_TEMPORARY_PREFIX = 'mixjam-lane-'
CACHE_TEMPORARY = re.compile(rf'{CACHE_TEMPORARY_PREFIX}([0-9]+)-[0-9a-z_]+\.tmp')
# A temporary cache file this old belongs to a render that stopped.
STALE_TEMPORARY_SECONDS = 24 * 3600
# Concurrent lane renders at most; each render starts its own worker threads.
MAX_JOBS = 4
# Windows BELOW_NORMAL_PRIORITY_CLASS and job-object values (winbase.h, winnt.h).
BELOW_NORMAL_PRIORITY_CLASS = 0x00004000
JOB_OBJECT_EXTENDED_LIMIT_INFORMATION = 9
JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE = 0x00002000
POSIX_NICENESS = 10
# A fitted gain this near the saved one (dB) keeps the saved gain, and the master render that uses it.
GAIN_TOLERANCE_DB = 0.01
# The lane limiter holds true peaks at -1.08 dB (mixjam.board_off, LIMITER_MARGIN_DB in dynamics.rs).
# Sample peaks can be lower than true peaks, so a lane this loud can be limited.
LIMITED_PEAK = 10 ** (-2.5 / 20)
LIMITED_CEILING_PEAK = 10 ** (-1.15 / 20)
PROBE_PEAK = 10 ** (-3.5 / 20)
FIT_STAGE_PREFIX = '.fit-'

_contain_lock = threading.Lock()
_contained = False
_job = None  # kept open for the life of the process; closing it kills the renders


def kill_on_close_job():
    """Put this process in a new job object that kills every process in it when its last handle closes.

    The handle is not inheritable, so only this process holds it: when the process ends, even when it
    is killed, the renders it started end with it. Children join their parent's job by default.
    """
    import ctypes
    from ctypes import wintypes

    class Basic(ctypes.Structure):
        _fields_ = [('PerProcessUserTimeLimit', ctypes.c_int64), ('PerJobUserTimeLimit', ctypes.c_int64),
                    ('LimitFlags', wintypes.DWORD), ('MinimumWorkingSetSize', ctypes.c_size_t),
                    ('MaximumWorkingSetSize', ctypes.c_size_t), ('ActiveProcessLimit', wintypes.DWORD),
                    ('Affinity', ctypes.c_size_t), ('PriorityClass', wintypes.DWORD),
                    ('SchedulingClass', wintypes.DWORD)]

    class Extended(ctypes.Structure):
        _fields_ = [('BasicLimitInformation', Basic), ('IoInfo', ctypes.c_uint64 * 6),
                    ('ProcessMemoryLimit', ctypes.c_size_t), ('JobMemoryLimit', ctypes.c_size_t),
                    ('PeakProcessMemoryUsed', ctypes.c_size_t), ('PeakJobMemoryUsed', ctypes.c_size_t)]

    kernel32 = ctypes.WinDLL('kernel32', use_last_error=True)
    kernel32.CreateJobObjectW.restype = wintypes.HANDLE
    kernel32.CreateJobObjectW.argtypes = (ctypes.c_void_p, wintypes.LPCWSTR)
    kernel32.SetInformationJobObject.argtypes = (wintypes.HANDLE, ctypes.c_int, ctypes.c_void_p, wintypes.DWORD)
    kernel32.AssignProcessToJobObject.argtypes = (wintypes.HANDLE, wintypes.HANDLE)
    kernel32.GetCurrentProcess.restype = wintypes.HANDLE
    job = kernel32.CreateJobObjectW(None, None)
    if not job:
        raise ctypes.WinError(ctypes.get_last_error())
    info = Extended()
    info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
    if not (kernel32.SetInformationJobObject(job, JOB_OBJECT_EXTENDED_LIMIT_INFORMATION, ctypes.byref(info),
                                             ctypes.sizeof(info))
            and kernel32.AssignProcessToJobObject(job, kernel32.GetCurrentProcess())):
        error = ctypes.WinError(ctypes.get_last_error())
        kernel32.CloseHandle(job)
        raise error
    return job


def contain():
    """Once per process, before the first render: tie the renders to this process (Windows) or lower
    this process's priority, which the renders inherit (elsewhere). A failure leaves renders working
    without the safeguard and says so."""
    global _contained, _job
    with _contain_lock:
        if _contained:
            return
        _contained = True
        try:
            if sys.platform == 'win32':
                _job = kill_on_close_job()
            else:
                os.nice(POSIX_NICENESS)
        except OSError as error:
            print(f'render.py: renders are not tied to this process or not lowered in priority: {error}',
                  file=sys.stderr)


def native_options(environment):
    """Process options that run the release build below normal priority, tied to this process."""
    contain()
    options = {'creationflags': BELOW_NORMAL_PRIORITY_CLASS} if sys.platform == 'win32' else {}
    return dict(options, encoding='utf-8', env=environment)


def native(command, environment):
    """Run the release build and wait for it."""
    return subprocess.run(command, capture_output=True, **native_options(environment))


def render_command(song_path, wav_path):
    return [str(env.exe()), 'render', '--mix', str(song_path), '--output', str(wav_path)]


def run(song_path, wav_path, data=None):
    """Render one song file to a WAV with the release build; `data` is its scan-cache folder."""
    data = data or Path(wav_path).resolve().parent / '.data'
    environment = dict(os.environ, MIXJAM_TECHNO_DATA_DIR=str(data))
    result = native(render_command(song_path, wav_path), environment)
    if result.returncode != 0:
        raise SystemExit(f'Cannot render {song_path}: {result.stdout}{result.stderr}')


class MasterRender:
    """A master render that runs beside other work.

    It reads its own copy of the song, so a gain fit can save the song meanwhile. The
    earlier master.wav stays in place until `finish`.
    """

    def __init__(self, song, out):
        self._song, self._out = song, out
        self._folder = TemporaryDirectory(prefix='master-', dir=out)
        try:
            self._wav = Path(self._folder.name) / 'master.wav'
            copy_path = Path(self._folder.name) / 'master.mixjam'
            shutil.copyfile(song, copy_path)
            environment = dict(os.environ, MIXJAM_TECHNO_DATA_DIR=str(out.resolve() / '.data'))
            self._process = subprocess.Popen(render_command(copy_path, self._wav), stdout=subprocess.PIPE,
                                             stderr=subprocess.PIPE, **native_options(environment))
        except BaseException:
            self._folder.cleanup()
            raise

    def finish(self):
        """Wait for the render and publish master.wav."""
        output, errors = self._process.communicate()
        if self._process.returncode != 0:
            raise SystemExit(f'Cannot render {self._song}: {output}{errors}')
        os.replace(self._wav, self._out / 'master.wav')

    def stop(self):
        """End the render if it still runs, and remove its files. Safe after `finish`."""
        if self._process.poll() is None:
            self._process.kill()
        self._process.communicate()
        self._folder.cleanup()


NO_TRACK_SOUNDS_EXIT = 3
STEM_COUNTS = re.compile(r'^Wrote ([0-9]+) tracks? and ([0-9]+) FX returns? as stereo audio ', re.MULTILINE)


def run_stems(song_path, folder, data):
    """Render track and FX parts. Return the native file counts, or None for a silent song."""
    environment = dict(os.environ, MIXJAM_TECHNO_DATA_DIR=str(data))
    result = native([str(env.exe()), 'render', '--mix', str(song_path), '--stems', str(folder)], environment)
    if result.returncode != 0:
        if result.returncode == NO_TRACK_SOUNDS_EXIT:
            return None
        raise SystemExit(f'Cannot render stems for {song_path}: {result.stdout}{result.stderr}')
    counts = STEM_COUNTS.search(result.stdout)
    if counts is None:
        raise SystemExit(f'The stem render of {song_path} did not report its file counts.')
    return int(counts.group(1)), int(counts.group(2))


def board_off(document):
    """Use only the unity-gain limiter on each lane render."""
    document['master'] = _board_off(document['master'])
    return document


def copy(document):
    return json.loads(json.dumps(document))


def _prune_lane_groups(part):
    groups = part['song'].get('laneGroups')
    if not groups:
        return
    occupied = {
        index for index, lane in enumerate(part['lanes'], 1)
        if lane['placements'] or lane.get('solo', False)
    }
    kept = []
    for group in groups:
        tracks = [track for track in group['tracks'] if track in occupied]
        if tracks:
            kept.append(dict(group, tracks=tracks))
    if kept:
        part['song']['laneGroups'] = kept
    else:
        part['song'].pop('laneGroups', None)
    if not any(group.get('solo', False) for group in kept):
        discarded_solo = next((group for group in groups if group.get('solo', False)), None)
        if discarded_solo:
            # Its first track now has no clips. Keep the song's Solo filter in this slice.
            part['lanes'][discarded_solo['tracks'][0] - 1]['solo'] = True


def solo(document, tracks):
    """The premaster with only `tracks` playing, for a group without external keys."""
    part = board_off(copy(document))
    for index, lane in enumerate(part['lanes'], 1):
        if index not in tracks:
            lane['placements'] = []
            lane.pop('automation', None)
    _prune_lane_groups(part)
    if any(point['value'] for track in tracks
           for point in part['lanes'][track - 1].get('automation', {}).get('repeat', [])):
        # Repeat can sound after the lane's final clip. Removing other lanes
        # must not shorten it. Export uses the loop end as a duration bound;
        # it does not loop. This bound also enters the lane cache key.
        end = song_end_tick(document)
        if song_end_tick(part) < end:
            loop = part['song'].get('loopRegion')
            part['song']['loopRegion'] = [loop[0] if loop else 0, end]
    return part


def ducker_keys(document, tracks):
    """The key tracks required by the group's lane duckers and FX returns."""
    lanes = document['lanes']
    keys = {lanes[t - 1]['ducker']['key'] for t in tracks
            if lanes[t - 1].get('ducker', {}).get('on')}
    keys.update(bus['module']['duckKey'] for bus in document['fxBuses']
                if bus['module'].get('duckKey', 0) and bus['powered'])
    return keys


def keyed_document(document, tracks):
    """The premaster with `tracks` and their key tracks playing, and only `tracks` feeding the FX buses.

    Every other track is silent: it neither reaches the output nor drives a key.
    """
    part = board_off(copy(document))
    part['song']['title'] = 'lane'
    # Keys are measured before their own duckers: keys of keys do not contribute.
    members = set(tracks) | ducker_keys(document, tracks)
    for index, lane in enumerate(part['lanes'], 1):
        if index not in tracks:
            lane['sends'] = [0.0] * 4
            lane.get('automation', {}).pop('sends', None)
        if index not in members:
            lane['placements'] = []
            lane.pop('automation', None)
    _prune_lane_groups(part)
    # Removing unrelated clips must not shorten Repeat on a selected or key track,
    # or start the FX tail before the full song's end. This bound enters the cache key.
    end = song_end_tick(document)
    if song_end_tick(part) < end:
        loop = part['song'].get('loopRegion')
        part['song']['loopRegion'] = [loop[0] if loop else 0, end]
    return part


def stem_files(folder, part, tracks, counts, path):
    """Check the native file counts and select the dry tracks and FX to sum."""
    expected_tracks = {f'lane - Track {index:02d}.wav' for index, lane in enumerate(part['lanes'], 1)
                       if lane['placements']}
    expected_fx = {f'lane - FX {index} return.wav' for index in range(1, 5)}
    files = sorted(folder.glob('*.wav'))
    dry = [file for file in files if file.name in expected_tracks]
    wet = [file for file in files if file.name in expected_fx]
    if not files or (len(dry), len(wet)) != counts or len(dry) + len(wet) != len(files):
        names = ', '.join(file.name for file in files) or 'none'
        raise SystemExit(f'The stem render of {path.stem} reported {counts[0]} tracks and '
                         f'{counts[1]} FX returns but wrote: {names}.')
    selected = {f'lane - Track {track:02d}.wav' for track in tracks} | expected_fx
    return files[0], [file for file in files if file.name in selected]


def keyed_parts(document, tracks, path, wav, data):
    """Extract the selected dry tracks and their FX; key audio stays in separate files."""
    try:
        part = keyed_document(document, tracks)
        atomic_write_text(path, json.dumps(part))
        with TemporaryDirectory(prefix=path.stem + '-parts-', dir=wav.parent) as directory:
            folder = Path(directory)
            counts = run_stems(path, folder, data)
            if counts is None:
                # Native stem export has no parts for a silent song. Its whole mix is silence too.
                run(path, wav, data)
                return
            first_path, selected = stem_files(folder, part, tracks, counts, path)
            rate, first = read_wav(first_path)
            total = np.zeros_like(first)
            for file in selected:
                part_rate, samples = (rate, first) if file == first_path else read_wav(file)
                if part_rate != rate:
                    raise SystemExit(f'The stem sample rates differ for {path}.')
                total = add(total, samples)
            write_wav(wav, rate, total)
    finally:
        path.unlink(missing_ok=True)


def exe_stamp():
    """Size and time of the renderer, so that a new build does not reuse older lane renders."""
    try:
        stat = env.exe().stat()
    except (OSError, SystemExit):
        return ''
    return f'{stat.st_size}:{stat.st_mtime_ns}'


def cacheable_sections(document):
    """Omit only valid sections from the audio cache key.

    Match the native song reader and engine.sections_error. Invalid sections
    must reach the native renderer's validation, even with --no-master.
    """
    song = document['song']
    if 'sections' not in song:
        return True
    sections = song['sections']
    if document['formatVersion'] < 19 or not isinstance(sections, list):
        return False
    previous = -1
    for section in sections:
        if not isinstance(section, dict) or section.keys() != {'startTick', 'name'}:
            return False
        tick, name = section['startTick'], section['name']
        if type(tick) is not int or not previous < tick < MAX_BARS * TICKS_PER_BAR:
            return False
        if not valid_section_name(name):
            return False
        previous = tick
    return True


def cacheable_channel_strip(document):
    """Leave invalid settings in any lane for the native renderer to reject."""
    version = document['formatVersion']
    for lane in document['lanes']:
        eq, compressor = lane.get('eq'), lane.get('compressor')
        if any(value is not None and not isinstance(value, dict) for value in (eq, compressor)):
            return False
        for record, key in ((eq or {}, 'cutSlope'), (lane, 'filterSlope')):
            if key in record and (version < 29 or record[key] not in ('12db', '24db')):
                return False
        for record, key, low, high in (
            (compressor or {}, 'scHpfHz', 20, 250),
            (lane, 'monoBelowHz', 20, 300),
            (lane, 'filterResonance', 0, 100),
        ):
            if key in record:
                value = record[key]
                if version < 29 or type(value) not in (int, float) or not low <= value <= high:
                    return False
    return True


def source_fingerprints(document):
    """Hash directly linked WAVs; None when native source resolution is needed.

    Read each distinct used file once per call. A path alone does not identify
    audio: the owner can replace its contents between rounds.
    """
    # Format 18 is the first that links WAVs directly; later formats keep that layout.
    if document.get('formatVersion') not in range(18, FORMAT_VERSION + 1) or any(document.get(field) for field in
                                                ('libraries', 'missingSamples', 'sampleConflicts')):
        return None
    if not cacheable_sections(document) or not cacheable_channel_strip(document):
        return None
    samples = {sample['id']: sample for sample in document['samples']}
    used = {placement['sampleId'] for lane in document['lanes'] for placement in lane['placements']}
    fingerprints, paths = {}, {}
    for sample_id in used:
        sample = samples.get(sample_id)
        if sample_id < IMPORTED_ID_START or sample is None or sample.get('origin') is not None:
            return None
        path = Path(sample.get('path', ''))
        if not path.is_absolute() or not sample.get('sourceBpm'):
            return None
        try:
            if path not in paths:
                paths[path] = file_digest(path)
        except OSError:
            return None
        fingerprints[sample_id] = paths[path]
    return fingerprints


def lane_key(part, tracks, keyed, fingerprints=None):
    """A hash of what the lane render of `part` depends on.

    Placements name their sample by its record, not by its id, because the ids follow the
    order in which a script adds sounds. Global Solo and master gain also affect
    the output. Cached PCM cannot be rescaled after clipping or nonlinear FX.
    A keyed lane depends on its tracks and every track that still sounds in its
    keyed document: its key tracks.
    """
    if fingerprints is None:
        fingerprints = source_fingerprints(part)
    renderer = exe_stamp()
    if fingerprints is None or not renderer:
        return None
    samples = {s['id']: {k: v for k, v in s.items() if k != 'id'} for s in part['samples']}
    lanes = {}
    for index, lane in enumerate(part['lanes'], 1):
        if index in tracks or (keyed and (lane['placements'] or lane.get('automation'))):
            placements = [dict({k: v for k, v in p.items() if k not in ('id', 'sampleId')},
                               sample=samples[p['sampleId']], audio=fingerprints[p['sampleId']])
                          for p in lane['placements']]
            lanes[index] = dict(lane, placements=placements)
    # Titles and section bookmarks do not change the sound.
    song = {k: v for k, v in part['song'].items() if k not in ('title', 'sections')}
    context = {k: v for k, v in part.items() if k not in
               ('song', 'master', 'fxBuses', 'lanes', 'samples', 'createdAt', 'modifiedAt')}
    inputs = dict(formatVersion=part['formatVersion'], keyed=keyed, tracks=sorted(tracks),
                  anySolo=(any(lane['solo'] for lane in part['lanes'])
                           or any(g.get('solo', False) for g in part['song'].get('laneGroups', []))),
                  song=song, master=part['master'],
                  fxBuses=part['fxBuses'], context=context, lanes=lanes, renderer=renderer)
    if keyed:
        # Earlier keyed renders could cache a lane from an incomplete stem set.
        inputs['stemSchema'] = KEYED_STEMS_SCHEMA
    blob = json.dumps(inputs, sort_keys=True)
    return hashlib.sha256(blob.encode('utf-8')).hexdigest()[:32]


def file_digest(path):
    digest = hashlib.sha256()
    with open(path, 'rb') as source:
        for block in iter(lambda: source.read(1024 * 1024), b''):
            digest.update(block)
    return digest.hexdigest()


class _HashingReader:
    """Forward-only binary reader that computes SHA-256 while streaming."""

    def __init__(self, source):
        self._source = source
        self._digest = hashlib.sha256()

    def read(self, size=-1):
        data = self._source.read(size)
        if data:
            self._digest.update(data)
        return data

    def hexdigest(self):
        return self._digest.hexdigest()


def _check_lane_wav_stream(stream):
    with wave.open(stream, 'rb') as audio:
        if audio.getnchannels() != 2 or audio.getsampwidth() != 2 or audio.getnframes() <= 0:
            raise ValueError('The cached lane is not a stereo PCM16 WAV.')
        remaining = audio.getnframes() * 4
        while remaining:
            block = audio.readframes(min(262144, (remaining + 3) // 4))
            if not block:
                raise ValueError('The cached lane WAV is incomplete.')
            remaining -= len(block)


def check_and_digest_lane_wav(path):
    """Validate a stereo PCM16 WAV and compute its SHA-256 digest in one read."""
    with open(path, 'rb') as source:
        reader = _HashingReader(source)
        _check_lane_wav_stream(reader)
        while reader.read(1024 * 1024):
            pass
        return reader.hexdigest()


def cache_temporary(folder, mode='w+b', encoding=None):
    # A hard link keeps the WAV's mtime. Name the stage with its own creation time.
    prefix = f'{CACHE_TEMPORARY_PREFIX}{time.time_ns()}-'
    return NamedTemporaryFile(mode, dir=folder, prefix=prefix, suffix='.tmp',
                              delete=False, encoding=encoding)


def share(source, destination, expected_digest=None):
    """Publish `source` at `destination` as a hard link, so both names use one file on disk.

    Where a link is not possible (another volume or file system), publish a copy.
    With `expected_digest`, validate the staged WAV and its digest before publication.
    A failure leaves the destination intact.
    """
    with cache_temporary(destination.parent) as temporary:
        path = Path(temporary.name)
    try:
        path.unlink()
        try:
            os.link(source, path)
        except OSError:
            shutil.copyfile(source, path)
        if expected_digest is not None:
            if check_and_digest_lane_wav(path) != expected_digest:
                raise ValueError('The cached lane WAV does not match its digest.')
        os.replace(path, destination)
    finally:
        path.unlink(missing_ok=True)


def from_cache(cache, key, wav):
    """Link a complete cached lane at `wav`; treat a missing or damaged entry as a miss.

    An entry whose contents no longer match the digest recorded at publication is damaged:
    a program wrote into a lane file that shares the entry's storage.
    """
    entry = cache / CACHE_VERSION / f'{key}.wav'
    try:
        recorded = entry.with_suffix('.sha256')
        share(entry, wav, expected_digest=recorded.read_text(encoding='ascii').strip())
    except (OSError, EOFError, ValueError, wave.Error):
        return False
    try:
        os.utime(entry)
    except OSError:
        pass  # Another render can prune the entry after the link.
    return True


def to_cache(cache, key, wav):
    """Publish one complete lane in the cache. The entry shares the lane file's storage."""
    folder = cache / CACHE_VERSION
    try:
        folder.mkdir(parents=True, exist_ok=True)
        digest = file_digest(wav)
        entry = folder / f'{key}.wav'
        share(wav, entry)
        temporary = cache_temporary(folder, 'w', encoding='ascii')
        try:
            with temporary:
                temporary.write(digest + '\n')
            os.replace(temporary.name, entry.with_suffix('.sha256'))
        finally:
            Path(temporary.name).unlink(missing_ok=True)
    except OSError:
        pass  # Cache failure must not discard a successful render.


def prune_cache(cache, limit=CACHE_LIMIT):
    """Delete the least recently used renders until the cache holds at most `limit` bytes.

    Also delete abandoned digest and temporary files after the grace period."""
    folder = cache / CACHE_VERSION
    stale = time.time() - STALE_TEMPORARY_SECONDS
    for digest in folder.glob('*.sha256'):
        try:
            if (CACHE_KEY.fullmatch(digest.stem) and not digest.with_suffix('.wav').exists()
                    and digest.stat().st_mtime < stale):
                digest.unlink(missing_ok=True)
        except OSError:
            continue
    for temporary in folder.glob(f'{CACHE_TEMPORARY_PREFIX}*.tmp'):
        try:
            match = CACHE_TEMPORARY.fullmatch(temporary.name)
            if match and int(match[1]) < stale * 1e9:
                temporary.unlink(missing_ok=True)
        except OSError:
            continue
    entries = []
    for entry in folder.glob('*.wav'):
        if not CACHE_KEY.fullmatch(entry.stem):
            continue
        try:
            stat = entry.stat()
            entries.append((stat.st_mtime, stat.st_size, entry))
        except OSError:
            continue
    entries.sort()
    total = sum(size for _, size, _ in entries)
    for _, size, entry in entries:
        if total <= limit:
            break
        try:
            entry.unlink(missing_ok=True)
            entry.with_suffix('.sha256').unlink(missing_ok=True)
            total -= size
        except OSError:
            continue


def render_lanes(document, groups, out, jobs=None, cache=None):
    """Render every lane alone, `jobs` at a time; lane name to its WAV.

    With a `cache` folder, a lane whose render inputs did not change since an earlier render
    comes from the cache instead of a new render.
    """
    try:
        saved_lane_groups(document)
    except ValueError as error:
        raise SystemExit(str(error)) from error
    jobs = jobs or max(1, min(MAX_JOBS, (os.cpu_count() or 2) // 2))
    fingerprints = source_fingerprints(document) if cache else None
    data_root = out.parent if out.name.startswith(FIT_STAGE_PREFIX) else out

    def one(item):
        name, tracks = item
        stem = f'lane-{min(tracks):02d}'
        wav = out / f'{stem}.wav'
        data = data_root / '.data' / stem
        keys = ducker_keys(document, tracks) - set(tracks)
        key = None
        if cache and fingerprints is not None:
            part = solo(document, tracks) if not keys else keyed_document(document, tracks)
            key = lane_key(part, tracks, bool(keys), fingerprints)
            if key is not None and from_cache(cache, key, wav):
                return name, wav
        # Both render paths replace the WAV atomically, also when it is a cache link.
        with TemporaryDirectory(prefix=f'{stem}-', dir=out) as directory:
            path = Path(directory) / f'{stem}.mixjam'
            if not keys:
                path.write_text(json.dumps(solo(document, tracks)), encoding='utf-8')
                run(path, wav, data)
            else:
                keyed_parts(document, tracks, path, wav, data)
        # Do not publish under an earlier identity when a source or the renderer
        # changed while the native command ran.
        if cache and key is not None and key == lane_key(part, tracks, bool(keys)):
            to_cache(cache, key, wav)
        return name, wav

    stopped = threading.Event()

    def run_unless_stopped(item):
        if stopped.is_set():
            return None
        try:
            return one(item)
        except BaseException:
            # Stop the next queued lane before the coordinator gets to cancel futures.
            stopped.set()
            raise

    # Lower the calling thread before workers inherit its priority on Linux.
    contain()
    with ThreadPoolExecutor(jobs) as pool:
        futures = []
        try:
            for item in groups.items():
                futures.append(pool.submit(run_unless_stopped, item))
            wait(futures, return_when=FIRST_EXCEPTION)
        finally:
            stopped.set()
            for future in futures:
                future.cancel()
        for future in futures:
            if not future.cancelled():
                error = future.exception()
                if error is not None:
                    raise error
        lanes = dict(future.result() for future in futures)
    if cache:
        prune_cache(cache)
    return lanes


def _fitted_gain(base_gain, peak, target_db, saved_gain=None):
    if not math.isfinite(target_db) or target_db > 0:
        raise SystemExit('The gain target must be finite and at or below 0 dBFS.')
    if peak <= 0:
        raise SystemExit('The premaster is silent. Check the song for missing sounds.')
    fitted = round(base_gain * 10 ** (target_db / 20) / peak, 6)
    # Match the song reader's mixer gain limit. Do not replace a valid song
    # with a value that the application will reject on the next render.
    if not math.isfinite(fitted) or not 0 < fitted <= 4.0:
        raise SystemExit('The required master gain is outside 0 to 4. Adjust the lane gains first.')
    reference = base_gain if saved_gain is None else saved_gain
    if reference > 0 and abs(20 * math.log10(fitted / reference)) < GAIN_TOLERANCE_DB:
        fitted = reference
    return fitted


def fit_gain(song, peak, target_db, part_peaks=(), render_gain=None):
    """Set the master gain so that a premaster now peaking at `peak` (linear) peaks at target_db;
    save the song; return the factor the rendered audio scales by.

    Check optional (name, peak) parts before saving: cancellation can keep the
    premaster in range while a scaled lane or role stem exceeds PCM full scale.
    """
    if not math.isfinite(target_db) or target_db > 0:
        raise SystemExit('The gain target must be finite and at or below 0 dBFS.')
    if peak <= 0:
        raise SystemExit('The premaster is silent. Check the song for missing sounds.')
    document = json.loads(song.read_text(encoding='utf-8'))
    saved_gain = document['song']['masterGain']
    base_gain = saved_gain if render_gain is None else render_gain
    fitted = _fitted_gain(base_gain, peak, target_db, saved_gain=saved_gain)
    scale = fitted / base_gain
    for name, part_peak in part_peaks:
        if part_peak * scale > 1.0:
            raise SystemExit(f'The fitted {name} exceeds full scale. '
                             'Lower the gain target or adjust the lane gains.')
    document['song']['masterGain'] = fitted
    if 'master' in document:
        document['master'] = with_active_limiter(document['master'])
    atomic_write_text(song, json.dumps(document, indent=1))
    return scale


def _publish_lanes(lanes, out, scale=1.0):
    """Write or move rendered lanes to `out`, leaving shared cache entries unscaled."""
    published = {}
    for name, wav in lanes.items():
        destination = out / wav.name
        if scale != 1.0:
            lane_rate, data = read_wav(wav)
            write_wav(destination, lane_rate, data * scale)
        elif wav != destination:
            os.replace(wav, destination)
        published[name] = destination
    return published


def positive_int(text):
    """An argparse type for a whole number of at least 1."""
    try:
        value = int(text)
    except ValueError:
        raise argparse.ArgumentTypeError(f'{text!r} is not a whole number') from None
    if value < 1:
        raise argparse.ArgumentTypeError(f'{text!r} is not at least 1')
    return value


def parse_arguments(argv):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0],
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('song', type=Path)
    parser.add_argument('out', type=Path)
    parser.add_argument('--fit-gain', type=float, metavar='DBFS')
    parser.add_argument('--jobs', type=positive_int, metavar='N')
    parser.add_argument('--no-master', action='store_true')
    caching = parser.add_mutually_exclusive_group()
    caching.add_argument('--cache', type=Path, metavar='DIR')
    caching.add_argument('--no-cache', action='store_true')
    return parser.parse_args(argv)


def main():
    arguments = parse_arguments(sys.argv[1:])
    song, out, jobs = arguments.song, arguments.out, arguments.jobs
    out.mkdir(parents=True, exist_ok=True)
    cache = None if arguments.no_cache else (arguments.cache or out.resolve().parent / 'lane-cache')
    document = json.loads(song.read_text(encoding='utf-8'))
    meta = read_meta(song)
    groups = lane_groups(document, meta)
    if not groups:
        raise SystemExit('The song has no clips.')
    master = None if arguments.no_master or jobs == 1 else MasterRender(song, out)
    try:
        master = render_parts(arguments, document, meta, groups, cache, master)
        if not arguments.no_master:
            master = master or MasterRender(song, out)
            master.finish()
    finally:
        if master:
            master.stop()


def render_parts(arguments, document, meta, groups, cache, master):
    """Render the lanes, fit the gain and write everything except the master.

    Return the master render that matches the saved song, or None if none runs.
    """
    song, out, jobs = arguments.song, arguments.out, arguments.jobs
    started = document
    roles = lane_roles(groups, meta)
    peaks = {}
    lanes = render_lanes(document, groups, out, jobs, cache)
    rate, premaster, stems = mix_down(lanes, roles, peaks)
    if arguments.fit_gain is not None:
        target = arguments.fit_gain
        if not math.isfinite(target) or target > 0:
            raise SystemExit('The gain target must be finite and at or below 0 dBFS.')
        with TemporaryDirectory(prefix=FIT_STAGE_PREFIX, dir=out) as stage_dir:
            stage = Path(stage_dir)
            if ducker_keys(document, range(1, len(document['lanes']) + 1)):
                trial = copy(document)
                changed = False
                for _ in range(5):
                    peak = float(np.abs(premaster).max())
                    if peak > 0 and abs(20 * math.log10(peak) - target) <= 0.05:
                        break
                    fitted = _fitted_gain(trial['song']['masterGain'], peak, target)
                    if fitted == trial['song']['masterGain']:
                        break
                    trial['song']['masterGain'] = fitted
                    if 'master' in trial:
                        trial['master'] = with_active_limiter(trial['master'])
                    changed = True
                    peaks.clear()
                    lanes = render_lanes(trial, groups, stage, jobs, cache)
                    rate, premaster, stems = mix_down(lanes, roles, peaks)
                if changed:
                    atomic_write_text(song, json.dumps(trial, indent=1))
                    document = trial
                    lanes = _publish_lanes(lanes, out)
                peak = float(np.abs(premaster).max())
                actual = 20 * math.log10(peak) if peak > 0 else -math.inf
                if abs(actual - target) > 0.05:
                    print(f'The gain fit stopped after five changes. The peak is {actual:.2f} dBFS '
                          f'and the target is {target:.2f} dBFS.',
                          file=sys.stderr)
            else:
                trial = copy(document)
                render_gain = trial['song']['masterGain']
                for _ in range(5):
                    peak = float(np.abs(premaster).max())
                    max_lane = max(peaks.values(), default=0.0)
                    if max_lane < LIMITED_PEAK:
                        break
                    if (peak > 0 and abs(20 * math.log10(peak) - target) < GAIN_TOLERANCE_DB
                            and max_lane < LIMITED_CEILING_PEAK):
                        break
                    if peak <= 0:
                        raise SystemExit('The premaster is silent. Check the song for missing sounds.')
                    # Limited lanes do not scale. Probe below the lane ceiling first.
                    factor = min(10 ** (target / 20) / peak, PROBE_PEAK / max_lane)
                    next_gain = round(render_gain * factor, 6)
                    if not math.isfinite(next_gain) or not 0 < next_gain <= 4.0:
                        raise SystemExit('The required master gain is outside 0 to 4. '
                                         'Adjust the lane gains first.')
                    if next_gain == render_gain:
                        break
                    render_gain = next_gain
                    trial['song']['masterGain'] = render_gain
                    peaks.clear()
                    lanes = render_lanes(trial, groups, stage, jobs, cache)
                    rate, premaster, stems = mix_down(lanes, roles, peaks)
                peak = float(np.abs(premaster).max())
                max_lane = max(peaks.values(), default=0.0)
                part_peaks = [(f'lane "{name}"', peaks[name]) for name in lanes]
                part_peaks.extend((f'stem "{role}"', float(np.abs(stem).max()))
                                  for role, stem in stems.items())
                scale = fit_gain(song, peak, target, part_peaks, render_gain=render_gain)
                if (max_lane >= LIMITED_PEAK and peak > 0
                        and not (abs(20 * math.log10(peak) - target) < GAIN_TOLERANCE_DB
                                 and max_lane < LIMITED_CEILING_PEAK)):
                    print(f'The gain fit stopped after five changes with a lane at '
                          f'{20 * math.log10(max_lane):.2f} dBFS.',
                          file=sys.stderr)
                if scale != 1.0:
                    premaster *= scale
                    stems = {role: stem * scale for role, stem in stems.items()}
                lanes = _publish_lanes(lanes, out, scale)
        saved = json.loads(song.read_text(encoding='utf-8'))
        document = saved
        print(f'master gain {saved["song"]["masterGain"]}')
        if master and saved != started:
            master.stop()
            master = MasterRender(song, out)
    write_wav(out / 'premaster.wav', rate, premaster)
    for role, stem in stems.items():
        write_wav(out / f'stem-{role}.wav', rate, stem)
    lines = audible.audibility(document, groups, rate, premaster.mean(axis=1),
                               lambda name: read_wav(lanes[name])[1].mean(axis=1), jobs)
    (out / 'audible.txt').write_text('\n'.join(lines) + '\n', encoding='utf-8')
    return master


if __name__ == '__main__':
    main()
