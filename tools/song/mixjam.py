"""Write .mixjam songs from Python.

Bars and beats count from 1, as in the application. One bar is 256 ticks, one beat 64.
A sound is a WAV path. The writer links it as an imported sample by path.

Placement rules:
- By default, `loop` tiles a sound at its own length. A 1-bar loop over 8 bars
  is eight 1-bar clips. Use `size` to set a different tile length.
- By default, `loop` and `phrase` add a one-tick fade when a melodic run is
  cut short or the sound is still loud at its end. You can set another fade.

Automation rules:
- A lane rests at its neutral value until its first point.
- The neutral value of a send or pan lane is its knob. The lane replaces the knob while it has points.
- The neutral value of the repeat lane is 0 (off). The lane steps. The engine holds each point
  until the next one and keeps the lane off before the first point.
- The engine holds the last value of a lane to the end of the song. Saving rejects a lane that
  ends away from neutral when a later clip starts on that track.
- The repeat gate lane steps and is at 100% before its first point. It acts only while repeat
  is on, so it can end at any value.
- The pitch lane rests at 0 cents before its first point, so it needs no resting points.
  It moves in straight lines.
- The compression lane rests at 100 (the lane compressor fully in) until its first point and
  moves in straight lines. It does nothing while the compressor is off.
- An FX bus return lane (`automate_return`) replaces the return level of the bus while it has
  points. It moves in straight lines.

`Song.save` also writes `.meta.json` beside the song: lane names and roles, the
sections and the key. render.py, measure.py, audible.py and master.py read it.
"""
import hashlib
import json
import math
import os
import sys
import wave
from contextlib import contextmanager
from datetime import datetime, timezone
from decimal import Decimal
from numbers import Real
from pathlib import Path
from tempfile import NamedTemporaryFile

import numpy as np

_HERE = str(Path(__file__).resolve().parent)
if _HERE not in sys.path:
    sys.path.insert(0, _HERE)
_RUNTIME = str(Path(_HERE).parent / 'runtime')
if _RUNTIME not in sys.path:
    sys.path.insert(0, _RUNTIME)

import wavio  # noqa: E402
from mixjam_song import FORMAT_VERSION, validate_lane_groups  # noqa: E402

TICKS_PER_BAR = 256
MAX_BARS = 4096  # MAX_TICKS / TICKS_PER_BAR in src/engine.rs
MAX_SECTION_NAME = 48  # src/engine.rs
TICKS_PER_BEAT = 64
IMPORTED_ID_START = 1_000_000
TRACKS = 64
# The repeat lane's values: off, then 1/4 to 1/64 notes (REPEAT_STEPS in src/automation.rs).
REPEAT_VALUES = (0, 4, 8, 16, 32, 64)
# The repeat gate lane's range in percent of each repeat (src/automation.rs).
REPEAT_GATE_RANGE = (5.0, 100.0)
# The pitch lane's range in cents (PITCH_FLOOR_CENTS and PITCH_CEILING_CENTS in src/automation.rs).
PITCH_RANGE = (-4800.0, 2400.0)
# The compression lane's range in percent of the lane compressor (COMPRESSION_FULL).
COMPRESSION_RANGE = (0.0, 100.0)
# Track automation ranges (Lane::range in src/automation/model.rs).
AUTOMATION_RANGES = {
    'volume': (-60.0, 6.0),
    'filter': (-1.0, 1.0),
    'pan': (-1.0, 1.0),
    'repeatGate': REPEAT_GATE_RANGE,
    'pitch': PITCH_RANGE,
    'compression': COMPRESSION_RANGE,
    **{f'send{bus}': (0.0, 1.0) for bus in range(1, 5)},
}
# An FX bus's return lane: 0 to 2, where 1 is the full return (RETURN_CEILING).
RETURN_RANGE = (0.0, 2.0)

# Roles whose runs end with a fade when the sound is still loud at its end.
MELODIC = {'pad', 'lead', 'keys', 'arp', 'fx', 'vocal', 'atmos'}


def tick(bar, beat=1.0):
    """The tick of a 1-based bar and beat; fractions are allowed."""
    return int(round((bar - 1) * TICKS_PER_BAR + (beat - 1) * TICKS_PER_BEAT))


def point_tick(bar, value, label):
    """The tick of an automation point at a 1-based `bar`; the bar and the value are checked."""
    last_bar = MAX_BARS + 1
    if not 1 <= bar <= last_bar:
        raise ValueError(f'{label} has a point at bar {bar}. A bar must be a finite number from 1 to {last_bar}.')
    if not math.isfinite(float(value)):
        raise ValueError(f'{label} has the value {value} at bar {bar}. A value must be finite.')
    return tick(bar)


def twin_base(name):
    """A lane and its cross-fade twin ("Name (twin)") count as one lane."""
    return name.replace(' (twin)', '')


def valid_section_name(name):
    """Whether `name` is a section name as the song reader accepts it (src/engine.rs): one line of
    1 to MAX_SECTION_NAME characters, trimmed, without control characters or surrogates."""
    return (isinstance(name, str) and name == name.strip() and 1 <= len(name) <= MAX_SECTION_NAME
            and not any(ord(c) < 32 or 127 <= ord(c) < 160 or 0xD800 <= ord(c) <= 0xDFFF for c in name))


def _stage_file(path, data):
    """Write and close a temporary file beside its destination."""
    text = isinstance(data, str)
    temporary = NamedTemporaryFile('w' if text else 'wb', encoding='utf-8' if text else None,
                                   dir=path.parent, suffix='.tmp', delete=False)
    part = Path(temporary.name)
    try:
        with temporary as output:
            output.write(data)
    except BaseException:
        part.unlink(missing_ok=True)
        raise
    return part


@contextmanager
def _staged_file(path, data):
    part = _stage_file(path, data)
    try:
        yield part
    finally:
        part.unlink(missing_ok=True)


def atomic_write_text(path, text):
    """Write `text` as `Path.write_text` does, then replace `path`."""
    path = Path(path)
    with _staged_file(path, text) as part:
        os.replace(part, path)


def _publish_song(path, song_part, metadata, metadata_part):
    """Publish the song last. Restore the earlier metadata if that replacement fails."""
    try:
        previous = metadata.read_bytes()
    except FileNotFoundError:
        previous = None
    backup = None if previous is None else _stage_file(metadata, previous)
    try:
        os.replace(metadata_part, metadata)
        os.replace(song_part, path)
    except BaseException:
        # An interrupt can reach Python after a rename succeeded. Recover only
        # when the metadata rename finished and the song rename did not.
        if metadata_part.exists() or not song_part.exists():
            raise
        saved_backup, backup = backup, None
        try:
            if saved_backup is None:
                metadata.unlink(missing_ok=True)
            else:
                os.replace(saved_backup, metadata)
        except OSError as error:
            if saved_backup is None:
                raise OSError(f'Cannot remove {metadata} after the song save failed.') from error
            raise OSError(f'Cannot restore {metadata}. The earlier metadata is in {saved_backup}.') from error
        raise
    finally:
        if backup is not None:
            backup.unlink(missing_ok=True)


def db(amplitude):
    return 20 * math.log10(amplitude) if amplitude > 0 else -math.inf


def gain(decibels):
    return 10 ** (decibels / 20)


def write_wav(path, rate, data):
    """Write float samples (frames, channels) as a 16-bit PCM WAV, held to full scale.

    The file is replaced, not written into: another hard link to the earlier file keeps its audio.
    """
    ints = np.clip(np.round(np.asarray(data) * 32768), -32768, 32767).astype('<i2')
    path = Path(path)
    with NamedTemporaryFile(dir=path.parent, suffix='.tmp', delete=False) as temporary:
        part = Path(temporary.name)
    try:
        with wave.open(str(part), 'wb') as w:
            w.setnchannels(ints.shape[1])
            w.setsampwidth(2)
            w.setframerate(rate)
            w.writeframes(ints.tobytes())
        os.replace(part, path)
    finally:
        part.unlink(missing_ok=True)


def read_wav(path):
    """Rate and float samples (frames, channels) of a 16/24/32-bit PCM WAV."""
    with wave.open(str(path), 'rb') as w:
        rate, channels, width, frames = w.getframerate(), w.getnchannels(), w.getsampwidth(), w.getnframes()
        raw = w.readframes(frames)
    if width == 2:
        data = np.frombuffer(raw, '<i2').astype(np.float32) / 32768
    elif width == 3:
        data = wavio.unpack_pcm24(raw).astype(np.float32) / (1 << 23)
    elif width == 4:
        data = np.frombuffer(raw, '<i4').astype(np.float32) / (1 << 31)
    else:
        raise ValueError(f'The sample width {width} in {path} is not supported.')
    return rate, data.reshape(-1, channels)


def playback_bpm(source_bpm, song_bpm):
    """The tempo a sound plays at in a song, as the engine reads it: its own tempo in the octave
    nearest the song's, so a 90 BPM loop plays as a half-time 180 BPM loop in a 180 BPM song."""
    if not (source_bpm > 0 and song_bpm > 0 and math.isfinite(source_bpm) and math.isfinite(song_bpm)):
        return source_bpm
    return source_bpm * 2.0 ** _round_half_away(math.log2(song_bpm / source_bpm))


def _round_half_away(value):
    """Round as Rust's f64::round does: halves away from zero."""
    return math.floor(abs(value) + 0.5) * (1 if value >= 0 else -1)


def ticks_of(frames, rate, bpm):
    """The song ticks that `frames` of a sound playing at `bpm` fill (the engine varispeeds it)."""
    return frames / rate * bpm / 240 * TICKS_PER_BAR


def sample_group(path):
    """The group the application gives a WAV from a sound library: the name of its folder
    ("Wave" without one). The application colors a clip by its group's category."""
    return Path(path).parent.name.strip() or 'Wave'


class Sound:
    """A WAV with its length in ticks and whether it ends loud."""

    def __init__(self, path, source_bpm, song_bpm=None, *, decoded=None):
        self.path = Path(path)
        rate, data = decoded if decoded is not None else read_wav(self.path)
        self.rate = rate
        self.frames = len(data)
        if self.frames == 0:
            raise ValueError(f'{self.path} has no audio.')
        self.pcm_digest = None
        if rate == 44100 and data.shape[1] == 1 and self.frames > 2:
            # Match catalog::pcm_identity: wrapping PCM16 differences, without the final frame.
            scaled = data[:, 0] * 32768
            pcm = np.clip(np.copysign(np.floor(np.abs(scaled) + 0.5), scaled), -32768, 32767).astype('<i2')
            self.pcm_digest = hashlib.sha256(np.diff(pcm[:-1]).astype('<i2').tobytes()).hexdigest()[:32]
        self.source_bpm = source_bpm
        self.play_bpm = playback_bpm(source_bpm, song_bpm) if song_bpm else source_bpm
        self.ticks = ticks_of(self.frames, rate, self.play_bpm)
        whole = float(np.sqrt(np.mean(data ** 2)) + 1e-12)
        tail = data[-max(1, int(rate * 0.05)):]
        self.tail_db = db(float(np.sqrt(np.mean(tail ** 2)) + 1e-12)) - db(whole)
        self.peak_db = db(float(np.abs(data).max()) + 1e-12)

    @property
    def bars(self):
        return self.ticks / TICKS_PER_BAR

    @property
    def loop_bars(self):
        """Whole bars, or None when the sound is not close to a whole number of bars."""
        return loop_bars(self.bars)

    @property
    def ends_loud(self):
        """The last 50 ms are within 20 dB of the whole sound: it stops, not decays."""
        return self.tail_db > -20


def loop_bars(bars):
    """Whole bars of a sound `bars` long, or None when it is more than 3% away from a whole number."""
    whole = max(1, round(bars))
    return whole if abs(bars - whole) <= 0.03 * whole else None


class Song:
    def __init__(self, title, bpm=140.0, author='', key=None):
        """`key` names the song's scale for the reports, for example 'A minor' or 'C major'."""
        self.title, self.bpm, self.author, self.key = title, float(bpm), author, key
        self.lanes = [dict(gain=1.0, polarityInverted=False, pan=0.0, leftEnabled=True, rightEnabled=True,
                           muted=False, solo=False, sends=[0.0] * 4, placements=[]) for _ in range(TRACKS)]
        self.automation = [dict() for _ in range(TRACKS)]
        self.samples = {}
        self.sounds = {}
        self.tempos = {}
        self.roles = {}
        self.names = {}
        self.next_clip = 1
        self.fx = [dict(module={'type': 'empty'}, powered=True, returnLevel=1.0, limiter=True) for _ in range(4)]
        self.returns = [[] for _ in range(4)]
        self.master = board()
        self.master_gain = 1.0
        self.sections = []
        self.lane_groups = []
        self.palette = self.palette_path = self.palette_roots = self.palette_keys = None

    def use_palette(self, path):
        """Hold the song to a palette (`palette.py make`): a sound outside its families stops the script."""
        import palette as palettes
        chosen = palettes.load_palette(path)
        roots = palettes.roots()
        keys = palettes.palette_keys(chosen)
        for sound in self.sounds:
            if not palettes.allowed(chosen, sound, roots, keys):
                raise ValueError(f'{sound} is outside the palette {path}.')
        self.palette_path = Path(path)
        self.palette = chosen
        self.palette_roots = roots
        self.palette_keys = keys

    # Sounds and lanes.
    def tempo(self, path, bpm):
        """Declare a sound's own tempo before it is placed; the engine varispeeds it to the song's."""
        self.tempos[str(Path(path))] = float(bpm)
        return path

    def sound(self, path, source_bpm=None):
        """The Sound for `path`, linked once. Its tempo: tempo(), else `source_bpm`, else the song's."""
        path = str(Path(path))
        source_bpm = self.tempos.get(path, source_bpm or self.bpm)
        if self.palette is not None:
            import palette as palettes  # tools/song/palette.py
            if not palettes.allowed(self.palette, path, self.palette_roots, self.palette_keys):
                raise ValueError(f'{path} is outside the palette {self.palette_path}.')
        if path not in self.sounds:
            self.sounds[path] = Sound(path, source_bpm, self.bpm)
            sample_id = IMPORTED_ID_START + len(self.samples)
            # A file extracted from a product is named by its archive code; show the product's name.
            import palette as palettes
            sound = self.sounds[path]
            name = palettes.product_file_name(path, sound.frames, sound.rate, sound.pcm_digest) or Path(path).stem
            # The group the application gives a library WAV: its folder's name, which picks
            # the clip's category color.
            self.samples[path] = dict(id=sample_id, name=name, groupName=sample_group(path),
                                      path=path, sourceBpm=source_bpm,
                                      sourceSampleRate=self.sounds[path].rate, origin=None)
        return self.sounds[path]

    def lane(self, track, name, role, gain_db=0.0, pan=0.0, sends=(0, 0, 0, 0)):
        """Set up a 1-based track for one role. Gains are dB on the fader.

        A lane named "NAME (twin)" continues lane "NAME" (cross-faded chord changes); the
        reports count the two as one lane.
        """
        track = _whole_track(track)
        lane = self.lanes[track - 1]
        lane.update(gain=gain(gain_db), pan=pan, sends=[float(s) for s in sends])
        self.roles[track] = role
        self.names[track] = name

    def eq(self, track, **settings):
        """Switch on a lane's channel EQ. Settings use the song's keys: lowCut, lowHz, lowDb,
        midHz, midDb, midQ, the second peak's peak2Hz, peak2Db, peak2Q, highHz, highDb,
        highCut, cutSlope ('12db' default or '24db'); on=False disables it. The rest keep a
        new track's values; optional keys are written only when they differ from defaults."""
        track = _whole_track(track)
        eq = dict(EQ_DEFAULT, **PEAK2_DEFAULT, cutSlope='12db', on=True)
        unknown = set(settings) - set(eq)
        if unknown:
            raise ValueError(f'These EQ settings are not recognized: {sorted(unknown)}.')
        for key, value in settings.items():
            if key == 'on':
                eq[key] = bool(value)
            elif key == 'cutSlope':
                if value not in ('12db', '24db'):
                    raise ValueError(f'Track {track} eq cutSlope must be "12db" or "24db", not {value!r}.')
                eq[key] = value
            else:
                eq[key] = float(value)
        for key, (low, high) in EQ_RANGES.items():
            if not low <= eq[key] <= high:
                raise ValueError(f'The EQ setting {key} on track {track} is {eq[key]:g}. '
                                 f'It must be from {low:g} to {high:g}.')
        for key, default in PEAK2_DEFAULT.items():
            if eq[key] == default:
                del eq[key]
        if eq['cutSlope'] == '12db':
            del eq['cutSlope']
        self.lanes[track - 1]['eq'] = eq

    def drive(self, track, amount=12.0, character=25.0, mix=50.0, focus=100.0, output=0.0, on=True):
        """Switch on a lane's drive, after its EQ and before its compressor: a copy of the lane is
        driven `amount` dB into a saturation curve, symmetric at `character` 0 (odd harmonics) to
        one-sided at 100 (even), and `mix` percent of its change above `focus` Hz is added to the
        clean lane. The lane keeps its power; `output` trims it in dB. For a held bass, set `focus`
        to about twice the lowest note, so the fundamental stays clean and only harmonics are
        added. on=False at the default settings removes the drive, as the application saves it."""
        track = _whole_track(track)
        settings = dict(amount=amount, character=character, mix=mix, focus=focus, output=output)
        settings = {name: float(value) for name, value in settings.items()}
        for name, (low, high) in DRIVE_RANGES.items():
            if not low <= settings[name] <= high:
                raise ValueError(f'The drive setting {name} on track {track} is {settings[name]:g}. '
                                 f'It must be from {low:g} to {high:g}.')
        lane = self.lanes[track - 1]
        drive = dict(on=bool(on), **settings)
        if drive == DRIVE_DEFAULT:
            lane.pop('drive', None)
        else:
            lane['drive'] = drive

    def compressor(self, track, threshold=-20.0, ratio=4.0, attack=10.0, release=100.0, makeup=0.0,
                   on=True, *, sc_hpf_hz=20.0):
        """Switch on a lane's compressor, after its EQ and drive and before its width, automation and
        fader: above `threshold` dBFS (the mean power of both channels) the level comes down
        by `ratio`, with a 6 dB soft knee; attack and release in ms, `makeup` in dB after it,
        and `sc_hpf_hz` sidechain high-pass cutoff in Hz (20 = off)."""
        track = _whole_track(track)
        settings = dict(threshold=threshold, ratio=ratio, attack=attack, release=release,
                        makeup=makeup, scHpfHz=sc_hpf_hz)
        settings = {name: float(value) for name, value in settings.items()}
        for name, (low, high) in COMPRESSOR_RANGES.items():
            if not low <= settings[name] <= high:
                raise ValueError(f'The compressor setting {name} on track {track} is {settings[name]:g}. '
                                 f'It must be from {low:g} to {high:g}.')
        if settings['scHpfHz'] == 20.0:
            del settings['scHpfHz']
        self.lanes[track - 1]['compressor'] = dict(on=bool(on), **settings)

    def width(self, track, percent, mono_below=None):
        """Set a lane's stereo width before its pan: 0 is mono, 100 leaves the lane as it is,
        200 doubles its side. It needs both outputs on. 100 removes `width`. `mono_below`
        (20 to 300 Hz; 20 = off) sums bass below that frequency to mono on the side channel."""
        track = _whole_track(track)
        percent = float(percent)
        low, high = WIDTH_RANGE
        if not low <= percent <= high:
            raise ValueError(f'The width {percent:g}% of track {track} must be from {low:g} to {high:g}%.')
        hz = None if mono_below is None else float(mono_below)
        mlow, mhigh = MONO_BELOW_RANGE
        if hz is not None and not mlow <= hz <= mhigh:
            raise ValueError(f'The mono-below frequency on track {track} must be from {mlow:g} to {mhigh:g} Hz.')
        lane = self.lanes[track - 1]
        if percent == 100.0:
            lane.pop('width', None)
        else:
            lane['width'] = percent
        if hz is not None:
            if hz == mlow:
                lane.pop('monoBelowHz', None)
            else:
                lane['monoBelowHz'] = hz

    def filter_settings(self, track, resonance=0.0, slope='12db'):
        """Set per-track automated Filter resonance (0 to 100%) and slope ('12db' or '24db')."""
        track = _whole_track(track)
        res = float(resonance)
        if not 0.0 <= res <= 100.0:
            raise ValueError(f'Track {track} filter resonance must be from 0 to 100%, not {resonance}.')
        if slope not in ('12db', '24db'):
            raise ValueError(f'Track {track} filter slope must be "12db" or "24db", not {slope!r}.')
        lane = self.lanes[track - 1]
        if res == 0.0:
            lane.pop('filterResonance', None)
        else:
            lane['filterResonance'] = res
        if slope == '12db':
            lane.pop('filterSlope', None)
        else:
            lane['filterSlope'] = slope

    def ducker(self, track, key, threshold=-30.0, depth=6.0, attack=2.0, release=120.0):
        """Switch on a lane's ducker: after its level, the lane drops by as much as lane `key`'s
        peak rises over `threshold` dBFS, by at most `depth` dB; attack and release in ms. The key
        is the key lane as it sounds (after its fader), before its own ducker and the master gain."""
        track, key = _whole_track(track), _whole_track(key, 'key')
        if key == track:
            raise ValueError(f'The ducker on track {track} needs another track as its key.')
        settings = dict(threshold=float(threshold), depth=float(depth), attack=float(attack),
                        release=float(release))
        for name, (low, high) in DUCKER_RANGES.items():
            if not low <= settings[name] <= high:
                raise ValueError(f'The ducker setting {name} on track {track} is {settings[name]:g}. '
                                 f'It must be from {low:g} to {high:g}.')
        self.lanes[track - 1]['ducker'] = dict(on=True, key=key, **settings)

    # Placement.
    def clip(self, track, path, start_tick, length_ticks, offset_frames=0, gain_db=0.0,
             fade_in=0, fade_out=0, curve_in='linear', curve_out='exponential', pitch_cents=0,
             reverse=False):
        """One clip in ticks. Fades are in ticks; they are shortened to fit the clip.
        reverse=True plays the slice from `offset_frames` over the clip's length backwards
        within the clip, for reversed swells and risers; fades, pitch and gain stay in the
        clip's own time, so the fade in still starts the clip."""
        track = _whole_track(track)
        self.sound(path)
        fade_in = min(int(fade_in), length_ticks)
        fade_out = min(int(fade_out), length_ticks - fade_in)
        placement = dict(id=self.next_clip, sampleId=self.samples[str(Path(path))]['id'],
                         startTick=int(start_tick), durationTicks=int(length_ticks),
                         offsetFrames=int(offset_frames), gain=gain(gain_db))
        if fade_in or fade_out:
            placement['fades'] = {'in': {'ticks': fade_in, 'curve': curve_in},
                                  'out': {'ticks': fade_out, 'curve': curve_out}}
        if pitch_cents:
            placement['pitchCents'] = int(pitch_cents)
        if reverse:
            placement['reverse'] = True
        self.lanes[track - 1]['placements'].append(placement)
        self.next_clip += 1
        return placement

    def loop(self, track, path, first_bar, last_bar, gain_db=0.0, fade_in_beats=0.0,
             fade_out_beats=None, pitch_cents=0, size=None, ring=False, join_fade=0):
        """Tile a loop over bars first_bar..last_bar (inclusive) at its own length.

        `size` tiles a loop that carries a release tail (an 8-bar loop saved as
        9-10 bars) every `size` bars. `ring` lets the last tile play its tail
        past last_bar instead of being cut there. `join_fade` fades each join
        between tiles out and in over that many ticks, for a loop whose end does
        not meet its start.
        """
        track = _whole_track(track)
        start, end = tick(first_bar), tick(last_bar + 1)
        if start < 0 or end <= start:
            raise ValueError('A loop needs a nonempty forward range starting at bar 1 or later.')
        if size is not None and (not math.isfinite(size) or size * TICKS_PER_BAR < 1):
            raise ValueError('The loop tile size must be finite, positive, and at least one tick long.')
        sound = self.sound(path)
        size = sound.loop_bars if size is None else size
        if size is None:
            raise ValueError(f'{Path(path).name} is {sound.bars:.3f} bars, not a loop. Use phrase() or set size.')
        if size > sound.bars + 0.03:
            raise ValueError(f'{Path(path).name} is {sound.bars:.3f} bars and is shorter than size {size}.')
        tile_ticks = int(round(size * TICKS_PER_BAR))
        placements = []
        at = start
        while at < end:
            length = min(tile_ticks, end - at)
            placements.append(self.clip(track, path, at, length, gain_db=gain_db, pitch_cents=pitch_cents))
            at += length
        last = placements[-1]
        cut = last['durationTicks'] < sound.ticks - 4
        if ring and cut:
            last['durationTicks'] = int(sound.ticks)
            cut = False
        for before, after in zip(placements, placements[1:]):
            set_fade(before, 'out', join_fade, 'equal-power')
            set_fade(after, 'in', join_fade, 'equal-power')
        self._edges(track, sound, placements, fade_in_beats, fade_out_beats, cut=cut)
        return placements

    def phrase(self, track, path, bar, beat=1.0, bars=None, gain_db=0.0, fade_in_beats=0.0,
               fade_out_beats=None, pitch_cents=0, offset_frames=0):
        """Place a sound once, at its own length or cut to `bars`."""
        track = _whole_track(track)
        sound = self.sound(path)
        full = sound.ticks - ticks_of(offset_frames, sound.rate, sound.play_bpm)
        length = int(round(full)) if bars is None else int(round(bars * TICKS_PER_BAR))
        placement = self.clip(track, path, tick(bar, beat), length, offset_frames=offset_frames,
                              gain_db=gain_db, pitch_cents=pitch_cents)
        self._edges(track, sound, [placement], fade_in_beats, fade_out_beats, cut=length < full - 1)
        return placement

    def _edges(self, track, sound, placements, fade_in_beats, fade_out_beats, cut):
        first, last = placements[0], placements[-1]
        role = self.roles.get(track, '')
        if fade_out_beats is None:
            # A melodic run that stops loud, or is cut short, cuts cleanly: one tick, against a click.
            # A fade is a clean cut or a long fade; ask for a long one with fade_out_beats.
            fade_out_beats = 1 / TICKS_PER_BEAT if role in MELODIC and (sound.ends_loud or cut) else 0.0
        set_fade(first, 'in', fade_in_beats * TICKS_PER_BEAT, 'linear')
        set_fade(last, 'out', fade_out_beats * TICKS_PER_BEAT, 'exponential')

    # Automation, effects, master.
    def automate(self, track, lane, points):
        """lane: volume, send1..send4, filter, pan, repeat, repeatgate, pitch, or compression.
        points: [(bar, value)], bar 1-based, fractions allowed.

        Volume is dB over the fader; a send replaces the knob (0-1); filter is -1 (low-pass) to 1
        (high-pass), 0 open; pan replaces the pan knob, -1 (left) to 1 (right), 0 center. Repeat is
        0 (off) or 4, 8, 16, 32, 64 for 1/4 to 1/64 repeats of the slice that starts where the lane
        turns on; it holds each value until the next point, so [(5, 8), (5.25, 16), (5.375, 32),
        (5.5, 0)] rolls 1/8, 1/16, 1/32 on the slice from bar 5. Repeatgate is 5 to 100, the percent
        of each repeat that sounds before it falls silent over 3 ms; it steps like repeat, is 100
        before its first point, and each repeat takes the value held where it starts:
        [(5, 25), (5.5, 100)] makes the repeats from bar 5 short plucks. Pitch is cents, -4800 to
        2400, added to each clip's own pitch as a speed change, like a tape: pitch and speed move
        together, so [(8.5, 0), (9, -4800), (9.0625, 0)] is a tape-stop over the last half bar of
        bar 8 that comes back at bar 9.0625. It is 0 before its first point, moves in straight lines
        in cents, and runs before the repeat lane, so repeats replay the pitched sound. End it at 0
        before a later clip on the track. Compression is 0 to 100, the percent of the track's
        compressor that is mixed in: 0 sounds as with the compressor off, 100 as the compressor is
        set; it is 100 before its first point and moves in straight lines, so
        [(128.75, 100), (129, 0), (137, 0), (137.25, 100)] plays the phrase at 129-136 open and
        compresses the track's other phrases. End it at 100 before a later clip on the track. It
        does nothing while the compressor is off. Points add to the lane's
        earlier points, so each section writes its own moves; a point on a tick that the lane
        already has is an error.
        """
        track = _whole_track(track)
        if lane not in ('volume', 'filter', 'pan', 'repeat', 'repeatgate', 'pitch', 'compression', 'send1',
                        'send2', 'send3', 'send4'):
            raise ValueError('The automation lane must be volume, filter, pan, repeat, repeatgate, '
                             'pitch, compression, or send1 through send4.')
        name = lane
        lane = 'repeatGate' if lane == 'repeatgate' else lane
        automation = self.automation[track - 1]
        if lane.startswith('send'):
            entries = list(automation.get('sends', [[], [], [], []])[int(lane[4:]) - 1])
        else:
            entries = list(automation.get(lane, []))
        ticks = {entry['tick'] for entry in entries}
        for bar, value in points:
            if lane == 'compression':
                low, high = AUTOMATION_RANGES[lane]
                if (isinstance(value, bool) or not isinstance(value, (Real, Decimal))
                        or (isinstance(value, Decimal) and not value.is_finite())
                        or not low <= value <= high):
                    raise ValueError(f'Track {track} {name} must be a number from {low:g} to {high:g}.')
            at = point_tick(bar, value, f'Track {track} {name}')
            if at in ticks:
                raise ValueError(f'Track {track} {name} has more than one point at bar {bar}.')
            number = float(value)
            if lane == 'repeat':
                if isinstance(value, bool) or number not in REPEAT_VALUES:
                    raise ValueError(f'Track {track} repeat must be 0 (off), 4, 8, 16, 32, or 64, not {value}.')
            elif lane != 'compression':
                low, high = AUTOMATION_RANGES[lane]
                if not low <= number <= high or (lane == 'pitch' and isinstance(value, bool)):
                    units = ' cents' if lane == 'pitch' else ''
                    raise ValueError(f'Track {track} {name} must be from {low:g} to {high:g}{units}, not {value}.')
            ticks.add(at)
            entries.append(dict(tick=at, value=number))
        entries.sort(key=lambda entry: entry['tick'])
        if lane.startswith('send'):
            automation.setdefault('sends', [[], [], [], []])[int(lane[4:]) - 1] = entries
        else:
            automation[lane] = entries

    def bus(self, index, module, return_level=None, powered=True, limiter=True):
        """index 1-4; module from delay()/reverb()/drive(); return_level 0-1 (default: the preset's).
        A module's `duckKey` (a track from 1 to 64) ducks the effect while that track sounds,
        instead of its own input; 0 is its own input and is not written."""
        index = _whole_index(index, 4, 'FX bus')
        module = dict(module)
        if 'duckKey' in module:
            module['duckKey'] = _key(module['duckKey'], f'FX {index} duckKey')
            if not module['duckKey']:
                del module['duckKey']
        level = module.pop('_return', 1.0) if return_level is None else return_level
        module.pop('_return', None)
        self.fx[index - 1] = dict(module=module, powered=powered, returnLevel=level, limiter=limiter)

    def automate_return(self, index, points):
        """FX bus `index` (1-4): its return lane, which replaces the bus's return level while it has
        points. points: [(bar, value)], bar 1-based, fractions allowed; the value is 0 to 2, where 1
        is the full return and 2 about +6 dB. The lane holds its first value back to bar 1 and its
        last to the end, and moves in straight lines between points. A throw on a bus that rests
        at 0.3: [(16.75, 0.3), (17, 1.8), (18, 1.8), (18.5, 0.3)] lets the phrase end at bar 17 echo
        out loud. Points add to the lane's earlier points; a second point on a tick is an error."""
        index = _whole_index(index, 4, 'FX bus')
        entries = list(self.returns[index - 1])
        ticks = {entry['tick'] for entry in entries}
        low, high = RETURN_RANGE
        for bar, value in points:
            at = point_tick(bar, value, f'FX {index} return')
            if at in ticks:
                raise ValueError(f'FX {index} return has more than one point at bar {bar}.')
            if isinstance(value, bool) or not low <= float(value) <= high:
                raise ValueError(f'FX {index} return must be from {low:g} to {high:g}, not {value}.')
            ticks.add(at)
            entries.append(dict(tick=at, value=float(value)))
        entries.sort(key=lambda entry: entry['tick'])
        self.returns[index - 1] = entries

    def _held(self, index):
        """Track `index`'s automation for engine playback (see the module rules)."""
        lane = self.lanes[index]
        neutral = {'pan': lane['pan'], 'compression': COMPRESSION_RANGE[1]}
        held = {}
        for key, points in self.automation[index].items():
            lists = points if key == 'sends' else [points]
            out = []
            for i, entries in enumerate(lists):
                if key == 'repeatGate':
                    # The gate acts only while repeat is on, so it can end anywhere.
                    out.append([dict(entry) for entry in entries])
                    continue
                rest = lane['sends'][i] if key == 'sends' else neutral.get(key, 0.0)
                name = key if key != 'sends' else f'send{i + 1}'
                out.append(hold(entries, rest, lane['placements'], f'track {index + 1} {name}',
                                steps=key in ('repeat', 'pitch')))
            held[key] = out if key == 'sends' else out[0]
        return held

    def key_tracks(self, master=True):
        """The tracks that active duckers, active master pedals, and FX effects listen to.
        A bypassed board, or master=False for the premaster, uses no master keys.
        The app allows at most MAX_KEYS together."""
        keys = {lane['ducker']['key'] for lane in self.lanes if lane.get('ducker', {}).get('on')}
        if master and not self.master.get('bypass', False):
            keys |= {settings['key'] for name, settings in self.master.items()
                     if name in KEYED_PEDALS and settings.get('on') and settings.get('key')}
        keys |= {bus['module']['duckKey'] for bus in self.fx if bus['module'].get('duckKey')}
        return keys

    # Output.
    def document(self, master=True):
        keys = self.key_tracks(master=master)
        if len(keys) > MAX_KEYS:
            raise ValueError(f'The duckers, pedals and FX use {len(keys)} key tracks. '
                             f'The app allows {MAX_KEYS}.')
        lanes = []
        for index, lane in enumerate(self.lanes):
            lane = dict(lane)
            if self.automation[index]:
                lane['automation'] = self._held(index)
            lane['placements'] = sorted(lane['placements'], key=lambda p: p['startTick'])
            lanes.append(lane)
        now = datetime.now(timezone.utc).strftime('%Y-%m-%dT%H:%M:%SZ')
        song_body = dict(title=self.title, author=self.author, bpm=self.bpm,
                         masterGain=self.master_gain, loopRegion=None)
        if self.sections:
            song_body['sections'] = self.song_sections()
        if self.lane_groups:
            song_body['laneGroups'] = self.song_lane_groups()
        return {
            'formatVersion': FORMAT_VERSION, 'appVersion': 'tools-song',
            'createdAt': now, 'modifiedAt': now,
            'song': song_body,
            'master': self.master if master else board_off(self.master),
            'fxBuses': [dict(bus, returnAutomation=lane) if lane else bus
                        for bus, lane in zip(self.fx, self.returns)],
            'lanes': lanes,
            'samples': list(self.samples.values()), 'missingSamples': [], 'sampleConflicts': [],
            'importNotices': [], 'sourceNotices': [], 'libraries': [],
        }

    def lane_group(self, name, role, tracks, gain_db=0.0, muted=False, solo=False, collapsed=False):
        """Combine 1-based tracks into a group. Each track needs a clip or Solo at save."""
        if not isinstance(gain_db, Real) or not -math.inf < gain_db <= db(4.0):
            raise ValueError('Lane group gain must be finite and at most 20 log10(4) dB.')
        linear = 0.0 if gain_db <= -60 else gain(gain_db)
        entry = {'name': name, 'role': str(role).strip().lower(),
                 'tracks': [_whole_track(track) for track in tracks], 'gain': linear,
                 'muted': muted, 'solo': solo, 'collapsed': collapsed}
        validate_lane_groups([*self.lane_groups, entry])
        entry = {key: value for key, value in entry.items()
                 if not (key == 'gain' and value == 1.0 or value is False)}
        self.lane_groups.append(entry)
        return entry

    def song_lane_groups(self):
        validate_lane_groups(self.lane_groups, self.lanes)
        return [dict(group, tracks=list(group['tracks'])) for group in self.lane_groups]

    def section(self, name, first_bar, bars):
        """Name a span of the form. The song shows it as a bookmark, and the reports use it."""
        if not valid_section_name(name):
            raise ValueError(f'A section name must be 1 to {MAX_SECTION_NAME} characters on one line, '
                             'without leading or trailing spaces.')
        self.sections.append(dict(name=name, first_bar=first_bar, bars=bars))

    def song_sections(self):
        """The sections as the song saves them: each start once, in time order."""
        starts = {}
        for section in sorted(self.sections, key=lambda s: s['first_bar']):
            tick = (_whole_index(section['first_bar'], MAX_BARS, 'first bar') - 1) * TICKS_PER_BAR
            if tick in starts:
                raise ValueError(f'Two sections start at bar {section["first_bar"]}.')
            starts[tick] = section['name']
        return [dict(startTick=tick, name=name) for tick, name in starts.items()]

    def save(self, path, master=True):
        """Write the song and, beside it, `.meta.json` with lane names and roles, sections, tempo and key."""
        path = Path(path)
        metadata = path.with_suffix('.meta.json')
        meta = dict(lanes={str(t): dict(name=self.names[t], role=r) for t, r in self.roles.items()},
                    sections=self.sections, bpm=self.bpm, key=self.key)
        song_text = json.dumps(self.document(master), indent=1)
        metadata_text = json.dumps(meta, indent=1)
        path.parent.mkdir(parents=True, exist_ok=True)
        with _staged_file(path, song_text) as song_part, _staged_file(metadata, metadata_text) as metadata_part:
            _publish_song(path, song_part, metadata, metadata_part)
        return path


def _whole_track(value, name='track'):
    """A track number from 1 to 64, as an int."""
    return _whole_index(value, TRACKS, name)


def _whole_index(value, limit, name):
    if isinstance(value, bool) or not isinstance(value, (int, float)) or not 1 <= value <= limit \
            or value != int(value):
        raise ValueError(f'The {name} must be a whole number from 1 to {limit}.')
    return int(value)


def _key(value, name):
    """A pedal's or an effect's key: 0 for its own input, else a track from 1 to 64."""
    if isinstance(value, bool) or not isinstance(value, (int, float)) or not 0 <= value <= TRACKS \
            or value != int(value):
        raise ValueError(f'The {name} must be 0 (its own input) or a whole track number from 1 to {TRACKS}.')
    return int(value)


def set_fade(placement, edge, ticks, curve):
    """Set one edge's fade of a placement, shortened so the two fades fit the clip."""
    ticks = int(round(ticks))
    if ticks <= 0:
        return
    fades = placement.setdefault('fades', {'in': {'ticks': 0, 'curve': 'linear'},
                                           'out': {'ticks': 0, 'curve': 'exponential'}})
    other = fades['out' if edge == 'in' else 'in']['ticks']
    fades[edge] = {'ticks': min(ticks, placement['durationTicks'] - other), 'curve': curve}


def hold(entries, neutral, placements, label, steps=False):
    """One automation lane for engine playback.

    The engine holds a lane's first value back to bar 1 and its last value to the end. The lane
    rests at `neutral` until its first point, and a lane that ends away from neutral while a
    later clip of the track still plays is an error. A stepped lane (repeat) is already off
    before its first point, and the pitch lane at 0, so they need no resting points.
    """
    entries = [dict(e) for e in entries]
    if not steps and entries and entries[0]['tick'] > 0 and entries[0]['value'] != neutral:
        rest = sorted({0, entries[0]['tick'] - 1})
        entries[:0] = [dict(tick=t, value=neutral) for t in rest]
    if entries and entries[-1]['value'] != neutral:
        later = [p for p in placements if p['startTick'] >= entries[-1]['tick']]
        if later:
            bar = min(p['startTick'] for p in later) / TICKS_PER_BAR + 1
            raise ValueError(f'The automation for {label} holds {entries[-1]["value"]} over a clip at bar {bar:g}. '
                             'End the lane at its neutral value.')
    return entries


# A new track's channel EQ: the cuts at their ends are off, the bands flat.
EQ_DEFAULT = dict(on=False, lowCut=20.0, lowHz=100.0, lowDb=0.0, midHz=1000.0, midDb=0.0, midQ=1.0,
                  highHz=8000.0, highDb=0.0, highCut=20000.0)
# The second peak of a new track's EQ: flat. The song saves its keys only when they differ.
PEAK2_DEFAULT = dict(peak2Hz=250.0, peak2Db=0.0, peak2Q=1.0)
# The application's range of each EQ setting (`src/eq.rs`).
EQ_RANGES = dict(lowCut=(20.0, 2000.0), lowHz=(40.0, 500.0), lowDb=(-18.0, 18.0), midHz=(150.0, 10000.0),
                 midDb=(-18.0, 18.0), midQ=(0.3, 8.0), peak2Hz=(40.0, 16000.0), peak2Db=(-18.0, 18.0),
                 peak2Q=(0.3, 8.0), highHz=(1500.0, 16000.0), highDb=(-18.0, 18.0),
                 highCut=(1000.0, 20000.0))
DUCKER_RANGES = dict(threshold=(-60.0, 0.0), depth=(0.0, 24.0), attack=(0.1, 50.0), release=(10.0, 1000.0))
# The lane drive's ranges and a new track's drive, which the song omits (`src/drive.rs`).
DRIVE_RANGES = dict(amount=(0.0, 24.0), character=(0.0, 100.0), mix=(0.0, 100.0), focus=(20.0, 2000.0),
                    output=(-12.0, 12.0))
DRIVE_DEFAULT = dict(on=False, amount=12.0, character=25.0, mix=50.0, focus=100.0, output=0.0)
# The lane compressor's ranges (`src/compressor.rs`) and the lane width's (`TRACK_WIDTH`).
COMPRESSOR_RANGES = dict(threshold=(-60.0, 0.0), ratio=(1.0, 20.0), attack=(0.1, 100.0),
                         release=(10.0, 1000.0), makeup=(0.0, 24.0), scHpfHz=(20.0, 250.0))
WIDTH_RANGE = (0.0, 200.0)
MONO_BELOW_RANGE = (20.0, 300.0)
# Maximum tracks that duckers, pedals, and FX can monitor together (`MAX_KEYS`).
MAX_KEYS = 8

# The song-file keys of the three booster pedals. Each key is written here only, so that a
# rename in the song format is one edit.
# Format 15 and earlier songs keep their earlier keys; the application renames them on open.
BOOSTER_EQ = 'boosterEq'
BOOSTER_COMPRESSOR = 'boosterCompressor'
BOOSTER_WIDE = 'boosterWide'

# Pedals that can monitor a track instead of their own input (`key`).
KEYED_PEDALS = {BOOSTER_COMPRESSOR, 'busCompressor', 'multiband', 'limiter'}

# The master board of a new song: every pedal off at its default settings, the limiter last.
BOARD_ORDER = [BOOSTER_EQ, BOOSTER_COMPRESSOR, BOOSTER_WIDE, 'softClip', 'tube', 'trimEq', 'busCompressor',
               'maximizer', 'liftEq', 'tape', 'imaging', 'multiband', 'limiter']
PEDAL_DEFAULTS = {
    BOOSTER_EQ: dict(bands=[50] * 10), BOOSTER_COMPRESSOR: dict(drive=500, speed=500, gain=500),
    BOOSTER_WIDE: dict(spread=500), 'softClip': dict(amount=1.5, ceiling=-0.5), 'tube': dict(drive=2.5, mix=100.0),
    'trimEq': dict(highPass=20.0, mud=-1.5, harsh=-1.0),
    'busCompressor': dict(threshold=-16.0, ratio=2.0, attack=10.0, release=300.0,
                          scHpfHz=20.0, mix=100.0, makeupDb=0.0),
    'maximizer': dict(boost=10.0), 'liftEq': dict(low=1.0, air=1.0), 'tape': dict(drive=2.0, speed=30),
    'imaging': dict(width=105.0, monoBelow=120.0), 'multiband': dict(low=20.0, mid=15.0, high=20.0),
    'limiter': dict(gain=4.0, ceiling=-1.0, style='transparent'),
}


def board(trim=0.0, **pedals):
    """A master board. Each keyword names a pedal and gives the settings to change; naming a
    pedal switches it on unless the settings say on=False. Example:
    board(trim=-3, imaging=dict(width=100, monoBelow=120), limiter=dict(gain=4.5)).
    A dynamics pedal (KEYED_PEDALS) accepts `key`, a track from 1 to 64 that it monitors
    instead of its own input (see `pedal_key`)."""
    unknown = set(pedals) - set(PEDAL_DEFAULTS)
    if unknown:
        raise ValueError(f'These pedals are not recognized: {sorted(unknown)}.')
    out = {'trim': float(trim), 'order': list(BOARD_ORDER)}
    for name, defaults in PEDAL_DEFAULTS.items():
        out[name] = dict(on=False, **json.loads(json.dumps(defaults)))
        if name in pedals:
            settings = dict(pedals[name])
            key = settings.pop('key', None)
            out[name].update({'on': True, **settings})
            if key is not None:
                pedal_key(out, name, key)
    return out


def pedal_key(master, pedal, key):
    """Set a dynamics pedal on a board to monitor track `key` (1 to 64) after its fader,
    instead of its own input. Pass 0 to return it to its own input. Only the application's
    render of the song hears the key: master.py masters the premaster file on track 1."""
    if pedal not in KEYED_PEDALS:
        raise ValueError(f'{pedal} has no key. The keyed pedals are {sorted(KEYED_PEDALS)}.')
    key = _key(key, f'{pedal} key')
    if key:
        master[pedal]['key'] = key
    else:
        master[pedal].pop('key', None)
    return master


def board_off(master):
    """A copy of a board with the trim at 0 and every pedal off: the premaster."""
    master = json.loads(json.dumps(master))
    master['trim'] = 0.0
    for name in master['order']:
        master[name]['on'] = False
    return master


def load_board(path, trim=None):
    """A board from a JSON file (the `master` object of a .mixjam); `trim` replaces its trim."""
    master = json.loads(Path(path).read_text(encoding='utf-8'))
    if trim is not None:
        master['trim'] = float(trim)
    return master


_DELAY = dict(type='echoform-delay', mode='sync', divisionL='1/4', divisionR='1/8.', timeMsL=420.0,
              timeMsR=610.0, feedback=68.0, pingPong=True, width=142.0, lowCut=160.0, highCut=7800.0,
              modRate=0.38, modDepth=5.4, character='tape', drive=0.0, duckAmount=34.0, duckRelease=620.0,
              duckThresholdDb=-24.0, linkTimes=False, smearPercent=0.0, filterResonance=0.0,
              outputDb=-1.5, bypass=False)
_DELAYS = {
    'Wide Tape Echo': ({}, 0.82),
    'Clean Slap': (dict(mode='free', divisionL='1/16', divisionR='1/16', timeMsL=96.0, timeMsR=124.0,
                        feedback=18.0, pingPong=False, width=118.0, lowCut=90.0, highCut=17200.0,
                        modRate=0.12, modDepth=0.6, character='digital', duckAmount=12.0,
                        duckRelease=180.0, outputDb=-2.2), 0.72),
    'Dotted Motion': (dict(divisionL='1/8.', divisionR='1/4T', timeMsL=430.0, timeMsR=350.0, feedback=54.0,
                           width=168.0, lowCut=240.0, highCut=9600.0, modRate=0.74, modDepth=2.8,
                           character='analog', smearPercent=12.0, filterResonance=10.0, duckAmount=46.0,
                           duckRelease=480.0, outputDb=-1.8), 0.78),
    'Dub Feedback': (dict(divisionL='1/4.', divisionR='1/2T', timeMsL=680.0, timeMsR=870.0, feedback=90.0,
                          width=136.0, lowCut=180.0, highCut=6000.0, modRate=0.24, modDepth=7.6,
                          character='tape', drive=32.0, smearPercent=24.0, filterResonance=38.0,
                          duckAmount=4.0, duckRelease=980.0, outputDb=0.0), 1.0),
    'Ducked Eighths': (dict(divisionL='1/8', divisionR='1/8.', timeMsL=234.0, timeMsR=351.0, feedback=47.0,
                            width=152.0, lowCut=190.0, highCut=11200.0, modRate=0.18, modDepth=1.2,
                            character='digital', duckAmount=72.0, duckRelease=340.0, outputDb=-1.0), 0.86),
    'Endless Wash': (dict(mode='free', divisionL='1/2', divisionR='1/2.', timeMsL=980.0, timeMsR=1330.0,
                          feedback=110.0, width=188.0, lowCut=420.0, highCut=5200.0, modRate=0.11,
                          modDepth=9.8, character='tape', smearPercent=45.0, filterResonance=18.0,
                          duckAmount=6.0, duckRelease=1900.0, outputDb=-7.5), 0.96),
}
_REVERB = dict(type='aetherform-reverb', spaceModel='chamber', preDelayMs=24.0, decaySeconds=2.8,
               sizePercent=68.0, character='vintage', drivePercent=0.0, widthPercent=148.0,
               lateBalancePercent=72.0, lowCutHz=180.0, highCutHz=8600.0, diffusionPercent=78.0,
               densityPercent=84.0, earlyReflectionsEnabled=True, modRateHz=0.32, modDepthPercent=18.0,
               shimmerEnabled=False, shimmerAmountPercent=24.0, shimmerIntervalSemitones=12,
               duckAmountPercent=28.0, duckReleaseMs=720.0, duckThresholdDb=-24.0,
               bassMult=1.0, trebleMult=1.0, outputDb=-1.5, bypass=False)
_REVERBS = {
    'Warm Chamber': ({}, 0.88),
    'Vocal Plate': (dict(spaceModel='plate', character='natural', preDelayMs=56.0, decaySeconds=1.9,
                         sizePercent=52.0, widthPercent=132.0, lateBalancePercent=62.0, lowCutHz=220.0,
                         highCutHz=12500.0, diffusionPercent=86.0, densityPercent=90.0, modRateHz=0.18,
                         modDepthPercent=9.0, shimmerAmountPercent=14.0, bassMult=0.65, trebleMult=1.05,
                         duckAmountPercent=46.0, duckReleaseMs=420.0, outputDb=-2.0), 0.82),
    'Dark Hall': (dict(spaceModel='hall', character='vintage', preDelayMs=38.0, decaySeconds=5.6, sizePercent=88.0,
                       widthPercent=164.0, lateBalancePercent=82.0, lowCutHz=260.0, highCutHz=4800.0,
                       diffusionPercent=70.0, densityPercent=76.0, modRateHz=0.21, modDepthPercent=24.0,
                       shimmerAmountPercent=18.0, bassMult=1.25, trebleMult=0.7, shimmerIntervalSemitones=7,
                       duckAmountPercent=18.0, duckReleaseMs=1100.0, outputDb=-3.5), 0.92),
    'Small Room': (dict(spaceModel='room', character='natural', preDelayMs=8.0, decaySeconds=0.7,
                        sizePercent=28.0, widthPercent=110.0, lateBalancePercent=48.0, lowCutHz=120.0,
                        highCutHz=14800.0, diffusionPercent=58.0, densityPercent=64.0, modRateHz=0.12,
                        modDepthPercent=4.0, shimmerAmountPercent=0.0, bassMult=0.75, trebleMult=0.85,
                        duckAmountPercent=12.0, duckReleaseMs=220.0, outputDb=-1.0), 0.74),
    'Ambient Bloom': (dict(spaceModel='hall', character='bloom', preDelayMs=72.0, decaySeconds=9.5,
                           sizePercent=96.0, widthPercent=188.0, lateBalancePercent=91.0, lowCutHz=340.0,
                           highCutHz=7200.0, diffusionPercent=94.0, densityPercent=98.0, modRateHz=0.14,
                           modDepthPercent=42.0, shimmerEnabled=True, shimmerAmountPercent=38.0,
                           bassMult=1.15, trebleMult=0.8, duckAmountPercent=8.0, duckReleaseMs=1800.0,
                           outputDb=-5.2), 0.96),
    'Shimmer Cloud': (dict(spaceModel='hall', character='bloom', preDelayMs=84.0, decaySeconds=12.4,
                           sizePercent=100.0, widthPercent=196.0, lateBalancePercent=94.0, lowCutHz=460.0,
                           highCutHz=9800.0, diffusionPercent=98.0, densityPercent=100.0,
                           earlyReflectionsEnabled=False, modRateHz=0.1, modDepthPercent=36.0,
                           shimmerEnabled=True, shimmerAmountPercent=72.0, bassMult=0.6, trebleMult=1.1,
                           duckAmountPercent=4.0, duckReleaseMs=2200.0, outputDb=-6.0), 0.98),
    'Endless Cathedral': (dict(spaceModel='hall', character='bloom', preDelayMs=110.0, decaySeconds=30.0,
                               sizePercent=100.0, widthPercent=200.0, lateBalancePercent=96.0, lowCutHz=420.0,
                               highCutHz=5600.0, diffusionPercent=100.0, densityPercent=100.0,
                               earlyReflectionsEnabled=False, modRateHz=0.08, modDepthPercent=55.0,
                               shimmerEnabled=True, shimmerAmountPercent=84.0, shimmerIntervalSemitones=19,
                               bassMult=1.35, trebleMult=0.65, duckAmountPercent=0.0, duckReleaseMs=2500.0,
                               outputDb=-7.0), 1.0),
}


_DRIVE = dict(type='emberform-drive', shape='tube', driveDb=12.0, asymmetryPercent=20.0, lowCutHz=90.0,
              highCutHz=12000.0, bits=8, crushRateHz=11025.0, widthPercent=100.0, duckAmountPercent=0.0,
              duckReleaseMs=250.0, duckThresholdDb=-24.0, levelMatch=True, outputDb=0.0, bypass=False)
_DRIVES = {
    'Warm Tube': ({}, 0.45),
    'Tape Glue': (dict(shape='tape', driveDb=9.0, asymmetryPercent=10.0, lowCutHz=30.0, highCutHz=15000.0), 0.35),
    'Drum Crunch': (dict(shape='overdrive', driveDb=24.0, asymmetryPercent=0.0, lowCutHz=120.0,
                         highCutHz=9000.0), 0.40),
    'Bass Grit': (dict(shape='fuzz', driveDb=15.0, asymmetryPercent=30.0, lowCutHz=220.0, highCutHz=5500.0,
                       widthPercent=0.0), 0.50),
    'Fuzz Wall': (dict(shape='fuzz', driveDb=30.0, asymmetryPercent=40.0, lowCutHz=160.0, highCutHz=7000.0,
                       widthPercent=140.0, outputDb=-1.0), 0.50),
    'Industrial Clip': (dict(shape='hard-clip', driveDb=30.0, asymmetryPercent=0.0, lowCutHz=200.0,
                             highCutHz=11000.0, outputDb=-1.5), 0.45),
    'Telephone': (dict(shape='overdrive', driveDb=18.0, asymmetryPercent=15.0, lowCutHz=600.0,
                       highCutHz=3200.0, widthPercent=0.0), 0.55),
    'Octave Up': (dict(shape='rectifier', driveDb=6.0, asymmetryPercent=0.0, lowCutHz=300.0,
                       highCutHz=9000.0, widthPercent=120.0), 0.35),
    'Wavefolder': (dict(shape='foldback', driveDb=15.0, asymmetryPercent=15.0, lowCutHz=180.0,
                        highCutHz=10000.0, widthPercent=150.0, outputDb=-1.0), 0.40),
    'Lo-Fi Crush': (dict(shape='bitcrush', driveDb=3.0, asymmetryPercent=0.0, lowCutHz=60.0, highCutHz=8000.0,
                         bits=10, crushRateHz=16000.0), 0.45),
    '8-Bit Grit': (dict(shape='bitcrush', driveDb=6.0, asymmetryPercent=0.0, lowCutHz=150.0, highCutHz=14000.0,
                        bits=5, crushRateHz=6000.0, outputDb=-2.0), 0.40),
    'Pumping Heat': (dict(driveDb=18.0, asymmetryPercent=35.0, lowCutHz=120.0, highCutHz=10000.0,
                          widthPercent=130.0, duckAmountPercent=70.0, duckReleaseMs=180.0), 0.55),
}


def delay(preset='Wide Tape Echo', **changes):
    """An Echoform delay module from one of the application's presets, with changed keys."""
    settings, level = _DELAYS[preset]
    return dict(_DELAY, **{**settings, **changes}, _return=level)


def reverb(preset='Warm Chamber', **changes):
    """An Aetherform reverb module from one of the application's presets, with changed keys."""
    settings, level = _REVERBS[preset]
    return dict(_REVERB, **{**settings, **changes}, _return=level)


def drive(preset='Warm Tube', **changes):
    """An Emberform drive module from one of the application's presets, with changed keys."""
    settings, level = _DRIVES[preset]
    return dict(_DRIVE, **{**settings, **changes}, _return=level)
