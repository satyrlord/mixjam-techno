"""Stress Player and Editor transitions in an isolated native release session.

This check opens two windows and plays a synthetic mix with -26 dB limiter gain.
Run from the checkout with Python and NumPy. See docs/development/verification.md.
"""
import argparse
from contextlib import contextmanager, suppress
import hashlib
import json
import os
from pathlib import Path
import platform
import socket
import struct
import subprocess
import sys
import tempfile
import time
import wave

import numpy as np

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'tools' / 'song'))
import mixjam  # noqa: E402

EXE = ROOT / 'target' / 'release' / 'mixjam-techno.exe'
TRACKS, BARS, RATE, BPM = 64, 16, 44100, 140
GAIN_DB = -26
PLAY = 'Play / pause (Space)'


def check(condition, message):
    if not condition:
        raise RuntimeError(message)


def fixture(root, extra):
    """Build the song and a library with a different PCM payload for every entry."""
    sounds = root / 'sounds'
    instruments = sounds / 'Sequence'
    instruments.mkdir(parents=True)
    song = mixjam.Song('Player transition test', bpm=BPM)
    song.master = mixjam.board(softClip={}, tape={}, busCompressor={}, imaging={},
                               limiter=dict(gain=GAIN_DB))
    effects = [mixjam.delay(), mixjam.reverb(), mixjam.drive(), mixjam.reverb('Dark Hall')]
    for index, effect in enumerate(effects, 1):
        song.bus(index, effect, return_level=0.25)

    t = np.arange(round(RATE * 240 / BPM)) / RATE
    # A sustained component exposes even short holes. The chirp, stereo
    # phase and per-bar levels let the comparison distinguish repeated bars.
    for track in range(1, TRACKS + 1):
        phase = 2 * np.pi * ((55 + 7 * track) * t + (track % 11) * t**2)
        env = 0.06 + 0.16 * np.exp(-15 * (t % (60 / BPM)))
        source = instruments / f'Voice {track:02}.wav'
        mixjam.write_wav(source, RATE, env[:, None] * np.column_stack(
            [np.sin(phase), np.sin(phase + track / 17)]))
        song.lane(track, f'Voice {track}', 'sequence', gain_db=-24,
                  pan=((track % 9) - 4) / 5, sends=(.12, .15, .09, .08))
        if track <= 16:
            song.eq(track, midDb=-2, midHz=800)
        if track <= 8:
            song.drive(track)
            song.compressor(track, threshold=-24)
        for bar in range(BARS):
            song.clip(track, source, bar * 256, 256, gain_db=-0.25 * (bar % 7),
                      reverse=track % 11 == 0, fade_in=1, fade_out=1)
    path = song.save(root / 'Switch.mixjam')
    payload = (8000 * np.sin(2 * np.pi * 227 * t[:16384])).astype('<i2')
    for index in range(extra):
        group = sounds / f'Bank {index % 8}'
        group.mkdir(exist_ok=True)
        payload[:2] = np.frombuffer(struct.pack('<I', index), dtype='<i2')
        with wave.open(str(group / f'Unused {index:05}.wav'), 'wb') as out:
            out.setparams((1, 2, RATE, 0, 'NONE', ''))
            out.writeframes(payload.tobytes())
    return sounds, path


def read_capture(path):
    """Read the flight recorder's interleaved IEEE float32 RIFF data."""
    with path.open('rb') as stream:
        header = stream.read(12)
        check(header[:4] == b'RIFF' and header[8:] == b'WAVE', 'Expected a RIFF WAV capture.')
        rate = channels = None
        while True:
            chunk = stream.read(8)
            check(len(chunk) == 8, 'Missing WAV data.')
            name, size = struct.unpack('<4sI', chunk)
            data = stream.read(size)
            check(len(data) == size, 'Truncated WAV chunk.')
            if size % 2:
                stream.read(1)
            if name == b'fmt ':
                code, channels, rate, _, _, bits = struct.unpack_from('<HHIIHH', data)
                if code == 0xfffe and len(data) >= 40:
                    code = struct.unpack_from('<H', data, 24)[0]
                check(code == 3 and bits == 32 and channels in (1, 2) and rate > 0,
                      'Expected mono or stereo float32 output.')
            if name == b'data':
                check(rate and size % (4 * channels) == 0, 'Invalid capture frame layout.')
                return rate, np.frombuffer(data, dtype='<f4').reshape(-1, channels)


def last_run(samples, rate, position):
    """Locate the latest start after silence and verify that the ring still contains it."""
    check(np.isfinite(samples).all(), 'Non-finite callback output.')
    active = np.flatnonzero(np.any(samples != 0, axis=1))
    check(active.size, 'The device capture is silent.')
    gaps = np.flatnonzero(np.diff(active) > rate * .25)
    first = int(active[gaps[-1] + 1] if gaps.size else active[0])
    check(first >= rate * .25, 'Missing start of playback. Reduce the number of cycles.')
    run = samples[first:]
    check(len(run) > rate, 'The captured run is too short.')
    # The session position is read just before taking the ring snapshot.
    check(abs(len(run) / rate - position / RATE) < .15,
          'The capture does not cover the expected run. Check for a gap or a wrapped ring.')
    return run


def compare(actual, reference):
    check(actual.shape[1:] == reference.shape[1:] and len(reference) >= len(actual),
          'The uninterrupted reference must cover every captured frame.')
    diff = np.abs(actual - reference[:len(actual)])
    changed = np.flatnonzero(np.any(diff != 0, axis=1))
    return dict(frames=len(actual), changed_frames=int(changed.size),
                first_change=int(changed[0]) if changed.size else None,
                peak_difference=float(diff.max()))


class Window:
    def __init__(self, data, port):
        self.port = str(port)
        self.folder_setting = data / 'sample-folder.json'
        self.env = dict(os.environ, MIXJAM_TECHNO_DATA_DIR=str(data))
        for key in list(self.env):
            if key.startswith('MIXJAM_TECHNO_CAPTURE_'):
                del self.env[key]

    def request(self, *args):
        reply = subprocess.run([EXE, 'agent', '--port', self.port, *args], env=self.env,
                               capture_output=True, timeout=45)
        result = json.loads(reply.stdout)
        check(result.get('ok'), f'{args[0]} failed. {result.get("error", "No result")}')
        status = result.get('status') or {}
        check(not status.get('error'), status.get('text'))
        return result

    def control(self, label):
        nodes = self.request('ui', 'contains=' + label)['nodes']
        matches = [node for node in nodes if node['label'] == label and node['enabled']]
        check(len(matches) == 1, f'Expected one enabled control named {label}.')
        return matches[0]

    def click(self, label):
        self.control(label)
        self.request('click', 'target=' + label)

    def close(self, *, cleanup=False):
        result = self.request('quit')
        if cleanup and result.get('modal') == 'Save your changes?':
            self.click('Discard changes')
            return
        check(result.get('closing'), 'Quit did not close the application.')

    def state(self, player, samples, playing, *, wait=True):
        if wait:
            self.request('wait', 'idle=true', 'timeout_ms=35000')
        s = self.request('state')
        song = s['song']
        check(('Player' in s['windows']) == player, 'Unexpected workspace.')
        check(s['modal'] is None, f'Unexpected modal {s["modal"]}.')
        check(s['transport']['playing'] == playing, 'Unexpected transport state.')
        check(len(song['clips']) == TRACKS * BARS and len(song['tracks']) == TRACKS,
              'The arrangement changed.')
        check(not song['master_bypass'] and all(not t['muted'] and not t['solo']
                                               and t['clips'] == BARS for t in song['tracks']),
              'The stress mix no longer has all tracks and the master active.')
        check(sum(t['drive']['on'] for t in song['tracks']) == 8
              and sum(t['compressor_on'] for t in song['tracks']) == 8
              and sum(t['eq_on'] for t in song['tracks']) == 16,
              'Channel effects changed.')
        check(sum(b['powered'] and b['effect'] != 'Empty' for b in song['fx_buses']) == 4,
              'A return bus is inactive.')
        check(not song['missing_samples'] and not song['unsaved'], 'Song changed or lost audio.')
        check(song['library']['samples'] == samples, f'Expected {samples} samples.')
        if player:
            check(not song['library']['folders'] and not s['busy']['scan'],
                  'Player retained a library or a pending scan.')
        return s


@contextmanager
def session(root, sounds, song):
    data = root / 'data'
    data.mkdir()
    with socket.socket() as sock:
        sock.bind(('127.0.0.1', 0))
        window = Window(data, sock.getsockname()[1])
    log = root / 'gui.log'
    with log.open('wb') as output:
        process = subprocess.Popen([EXE, 'gui', '--agent-port', window.port, '--samples',
                                    sounds, '--mix', song], env=window.env, stdout=output,
                                   stderr=subprocess.STDOUT, creationflags=subprocess.CREATE_NO_WINDOW)
        try:
            until = time.monotonic() + 30
            marker = f'Agent control: 127.0.0.1:{window.port}'.encode()
            while marker not in log.read_bytes():
                check(process.poll() is None and time.monotonic() < until, f'See {log}.')
                time.sleep(.05)
            yield window
            check(process.poll() is None, 'Application exited before Quit.')
            window.close()
            check(process.wait(timeout=20) == 0, 'Application failed on shutdown.')
        finally:
            if process.poll() is None and marker in log.read_bytes():
                with suppress(RuntimeError, subprocess.SubprocessError, ValueError, OSError):
                    window.close(cleanup=True)
                    process.wait(timeout=10)
            if process.poll() is None:
                # Limit fallback cleanup to the process started by this run.
                process.terminate()
                process.wait(timeout=10)


def diagnostics(window, label, report):
    result = window.request('capture', 'reason=' + label)
    state = result['state']
    transport = state['session']['transport']
    counters = state['callback']
    info = state['device']
    rate, samples = read_capture(Path(result['folder']) / 'device.wav')
    report[label] = dict(rate=rate, channels=samples.shape[1], callback=counters,
                         position_frames=transport['position_frames'],
                         last_callback_frames=info['last_callback_frames'],
                         last_period_us=info['last_callback_period_micros'])
    check(transport['limiter_gain_db'] == GAIN_DB, 'Limiter gain changed.')
    check(not counters['stream_errors'] and not counters['non_finite_samples_replaced'],
          'The audio device reported an error or non-finite samples.')
    return samples, rate, transport


def capture(window, label, report):
    samples, rate, transport = diagnostics(window, label, report)
    check(transport['playing_mix'] and not transport['seek_pending'], 'Transport stopped or sought.')
    return last_run(samples, rate, transport['position_frames'])


def transitions(window, full, cycles, report):
    """Return during setup, complete a cold scan, then exercise the warm cache."""
    check(not window.folder_setting.exists(), 'Player published a folder setting at startup.')
    window.click(PLAY)
    time.sleep(.35)
    before = window.request('analyzer')
    tick = 0
    for cycle in range(cycles + 1):
        start = time.monotonic()
        window.click('Edit')
        if cycle == 0:
            window.control('Player')
            s = window.request('state')
            check(s['busy']['scan'] and not s['modal'], 'No nonblocking scan observed.')
            check(s['song']['library']['samples'] == TRACKS, 'Premature catalog adoption.')
            report['in_flight'] = s['busy']['scan']['files_done']
        else:
            s = window.state(False, full, True)
            check(window.folder_setting.is_file(), 'Editor did not adopt the folder setting.')
        check(s['transport']['playing'] and s['transport']['cursor_tick'] > tick,
              'Editor playback stalled or rewound.')
        tick = s['transport']['cursor_tick']
        elapsed = round(1000 * (time.monotonic() - start))
        report['editor_ms'].append(elapsed)
        if cycle == cycles:
            break
        if cycle == 0:
            window.request('click', 'target=Player')
        else:
            window.click('Player')
        s = window.state(True, TRACKS, True, wait=False)
        if cycle == 0:
            check(not window.folder_setting.exists(), 'First scan completed before the return.')
            report['cancelled_before_adoption'] = True
        check(s['transport']['cursor_tick'] > tick, 'Player playback stalled or rewound.')
        tick = s['transport']['cursor_tick']
        check(window.control('Limiter gain')['number'] == GAIN_DB, 'Limiter gain changed.')
    after = window.request('analyzer')
    check('Visualizer' in s['windows'] and before['run'] == after['run']
          and after['frames_analyzed'] > before['frames_analyzed'] > 0,
          'The analyzer stopped or playback restarted.')
    report['analyzer_run'] = after['run']
    actual = capture(window, 'transitions', report)
    window.click('Stop')
    check(window.state(False, full, False)['transport']['cursor_tick'] == 0, 'Stop did not rewind.')
    time.sleep(.55)
    window.click(PLAY)
    time.sleep(len(actual) / report['transitions']['rate'] + .4)
    reference = capture(window, 'reference', report)
    window.click('Stop')
    check(report['transitions']['rate'] == report['reference']['rate'], 'Device rate changed.')
    report['comparison'] = compare(actual, reference)
    check(report['comparison']['changed_frames'] == 0, str(report['comparison']))


def loop_and_discard(window, full, report, song):
    window.request('set_loop', 'first_bar=1', 'last_bar=1')
    window.request('wait', 'idle=true')
    window.click(PLAY)
    time.sleep(2.2)
    s = window.request('state')
    check(s['transport']['playing'] and 0 < s['transport']['cursor_tick'] < 256,
          'Playback did not wrap in the first bar.')
    run = window.request('analyzer')['run']
    window.click('Player')
    window.click('Save changes')
    saved = window.state(True, TRACKS, True)
    saved_bytes = song.read_bytes()
    check(saved['song']['loop_bars'] == [1, 1]
          and json.loads(saved_bytes)['song']['loopRegion'] == [0, 256],
          'Save did not keep the first-bar loop.')
    time.sleep(1.95)
    check(window.state(True, TRACKS, True)['transport']['cursor_tick'] > 256,
          'Player stayed inside the Editor loop.')
    check(window.request('analyzer')['run'] == run, 'Releasing the loop restarted playback.')
    window.click('Edit')
    start = window.state(False, full, True)['transport']['cursor_tick']
    window.request('set_sections', 'sections=[{"bar":1,"name":"Temporary"}]')
    window.click('Player')
    window.click('Cancel')
    check(window.request('state')['song']['unsaved'], 'Cancel lost the edit.')
    window.click('Player')
    window.click('Discard changes')
    s = window.state(True, TRACKS, True)
    check(not s['song']['sections'] and s['transport']['cursor_tick'] > start,
          'Discard lost the playhead or kept a discarded section.')
    check(s['song']['loop_bars'] == [1, 1] and song.read_bytes() == saved_bytes,
          'Discard changed the saved song or lost its loop.')
    window.click(PLAY)
    paused = window.state(True, TRACKS, False)['transport']['cursor_tick']
    window.click('Edit')
    check(window.state(False, full, False)['transport']['cursor_tick'] == paused, 'Edit moved Pause.')
    window.click('Player')
    check(window.state(True, TRACKS, False)['transport']['cursor_tick'] == paused, 'Return moved Pause.')
    window.click('Edit')
    window.state(False, full, False)
    diagnostics(window, 'after_discard', report)
    report['late_callbacks'] = report['after_discard']['callback']['late_callbacks']


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--files', type=int, default=4096, help='Additional library WAVs')
    parser.add_argument('--cycles', type=int, default=4, help='Playing round trips before comparison')
    args = parser.parse_args()
    if args.files < 1 or args.cycles < 2:
        parser.error('Use at least one unused file and two cycles.')
    check(EXE.is_file(), 'Build the native release first.')
    parent = ROOT / 'tmp' / 'evidence' / 'player-stress'
    parent.mkdir(parents=True, exist_ok=True)
    root = Path(tempfile.mkdtemp(dir=parent))
    print(f'Evidence in {root}', flush=True)
    report = dict(platform=platform.platform(), cpu=platform.processor(), tracks=TRACKS,
                  clips=TRACKS * BARS, cycles=args.cycles, library=TRACKS + args.files,
                  gain_db=GAIN_DB, editor_ms=[], passed=False)
    try:
        sounds, song = fixture(root, args.files)
        original = hashlib.sha256(song.read_bytes()).digest()
        with session(root, sounds, song) as window:
            report['version'] = window.state(True, TRACKS, False)['version']
            check(window.control('Limiter gain')['number'] == GAIN_DB, 'Saved gain was not loaded.')
            window.click('Visualizer')
            transitions(window, TRACKS + args.files, args.cycles, report)
            check(hashlib.sha256(song.read_bytes()).digest() == original,
                  'A mode switch wrote to the song.')
            loop_and_discard(window, TRACKS + args.files, report, song)
        report['passed'] = True
        if report['late_callbacks']:
            print('Warning: one or more callback fills exceeded their frame budget.', flush=True)
    finally:
        text = json.dumps(report, indent=2)
        (root / 'report.json').write_text(text, encoding='utf-8')
        print(text)


if __name__ == '__main__':
    main()
