"""Read a saved native .mixjam song for verification scripts.

The result uses the field names of the earlier JSON project format, which the
application still opens. The scripts compare songs in that form and write it
back as input. The file's application version and timestamps are left out, so
two saves of one song compare equal.
"""
import json
import math
from copy import deepcopy
from pathlib import Path

FORMAT_VERSION = 30
LIMITER_GAIN_RANGE = (-60.0, 12.0)  # src/master/knobs.rs
MAX_LANE_GROUP_NAME = 32  # src/engine/groups.rs
LANE_ROLES = ('bass', 'drum', 'orchestra', 'voice', 'effect', 'keys', 'sphere', 'sequence', 'loop')
_GROUP_SWITCHES = ('muted', 'solo', 'collapsed')


def _reference(reference):
    if reference['type'] == 'native':
        return {'type': 'native', 'product': reference['product'],
                'native_id': reference['nativeId']}
    return reference


# The Booster pedals' keys in a saved board and its order: the key of versions 11
# to 15, then the key of version 16, which the projection uses. Match BOOSTER_KEYS
# in src/mixjam/song/migration.rs.
BOOSTER_KEYS = (('ejayEq', 'boosterEq'), ('ejayCompressor', 'boosterCompressor'),
                ('ejayWide', 'boosterWide'))


def _current_booster_keys(master):
    current = dict(BOOSTER_KEYS)
    board = {current.get(key, key): value for key, value in master.items()}
    board['order'] = [current.get(name, name) for name in master['order']]
    return board


def with_active_limiter(master):
    """Migrate an inactive limiter without applying its dormant gain or key."""
    limiter = master.get('limiter')
    if limiter is None:  # Version 11 has only the Booster pedals.
        return master
    if type(limiter.get('on')) is not bool:
        raise ValueError('Limiter on must be a boolean.')
    gain = limiter.get('gain')
    low, high = LIMITER_GAIN_RANGE
    if type(gain) not in (int, float) or not low <= gain <= high:
        raise ValueError(f'Limiter gain must be from {low:g} to {high:g} dB.')
    key = limiter.get('key', 0)
    if type(key) is not int or not 0 <= key <= 64:
        raise ValueError('Limiter key must be an integer from 0 to 64.')
    if limiter['on']:
        return master
    active = dict(limiter, on=True, gain=0.0)
    active.pop('key', None)
    return dict(master, limiter=active)


def _saved_master(document, version):
    master = document['master']
    if not isinstance(master, dict):
        raise RuntimeError('The master pedalboard must be a JSON object.')
    if any(not isinstance(value, dict) for name, value in master.items()
           if name not in ('bypass', 'trim', 'order')):
        raise RuntimeError('The master pedals must be JSON objects.')
    if version < 28 and (
            {'scHpfHz', 'mix', 'makeupDb'}.intersection(master.get('busCompressor', {}))
            or 'style' in master.get('limiter', {})):
        raise RuntimeError(f'Version {version} songs cannot contain v28 master parameters.')
    return master if version >= 16 else _current_booster_keys(master)


def _bypassed_limiter_exceeds_keys(document, master):
    """A bypassed board previously used no key slots."""
    key = master['limiter'].get('key')
    if not master.get('bypass') or not key:
        return False
    keys = {lane['ducker']['key'] for lane in document['lanes']
            if lane.get('ducker', {}).get('on')}
    keys.update(bus['module']['duckKey'] for bus in document.get('fxBuses', [])
                if bus['module'].get('duckKey'))
    return key not in keys and len(keys) == 8


def _master(document):
    version = document['formatVersion']
    if version >= 12:
        try:
            master = with_active_limiter(_saved_master(document, version))
            if _bypassed_limiter_exceeds_keys(document, master):
                master['limiter'].pop('key')
            return master
        except ValueError as error:
            raise RuntimeError(str(error)) from error
    # Match MasterChain::default and the version-11 migration in src/mixjam/song/migration.rs.
    # Keep this projection usable as a schema-4 JSON input to the executable.
    pedals = {
        'boosterEq': {'on': False, 'bands': [50] * 10},
        'boosterCompressor': {'on': False, 'drive': 500, 'speed': 500, 'gain': 500},
        'boosterWide': {'on': False, 'spread': 500},
        'softClip': {'on': False, 'amount': 1.5, 'ceiling': -0.5},
        'tube': {'on': False, 'drive': 2.5, 'mix': 100.0},
        'trimEq': {'on': False, 'highPass': 20.0, 'mud': -1.5, 'harsh': -1.0},
        'busCompressor': {'on': False, 'threshold': -16.0, 'ratio': 2.0,
                          'attack': 10.0, 'release': 300.0},
        'maximizer': {'on': False, 'boost': 10.0},
        'liftEq': {'on': False, 'low': 1.0, 'air': 1.0},
        'tape': {'on': False, 'drive': 2.0, 'speed': 30},
        'imaging': {'on': False, 'width': 105.0, 'monoBelow': 120.0},
        'multiband': {'on': False, 'low': 20.0, 'mid': 15.0, 'high': 20.0},
        'limiter': {'on': True, 'gain': 0.0, 'ceiling': -1.0},
    }
    master = {'trim': 0.0, 'order': list(pedals), **pedals}
    if version == 11:
        saved = _saved_master(document, version)
        master['order'][:3] = saved['order']
        for _, name in BOOSTER_KEYS:
            master[name] = saved[name]
    return master


def _fx_buses(document):
    # Match FxBuses::default: every bus empty, on, at full return, limited. The
    # project holds each bus's return lane apart from its settings.
    if document['formatVersion'] >= 13:
        return [{key: value for key, value in bus.items() if key != 'returnAutomation'}
                for bus in document['fxBuses']]
    return [{'module': {'type': 'empty'}, 'powered': True, 'returnLevel': 1.0,
             'limiter': True} for _ in range(4)]


def _return_automation(document):
    """Each FX bus's return lane, from version 23; none before."""
    return [deepcopy(bus.get('returnAutomation', [])) for bus in document.get('fxBuses', [])]


# Match ChannelEq::default: the EQ off, every band flat.
_FLAT_EQ = {'on': False, 'lowCut': 20.0, 'lowHz': 100.0, 'lowDb': 0.0, 'midHz': 1000.0,
            'midDb': 0.0, 'midQ': 1.0, 'highHz': 8000.0, 'highDb': 0.0, 'highCut': 20000.0}

# Match Ducker::default: disabled, with track 1 as its retained key.
_NO_DUCKER = {'on': False, 'key': 1, 'threshold': -30.0, 'depth': 6.0,
              'attack': 2.0, 'release': 120.0}

# Match DuckerParam::Threshold's range in src/ducker.rs, in dBFS.
_DUCKER_THRESHOLD = (-60.0, 0.0)


def _ducker(lane, version, master_gain):
    """A lane's ducker as the current format reads it. Match
    threshold_without_master_gain in src/mixjam/song/migration.rs: a version 17
    key held the master gain, so its threshold moves by -20*log10(masterGain)
    dB, held to its range. A master gain of 0 or less left the key silent: it
    stays. So does a threshold outside its range, which the application rejects."""
    ducker = deepcopy(lane.get('ducker', _NO_DUCKER))
    low, high = _DUCKER_THRESHOLD
    threshold = ducker.get('threshold')
    if (version < 18 and 'ducker' in lane and isinstance(master_gain, (int, float))
            and math.isfinite(master_gain) and master_gain > 0
            and isinstance(threshold, (int, float)) and low <= threshold <= high):
        moved = threshold - 20.0 * math.log10(master_gain)
        ducker['threshold'] = min(max(moved, low), high)
    return ducker


# Match Drive::default: disabled at its default settings.
_NO_DRIVE = {'on': False, 'amount': 12.0, 'character': 25.0, 'mix': 50.0, 'focus': 100.0,
             'output': 0.0}

# Match Compressor::default: disabled at its default settings.
_NO_COMPRESSOR = {'on': False, 'threshold': -20.0, 'ratio': 4.0, 'attack': 10.0,
                  'release': 100.0, 'makeup': 0.0}

# Match TRACK_WIDTH's default: the lane as wide as its clips.
_FULL_WIDTH = 100.0


def _check_strip_value(record, key, acceptable):
    if key in record and not acceptable(record[key]):
        raise RuntimeError(f'{key} is not a valid version-29 channel strip setting.')


def _check_strip_number(record, key, low, high):
    _check_strip_value(record, key,
                       lambda value: type(value) in (int, float) and low <= value <= high)


def _channel_strip(lane, version):
    eq, compressor = lane.get('eq'), lane.get('compressor')
    fields = ('monoBelowHz', 'filterResonance', 'filterSlope')
    for name, settings in (('EQ', eq), ('compressor', compressor)):
        if settings is not None and not isinstance(settings, dict):
            raise RuntimeError(f'The channel {name} must be a JSON object.')
    if version < 29 and (
            any(field in lane for field in fields)
            or 'cutSlope' in (eq or {}) or 'scHpfHz' in (compressor or {})):
        raise RuntimeError(f'Version {version} lanes cannot contain v29 channel strip keys.')
    slopes = ('12db', '24db')
    _check_strip_value(eq or {}, 'cutSlope', lambda slope: slope in slopes)
    _check_strip_value(lane, 'filterSlope', lambda slope: slope in slopes)
    _check_strip_number(compressor or {}, 'scHpfHz', 20.0, 250.0)
    _check_strip_number(lane, 'monoBelowHz', 20.0, 300.0)
    _check_strip_number(lane, 'filterResonance', 0.0, 100.0)
    return {
        'eq': deepcopy(_FLAT_EQ if eq is None else eq),
        'compressor': deepcopy(_NO_COMPRESSOR if compressor is None else compressor),
        'width': lane.get('width', _FULL_WIDTH),
        'mono_below_hz': lane.get('monoBelowHz', 20.0),
        'filter_resonance': lane.get('filterResonance', 0.0),
        'filter_slope': lane.get('filterSlope', '12db'),
    }


# Match Fades::default: no fade at either edge.
_NO_FADES = {'in': {'ticks': 0, 'curve': 'linear'}, 'out': {'ticks': 0, 'curve': 'linear'}}


def validate_lane_groups(groups, lanes=None):
    """Validate saved group records. The writer checks occupancy after placements are added."""
    if not isinstance(groups, list) or len(groups) > 64:
        raise ValueError('Lane groups must be a list of up to 64 records.')
    names, tracks = set(), set()
    for group in groups:
        _validate_group_fields(group, names)
        _validate_group_tracks(group['tracks'], lanes, tracks)


def _validate_group_fields(group, names):
    required = {'name', 'role', 'tracks'}
    allowed = required | {'gain', *_GROUP_SWITCHES}
    if not isinstance(group, dict) or not required <= group.keys() <= allowed:
        raise ValueError('Lane groups require name, role, and tracks, with optional mixer controls.')
    name = group['name']
    if (not isinstance(name, str) or name != name.strip() or not 1 <= len(name) <= MAX_LANE_GROUP_NAME
            or any(ord(c) < 32 or 127 <= ord(c) < 160 or 0xD800 <= ord(c) <= 0xDFFF
                   or c in '\u2028\u2029' for c in name)):
        raise ValueError(f'Lane group names must be 1 to {MAX_LANE_GROUP_NAME} trimmed characters on one line.')
    if name.lower() in names:
        raise ValueError(f'Duplicate lane group name {name!r}.')
    names.add(name.lower())
    if group['role'] not in LANE_ROLES:
        raise ValueError(f'Unknown lane group role {group["role"]!r}.')
    gain = group.get('gain', 1.0)
    if type(gain) not in (int, float) or not 0 <= gain <= 4:
        raise ValueError('Lane group amplitude must be from 0 to 4.')
    if any(type(group.get(key, False)) is not bool for key in _GROUP_SWITCHES):
        raise ValueError('Lane group switches must be booleans.')


def _validate_group_tracks(tracks, lanes, assigned):
    if not isinstance(tracks, list) or not tracks:
        raise ValueError('A lane group must contain at least one track.')
    for track in tracks:
        if type(track) is not int or not 1 <= track <= 64:
            raise ValueError('Lane group track numbers must be integers from 1 to 64.')
        if track in assigned:
            raise ValueError(f'Track {track} belongs to more than one lane group.')
        assigned.add(track)
        if lanes is not None and (track > len(lanes) or not _occupied(lanes[track - 1])):
            raise ValueError(f'A lane group references empty track {track}.')


def _occupied(lane):
    return lane['placements'] or lane.get('solo', False)


def saved_lane_groups(document):
    song = document['song']
    if 'laneGroups' not in song:
        return []
    if document['formatVersion'] < 30:
        raise ValueError(f'Version {document["formatVersion"]} songs cannot contain laneGroups.')
    groups = song['laneGroups']
    validate_lane_groups(groups, document['lanes'])
    return groups


def _lane_groups(document):
    try:
        groups = saved_lane_groups(document)
    except ValueError as error:
        raise RuntimeError(str(error)) from error
    return [
        {'name': group['name'], 'role': group['role'],
         'tracks': [track - 1 for track in group['tracks']],
         **({'gain': group['gain']} if group.get('gain', 1.0) != 1.0 else {}),
         **{key: True for key in _GROUP_SWITCHES if group.get(key, False)}}
        for group in groups
    ]


def read_song(path):
    document = json.loads(Path(path).read_text(encoding='utf-8'))
    version = document['formatVersion']
    if type(version) is not int or version not in range(8, FORMAT_VERSION + 1):
        raise RuntimeError(f'{path} is not a format version 8 through {FORMAT_VERSION} .mixjam song.')
    song = document['song']
    clips = [{'id': item['id'], 'sample_id': item['sampleId'], 'track': track,
              'start_tick': item['startTick'], 'length_ticks': item['durationTicks'],
              'offset_frames': item['offsetFrames'], 'gain': item['gain'],
              'fades': deepcopy(item.get('fades', _NO_FADES)),
              'pitch_cents': item.get('pitchCents', 0),
              **({'reverse': True} if item.get('reverse') else {})}
             for track, lane in enumerate(document['lanes']) for item in lane['placements']]
    returns = _return_automation(document)
    lane_groups = _lane_groups(document)
    imported = []
    for item in document['samples']:
        sample = {'id': item['id'], 'name': item['name'], 'group_name': item['groupName'],
                  'path': item['path'], 'source_bpm': item['sourceBpm']}
        if item['sourceSampleRate'] is not None:
            sample['source_sample_rate'] = item['sourceSampleRate']
        sample['origin'] = item['origin']
        imported.append(sample)
    return {
        'schema_version': 4,
        'title': song['title'],
        'author': song['author'],
        'bpm': song['bpm'],
        'master_gain': song['masterGain'],
        'master': _master(document),
        'fx': _fx_buses(document),
        **({'return_automation': returns} if any(returns) else {}),
        'pitch_ratio': 1.0,
        'tracks': [{'gain': abs(lane['gain']) if version == 8 else lane['gain'],
                    'polarity_inverted': (math.copysign(1, lane['gain']) < 0
                                          if version == 8 else lane['polarityInverted']),
                    'pan': lane['pan'],
                    'left_enabled': lane['leftEnabled'],
                    'right_enabled': lane['rightEnabled'],
                    'muted': lane.get('muted', False),
                    'solo': lane.get('solo', False),
                    'sends': lane.get('sends', [0.0] * 4),
                    'automation': lane.get('automation', {}),
                    'drive': deepcopy(lane.get('drive', _NO_DRIVE)),
                    **_channel_strip(lane, version),
                    'ducker': _ducker(lane, version, song['masterGain'])}
                   for lane in document['lanes']],
        'clips': sorted(clips, key=lambda clip: clip['id']),
        'loop_region': song['loopRegion'],
        'sections': [{'start_tick': section['startTick'], 'name': section['name']}
                     for section in song.get('sections', [])],
        **({'lane_groups': lane_groups} if lane_groups else {}),
        'imported_samples': imported,
        'missing_samples': [
            {'id': item['id'], 'name': item['name'], 'source_bpm': item['sourceBpm'],
             'sample_rate': item['sampleRate'], 'nominal_ticks': item['nominalTicks'],
             'length_inferred': item['lengthInferred'],
             'reference': _reference(item['reference']), 'reason': item['reason'],
             'metadata': item['metadata']} for item in document['missingSamples']],
        'sample_conflicts': [
            {'reference': item['reference'], 'sample_ids': item['sampleIds'],
             'candidates': item['candidates'], 'selected': item['selected'],
             'confirmed': item['confirmed'], 'source_spans': item['sourceSpans']}
            for item in document['sampleConflicts']],
        'import_notices': [{'source_bpm': item['sourceBpm'], 'target_bpm': item['targetBpm']}
                           for item in document['importNotices']],
        'source_notices': document['sourceNotices'],
        **({'source_settings': document['sourceSettings']}
           if document.get('sourceSettings') else {}),
        'libraries': document['libraries'],
    }
