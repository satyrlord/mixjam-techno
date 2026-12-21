#requires -Version 7.0
param(
    [string]$Executable = '',
    [string]$OutputDirectory = '',
    [ValidateSet('studio', 'aero', 'vintage')]
    [string[]]$Themes = @('studio', 'aero', 'vintage'),
    [ValidateSet('1440x1000', '1024x768', '960x720')]
    [string[]]$Sizes = @('1440x1000', '1024x768', '960x720'),
    # Captures run in parallel. Each case has its own process, data folder, and file.
    [ValidateRange(1, 32)]
    [int]$Jobs = [Math]::Max(1, [Math]::Min(8, [Environment]::ProcessorCount / 2)),
    [ValidateSet('player', 'arrangement', 'sections', 'sample-details', 'transport-focus', 'mixer', 'mixer-dense', 'mixer-empty', 'mixer-states', 'mixer-eq', 'libraries', 'library-tempos', 'library-expanded', 'library-providers', 'follow', 'step-synth', 'step-synth-effects', 'step-synth-micro', 'step-synth-filter', 'step-synth-tools', 'step-synth-drum-tools', 'step-synth-probability', 'step-synth-flam', 'step-synth-roll', 'step-synth-tin', 'step-synth-thunder', 'step-synth-twin', 'step-synth-ghost', 'step-synth-dusty', 'step-synth-osc', 'effects', 'effects-expanded', 'master', 'master-active', 'master-reordered', 'master-end', 'master-metering', 'master-bypass', 'master-deep-edit', 'master-deep-edit-eq', 'master-deep-edit-trim', 'master-deep-edit-lift', 'master-deep-edit-imaging', 'master-deep-edit-tape', 'master-deep-edit-comp', 'master-deep-edit-multiband', 'master-deep-edit-limiter', 'fx-board', 'fx-deep-edit', 'fx-deep-edit-delay', 'fx-deep-edit-reverb', 'clip-fades', 'automation', 'automation-menu', 'edit', 'stretch', 'help', 'unsaved', 'import', 'recorded-take', 'import-details', 'first-run', 'sparse', 'track64', 'missing', 'missing-details', 'missing-effects', 'missing-edit', 'missing-stretch', 'missing-step-synth', 'sample-conflicts', 'album-review', 'album-review-filtered', 'album-review-page', 'album-review-missing', 'options-audio', 'options-workspace', 'options-libraries', 'options-visualizer', 'options-updates', 'options-unapplied', 'options-discard', 'rail-icons', 'boards-folded', 'maximised', 'sounds-panel', 'overview-folded', 'inspector-song', 'inspector-track', 'inspector-clip', 'inspector-clips', 'command-list')]
    [string[]]$Views = @()
)

if ($Views.Count -eq 0) {
    $attr = (Get-Command $PSCommandPath).Parameters['Views'].Attributes |
        Where-Object { $_ -is [System.Management.Automation.ValidateSetAttribute] } |
        Select-Object -First 1
    $Views = @($attr.ValidValues)
}

$ErrorActionPreference = 'Stop'
$projectRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
if (-not $Executable) { $Executable = Join-Path $projectRoot 'target\release\mixjam-techno.exe' }
if (-not $OutputDirectory) { $OutputDirectory = Join-Path $projectRoot 'tmp\evidence\ui\redesign' }
$Executable = [IO.Path]::GetFullPath($Executable)
$OutputDirectory = [IO.Path]::GetFullPath($OutputDirectory)
if (-not (Test-Path -LiteralPath $Executable -PathType Leaf)) {
    throw 'Build the native release executable before UI verification.'
}

# Python runs capture children with an isolated environment and a fixed timeout.
# Each run has a new directory. Existing evidence and user settings stay intact.
@'
from copy import deepcopy
import ctypes
from datetime import datetime, timezone
from hashlib import sha256
import json
import math
import os
from pathlib import Path
import platform
import shutil
import struct
import subprocess
import sys
import time
import wave
from concurrent.futures import ThreadPoolExecutor, as_completed

exe = Path(sys.argv[1]).resolve()
base = Path(sys.argv[2]).resolve()
sizes, views, themes = [list(dict.fromkeys(arg.split(','))) for arg in sys.argv[3:6]]
if not all(sys.argv[3:6]):
    raise SystemExit('Select at least one size, view, and theme.')
jobs = int(sys.argv[6])
# The window must fit on the screen, because the capture is of the whole window.
screen = (ctypes.windll.user32.GetSystemMetrics(0), ctypes.windll.user32.GetSystemMetrics(1))
too_big = [size for size in sizes
           if any(int(side) > limit for side, limit in zip(size.split('x'), screen))]
if too_big:
    raise SystemExit(f'These sizes do not fit the {screen[0]}x{screen[1]} screen: {", ".join(too_big)}')
root = base / datetime.now(timezone.utc).strftime('%Y%m%dT%H%M%S%fZ')
root.mkdir(parents=True, exist_ok=False)
sounds = root / 'samples'

definitions = [
    ('Drum', 'Analog kick', 55, 1),
    ('Drum', 'Broken rhythm', 110, 2),
    ('Drum', 'Closed hats', 880, 1),
    ('Bass', 'Low orbit', 65, 2),
    ('Bass', 'Rubber pulse', 82, 2),
    ('Sequence', 'Glass sequence', 220, 4),
    ('Sequence', 'Prism arpeggio', 330, 2),
    ('Sphere', 'Night atmosphere', 165, 4),
    ('Effect', 'Signal transition', 440, 1),
    ('Voice', 'Voce și ritm', 275, 2),
    ('Loop', 'Late night loop', 125, 2),
    ('Loop', 'Motor city', 180, 4),
]
sample_rate = 22050
samples = []
for index, (group, name, frequency, bars) in enumerate(definitions):
    folder = sounds / group
    folder.mkdir(parents=True, exist_ok=True)
    path = folder / f'{name}.wav'
    frame_count = round(sample_rate * 240 / 140 * bars)
    audio = bytearray(frame_count * 2)
    for frame in range(frame_count):
        phase = frame / sample_rate
        envelope = math.exp(-12 * (phase % (60 / 140)))
        value = int(6000 * envelope * math.sin(2 * math.pi * frequency * phase))
        struct.pack_into('<h', audio, frame * 2, value)
    with wave.open(str(path), 'wb') as output:
        output.setnchannels(1)
        output.setsampwidth(2)
        output.setframerate(sample_rate)
        output.writeframes(audio)
    samples.append(dict(id=1000000 + index, name=name, group_name=group,
                        path=str(path), source_bpm=140, origin=None))

# A Step synth sound saved with its pattern beside it, as Save sound
# keeps it. The score draws its clips as notes.
step_notes = {0: 0, 3: 3, 6: 7, 8: 12, 10: 10, 12: 7, 14: 5}
step_folder = sounds / 'Step synth'
step_folder.mkdir(parents=True, exist_ok=True)
step_path = step_folder / 'Lead sequence.wav'
frame_count = round(sample_rate * 240 / 140)
step_frames = frame_count / 16
audio = bytearray(frame_count * 2)
for frame in range(frame_count):
    step = int(frame // step_frames)
    held = max(s for s in step_notes if s <= step)
    phase = (frame - held * step_frames) / sample_rate
    frequency = 220 * 2 ** (step_notes[held] / 12)
    value = int(5000 * math.exp(-6 * phase) * math.sin(2 * math.pi * frequency * phase))
    struct.pack_into('<h', audio, frame * 2, value)
with wave.open(str(step_path), 'wb') as output:
    output.setnchannels(1)
    output.setsampwidth(2)
    output.setframerate(sample_rate)
    output.writeframes(audio)
(step_folder / 'Lead sequence.pattern.json').write_text(json.dumps(dict(
    bpm=140.0, length=16,
    steps=[dict(trig=dict(note=step_notes[step])) if step in step_notes
           else dict(trig='tie') if step < 16 else {} for step in range(64)],
    gate=100, swing=50, accent_db=6.0, slide_ms=60.0, loop_source=False,
    effects=dict(filter=None, echo=None, robotize=None, dirty=0.0, noise=0.0, volume=1.0)),
    indent=2), encoding='utf-8')
step_sample = dict(id=1000000 + len(definitions), name='Lead sequence', group_name='Step synth',
                   path=str(step_path), source_bpm=140, origin=None)

project = dict(schema_version=2, title='Night Shift', author='UI verification',
               bpm=140, master_gain=0.75, pitch_ratio=1,
               tracks=[dict(gain=0.8, pan=0, left_enabled=True, right_enabled=True)
                       for _ in range(64)],
               clips=[], loop_region=[0, 16 * 256], imported_samples=samples,
               import_notices=[], source_notices=[], libraries=[])
for track, sample_index in enumerate((0, 2, 1, 3, 5, 7, 9, 8)):
    bars = definitions[sample_index][3]
    for start in range(0 if track < 4 else 4, 16, bars):
        project['clips'].append(dict(id=len(project['clips']) + 1,
            sample_id=samples[sample_index]['id'], track=track,
            start_tick=start * 256, length_ticks=bars * 256,
            offset_frames=0, gain=1))

def write_project(name, value):
    path = root / f'{name}.json'
    path.write_text(json.dumps(value, ensure_ascii=False, indent=2), encoding='utf-8')
    return path

arrangement = write_project('arrangement', project)
sections_project = deepcopy(project)
sections_project['title'] = 'Section bookmarks'
sections_project['sections'] = [dict(start_tick=bar * 256, name=name) for bar, name in
    ((0, 'Intro'), (4, 'Drift, part I'), (8, 'Break'),
     (12, 'A long section name with space for the ending'))]
sections = write_project('sections', sections_project)
metadata_project = deepcopy(project)
metadata_project['imported_samples'][0]['name'] = 'Știință și ritm — atmosphère originală pentru o noapte foarte lungă'
metadata_details = write_project('sample-details', metadata_project)
import_details_project = deepcopy(project)
import_details_project['title'] = 'Imported song details'
import_details_project['import_notices'] = [dict(source_bpm=146, target_bpm=140)]
import_details_project['source_notices'] = [
    'MixJam v7: the master bus plays through the mastering pedals and the return buses through the FX buses; clip edge fades are not rendered.',
    'MixJam v7 source controls: source 1; saved gain trim 0.75; edge fade 12 ms.',
]
import_details = write_project('import-details', import_details_project)
missing_project = deepcopy(project)
missing_project.update(schema_version=3, title='Missing source recovery', loop_region=[0, 16 * 256])
missing_project['missing_samples'] = [dict(id=1001000, name='Original tape atmosphere', source_bpm=140,
    sample_rate=44100, nominal_ticks=4 * 256, length_inferred=False,
    reference=dict(type='external', path=r'Z:\Original sessions\D3\MIXWAVES\atmosphere.wav', origin='d3'),
    reason='The original WAV file is unavailable.',
    metadata={'Native label 1':'Original tape', 'Native label 2':'atmosphere',
              'Saved sample ID':'10204', 'Declared bars':'4',
              'Native metadata word 1':'12', 'Native metadata word 2':'14986'})]
for track, start in [(0, 0), (1, 4), (6, 8)]:
    missing_project['clips'].append(dict(id=1000+track, sample_id=1001000, track=track,
        start_tick=start * 256, length_ticks=4 * 256, offset_frames=0, gain=1))
missing = write_project('missing', missing_project)
conflicts_project = deepcopy(project)
conflicts_project.update(schema_version=3, title='Choose matching samples')
conflicts_project['imported_samples'][2]['path'] = samples[0]['path']
conflicts_project['sample_conflicts'] = [dict(
    reference=r'D:\Previous sample collection\Drum\Analog kick.wav',
    sample_ids=[samples[0]['id'], samples[2]['id']],
    candidates=[samples[0]['path'], samples[1]['path']], selected=0, confirmed=False,
    source_spans={})]
sample_conflicts = write_project('sample-conflicts', conflicts_project)
sparse_project = deepcopy(project)
sparse_project['title'] = 'Sparse track identity'
sparse_project['clips'] = [dict(id=i + 1, sample_id=samples[i]['id'], track=track,
    start_tick=0, length_ticks=512, offset_frames=0, gain=1)
    for i, track in enumerate((0, 63))]
sparse = write_project('sparse', sparse_project)
full_project = deepcopy(project)
full_project['title'] = 'All 64 tracks'
full_project['clips'] = [dict(id=track + 1, sample_id=samples[track % len(samples)]['id'],
    track=track, start_tick=(track % 4) * 256, length_ticks=512,
    offset_frames=0, gain=1) for track in range(64)]
full = write_project('full64', full_project)
empty_project = deepcopy(project)
empty_project['title'] = 'Empty mixer'
empty_project['clips'] = []
empty = write_project('empty', empty_project)
mixer_project = deepcopy(project)
mixer_project['title'] = 'Mixer states'
for index, gain in enumerate((-0.33333334, 0, 1, 4, -2, 0.25, 0.8, 1.5)):
    mixer_project['tracks'][index]['gain'] = gain
    mixer_project['tracks'][index]['pan'] = (-1, -0.5, 0, 0.5, 1, 0, 0, 0)[index]
mixer_project['tracks'][1].update(left_enabled=False, right_enabled=False)
mixer_project['tracks'][2]['right_enabled'] = False
mixer_project['tracks'][3]['left_enabled'] = False
# Track 2 shows No output, track 5 Muted, track 6 its pan, and the rest Solo elsewhere.
mixer_project['tracks'][4]['muted'] = True
mixer_project['tracks'][5]['solo'] = True
mixer_project['master_gain'] = 0.7777778
# A track can contain more than one sound. Its strip must not invent one identity.
mixer_project['clips'][0]['sample_id'] = samples[4]['id']
# Track 1 and track 3 feed the FX buses; FX 1 holds a reverb and FX 2 a delay.
echoform = dict(type='echoform-delay', mode='sync', divisionL='1/4', divisionR='1/8.',
                timeMsL=420.0, timeMsR=610.0, feedback=68.0, pingPong=True, width=142.0,
                lowCut=160.0, highCut=7800.0, modRate=0.38, modDepth=5.4, character='tape',
                drive=18.0, duckAmount=34.0, duckRelease=620.0, duckThresholdDb=-24.0,
                linkTimes=False, smearPercent=24.0, filterResonance=38.0, outputDb=-1.5, bypass=False)
aetherform = dict(type='aetherform-reverb', spaceModel='chamber', preDelayMs=24.0,
                  decaySeconds=2.8, sizePercent=68.0, character='vintage', drivePercent=0.0,
                  widthPercent=148.0, lateBalancePercent=72.0, lowCutHz=180.0, highCutHz=8600.0,
                  diffusionPercent=78.0, densityPercent=84.0, earlyReflectionsEnabled=True,
                  modRateHz=0.32, modDepthPercent=18.0, shimmerEnabled=True,
                  shimmerAmountPercent=24.0, shimmerIntervalSemitones=12,
                  duckAmountPercent=28.0, duckReleaseMs=720.0, duckThresholdDb=-24.0,
                  bassMult=1.3, trebleMult=0.65, outputDb=-1.5, bypass=False)
mixer_project['fx'] = [dict(module=module, powered=True, returnLevel=level, limiter=True)
                       for module, level in ((aetherform, 0.88), (echoform, 0.82),
                                             (dict(type='empty'), 1.0), (dict(type='empty'), 1.0))]
mixer_project['fx'][1]['powered'] = False
mixer_project['tracks'][0]['sends'] = [0.4, 0.0, 0.25, 0.0]
mixer_project['tracks'][2]['sends'] = [0.0, 0.7, 0.0, 1.0]
mixer_states = write_project('mixer-states', mixer_project)
strip_project = deepcopy(mixer_project)
strip_project.update(schema_version=4, title='Channel strip')
strip_project['tracks'][0].update(
    eq=dict(on=True, lowCut=48.0, lowHz=180.0, lowDb=-3.5, midHz=680.0, midDb=3.0,
            midQ=1.2, peak2Hz=4800.0, peak2Db=-2.0, peak2Q=2.0, highHz=7200.0,
            highDb=4.0, highCut=18000.0, cutSlope='24db'),
    drive=dict(on=True, amount=18.0, character=64.0, mix=70.0, focus=120.0, output=1.0),
    compressor=dict(on=True, threshold=-24.0, ratio=5.0, attack=7.5, release=120.0,
                    makeup=2.5, scHpfHz=80.0),
    width=125.0, mono_below_hz=120.0, filter_resonance=40.0, filter_slope='24db',
    automation=dict(filter=[dict(tick=0, value=-0.5), dict(tick=8 * 256, value=0.0)]),
    ducker=dict(on=True, key=3, threshold=-24.0, depth=9.0, attack=6.0, release=240.0))
channel_strip = write_project('channel-strip', strip_project)
emberform = dict(type='emberform-drive', shape='tube', driveDb=18.0, asymmetryPercent=25.0,
                 lowCutHz=120.0, highCutHz=9500.0, bits=16, crushRateHz=44100.0,
                 widthPercent=115.0, duckAmountPercent=30.0, duckReleaseMs=320.0,
                 duckThresholdDb=-24.0, levelMatch=True, outputDb=-1.0, bypass=False)
fx_rack_project = deepcopy(mixer_project)
fx_rack_project['title'] = 'FX returns'
fx_rack_project['fx'] = [
    dict(module=emberform, powered=True, returnLevel=0.86, limiter=True),
    dict(module=aetherform, powered=True, returnLevel=0.88, limiter=True),
    dict(module=echoform, powered=True, returnLevel=0.82, limiter=True),
    dict(module=dict(type='empty'), powered=False, returnLevel=1.0, limiter=True),
]
fx_rack = write_project('fx-rack', fx_rack_project)
# Faded clips, a pitched clip, and automation lanes on the first tracks.
shaped_project = deepcopy(project)
shaped_project['title'] = 'Fades and automation'
for clip in shaped_project['clips']:
    if clip['track'] < 4:
        clip['fades'] = {'in': {'ticks': 64 * (clip['track'] + 1), 'curve': 'equal-power'},
                         'out': {'ticks': 128, 'curve': ('linear', 'exponential')[clip['track'] % 2]}}
shaped_project['clips'][0]['pitch_cents'] = -175
shaped_project['tracks'][0]['automation'] = {'volume': [
    {'tick': 0, 'value': -60.0}, {'tick': 4 * 256, 'value': 0.0},
    {'tick': 10 * 256, 'value': 0.0}, {'tick': 12 * 256, 'value': -18.0}]}
shaped_project['tracks'][1]['automation'] = {'volume': [
    {'tick': 2 * 256, 'value': 3.0}, {'tick': 6 * 256, 'value': -9.5}],
    'filter': [{'tick': 0, 'value': -0.8}, {'tick': 8 * 256, 'value': 0.0}]}
shaped_project['tracks'][2]['sends'] = [0.3, 0.0, 0.0, 0.0]
shaped_project['tracks'][2]['automation'] = {'sends': [[], [{'tick': 0, 'value': 0.0}, {'tick': 8 * 256, 'value': 1.0}], [], []]}
shaped_project['imported_samples'].append(step_sample)
for start in range(4, 12):
    shaped_project['clips'].append(dict(id=len(shaped_project['clips']) + 1,
        sample_id=step_sample['id'], track=8, start_tick=start * 256, length_ticks=256,
        offset_frames=0, gain=1))
shaped = write_project('shaped', shaped_project)
follow_project = deepcopy(project)
follow_project['title'] = 'Follow the playhead'
follow_project['loop_region'] = [32 * 256, 48 * 256]
for clip in follow_project['clips']:
    clip['start_tick'] += 32 * 256
follow = write_project('follow', follow_project)
tempo_sounds = root / 'folder-tempos'
if 'library-tempos' in views:
    for index in range(60):
        folder = tempo_sounds / f'Folder {index:02}'
        folder.mkdir(parents=True)
        for sample in samples[:3]:
            shutil.copyfile(sample['path'], folder / Path(sample['path']).name)
large_sounds = root / 'large-library'
if 'library-expanded' in views:
    for index in range(128):
        source = samples[index % len(samples)]
        destination = large_sounds / source['group_name'] / f'Sound {index + 1:03}.wav'
        destination.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(source['path'], destination)

report = dict(executable=str(exe), executable_sha256=sha256(exe.read_bytes()).hexdigest(),
              captured_utc=datetime.now(timezone.utc).isoformat(), platform=platform.platform(),
              fixture='12 base synthetic WAVs plus a Step synth WAV and pattern at 22050 Hz, schema-2 native projects, 8/2/9/64 used tracks; schema-3 missing sources and sample conflict choices; import notices; expanded library adds 128 named copies; library-tempos uses an empty project and 60 folders with 3 WAVs each',
              output_directory=str(root), captures=[],
              checks=['Native process exits successfully', 'BMP contains all 32-bit pixels at the requested dimensions',
                      'Dedicated per-case user data directory'],
              gaps=['Visual content requires image review', 'No microphone or physical listening check',
                    'Recorded-take capture checks presentation only; it does not simulate microphone input',
                    'No native file-picker or screen-reader interaction',
                    'No clean Windows VM check'])

def options_with(theme):
    # Every other field keeps its default. Studio runs without a file, which
    # is the default at the first start.
    return dict(schemaVersion=1, drivePlaybackOversampling='2x', masterPlaybackOversampling='4x',
                samplePlaybackQuality='high', previewLevelDb=0.0, previewMuted=False,
                playbackBufferTarget='40ms', meterDisplayRate='normal', followOnStartup=True,
                showSectionBookmarks=True, startingModule='sounds', showTooltips=True,
                theme=theme, laneHeight='30px', songFolderMode='lastUsed', fixedSongFolder=None)

def require(condition, message):
    if not condition:
        raise AssertionError(message)

def run_case(theme, size, view):
    name = f'{theme}-{view}-{size}'
    capture = root / f'{name}.bmp'
    env = os.environ.copy()
    for key in [k for k in env if k.startswith('MIXJAM_TECHNO_')]:
        env.pop(key)
    env.update(MIXJAM_TECHNO_CAPTURE_TO=str(capture), MIXJAM_TECHNO_WINDOW_SIZE=size,
               MIXJAM_TECHNO_CAPTURE_VIEW='' if view in ('arrangement', 'sparse', 'first-run') else view,
               MIXJAM_TECHNO_DATA_DIR=str(root / 'user-data' / name))
    if theme != 'studio':
        data = root / 'user-data' / name
        data.mkdir(parents=True, exist_ok=True)
        (data / 'options.json').write_text(json.dumps(options_with(theme), indent=2), encoding='utf-8')
    command = [str(exe), 'gui']
    if view != 'first-run':
        fixture = {
            'sections': sections, 'sparse': sparse, 'track64': full, 'mixer-dense': full,
            'mixer-empty': empty, 'mixer-states': mixer_states, 'mixer-eq': channel_strip,
            'inspector-song': sections, 'inspector-track': channel_strip,
            'inspector-clip': shaped, 'inspector-clips': shaped,
            'follow': follow,
            'fx-board': fx_rack, 'fx-deep-edit': fx_rack,
            'fx-deep-edit-delay': fx_rack, 'fx-deep-edit-reverb': fx_rack,
            'clip-fades': shaped, 'automation': shaped,
            'automation-menu': shaped,
            'missing': missing, 'missing-details': missing,
            'missing-effects': missing, 'missing-edit': missing,
            'missing-stretch': missing, 'missing-step-synth': missing,
            'import-details': import_details, 'sample-details': metadata_details,
            'sample-conflicts': sample_conflicts,
        }.get(view, arrangement)
        folder = tempo_sounds if view == 'library-tempos' else large_sounds if view == 'library-expanded' else sounds
        command += ['--samples', str(folder)]
        if view == 'player':
            song = root / f'{name}.mixjam'
            subprocess.run([str(exe), 'convert', '--samples', str(folder), '--mix', str(fixture),
                            '--output', str(song)], cwd=root, env=env, check=True,
                           capture_output=True, timeout=45, creationflags=subprocess.CREATE_NO_WINDOW)
            fixture = song
        if view != 'library-tempos':
            command += ['--mix', str(fixture)]
    started = time.monotonic()
    entry = dict(name=name, theme=theme, view=view, requested_size=size,
                 path=str(capture), command=command)
    try:
        result = subprocess.run(command, cwd=root, env=env, capture_output=True, timeout=45,
                                creationflags=getattr(subprocess, 'CREATE_NO_WINDOW', 0))
        (root / f'{name}.stdout.txt').write_bytes(result.stdout)
        (root / f'{name}.stderr.txt').write_bytes(result.stderr)
        entry['exit_code'] = result.returncode
        require(result.returncode == 0, f'Native process returned {result.returncode}')
        require(capture.is_file(), 'The native process produced no capture')
        data = capture.read_bytes()
        require(data[:2] == b'BM', 'Capture is not a BMP')
        width, height = struct.unpack_from('<ii', data, 18)
        stored_size, offset = struct.unpack_from('<I4xI', data, 2)
        planes, bits, compression = struct.unpack_from('<HHI', data, 26)
        require((offset, planes, bits, compression) == (54, 1, 32, 0), 'Unexpected BMP format')
        require(len(data) == stored_size == offset + width * abs(height) * 4, 'Incomplete BMP pixels')
        entry['dimensions'] = [width, abs(height)]
        entry['sha256'] = sha256(data).hexdigest()
        expected = [int(side) for side in size.split('x')]
        require(entry['dimensions'] == expected, 'Capture dimensions differ')
        entry['passed'] = True
    except (AssertionError, subprocess.TimeoutExpired, OSError, struct.error) as error:
        entry.update(passed=False, error=str(error))
    entry['seconds'] = round(time.monotonic() - started, 3)
    return entry

cases = [(t, s, v) for t in themes for s in sizes for v in views]
# A focus capture waits until its window has the keyboard focus. Windows does
# not give the focus to a window while other capture windows open, so these
# captures run one at a time after the others.
FOCUS_VIEWS = {'transport-focus'}
batches = [([case for case in cases if case[2] not in FOCUS_VIEWS], jobs),
           ([case for case in cases if case[2] in FOCUS_VIEWS], 1)]
for batch, workers in batches:
    with ThreadPoolExecutor(max_workers=workers) as pool:
        try:
            for future in as_completed([pool.submit(run_case, *case) for case in batch]):
                entry = future.result()
                report['captures'].append(entry)
                report['captures'].sort(key=lambda capture: capture['name'])
                (root / 'captures.json').write_text(json.dumps(report, indent=2), encoding='utf-8')
                print(f"{'PASS' if entry['passed'] else 'FAIL'} {entry['name']}: {entry['seconds']} s", flush=True)
        except BaseException:
            # Do not open the windows of the queued captures after an unexpected error.
            pool.shutdown(cancel_futures=True)
            raise

report['passed'] = all(capture['passed'] for capture in report['captures'])
(root / 'captures.json').write_text(json.dumps(report, indent=2), encoding='utf-8')
print(f"Report: {root / 'captures.json'}")
raise SystemExit(0 if report['passed'] else 1)
'@ | & python -I - $Executable $OutputDirectory ($Sizes -join ',') ($Views -join ',') ($Themes -join ',') $Jobs
if ($LASTEXITCODE -ne 0) { throw 'Native UI capture verification failed. Inspect captures.json.' }
