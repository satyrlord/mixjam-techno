"""Regression checks for the song projection used by artifact verification."""
import copy
import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'runtime'))
from mixjam_song import BOOSTER_KEYS, FORMAT_VERSION, read_song


class SongProjectionTests(unittest.TestCase):
    def project(self, document):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / 'song.mixjam'
            path.write_text(json.dumps(document), encoding='utf-8')
            return read_song(path)

    def document(self, version=10):
        return {
            'formatVersion': version,
            'song': {'title': 'Test', 'author': '', 'bpm': 140,
                     'masterGain': 0.75, 'loopRegion': None},
            'lanes': [{'gain': 0.5, 'polarityInverted': False, 'pan': 0,
                       'leftEnabled': True, 'rightEnabled': True, 'placements': []}],
            'samples': [], 'missingSamples': [], 'sampleConflicts': [],
            'importNotices': [], 'sourceNotices': [], 'libraries': [],
        }

    def test_format_version_matches_the_application(self):
        source = (Path(__file__).resolve().parents[2] / 'src' / 'mixjam' / 'song.rs').read_text(encoding='utf-8')
        line = next(line for line in source.splitlines() if 'const FORMAT_VERSION' in line)
        self.assertEqual(int(line.split('=')[1].strip(' ;')), FORMAT_VERSION)

    def test_version_12_song_preserves_all_master_settings(self):
        document = self.document(12)
        master = self.project(self.document())['master']
        master['trim'] = -2.5
        master['limiter'].update(on=True, ceiling=-0.3)
        master['order'][:2] = reversed(master['order'][:2])
        earlier = {current: name for name, current in BOOSTER_KEYS}
        document['master'] = {earlier.get(key, key): copy.deepcopy(value)
                              for key, value in master.items()}
        document['master']['order'] = [earlier.get(name, name) for name in master['order']]
        self.assertEqual(self.project(document)['master'], master)

    def test_version_27_projects_new_fx_settings(self):
        document = self.document(27)
        earlier = self.project(self.document())
        document['master'] = earlier['master']
        document['fxBuses'] = earlier['fx']
        module = dict(type='emberform-drive', levelMatch=False, duckThresholdDb=-18.0)
        throw = [dict(tick=256, value=0.75)]
        document['fxBuses'][0].update(module=module, returnAutomation=throw)
        projected = self.project(document)
        self.assertEqual(projected['fx'][0]['module'], module)
        self.assertEqual(projected['return_automation'][0], throw)

    def test_only_a_ninth_bypassed_limiter_key_reverts_to_own(self):
        document = self.document(28)
        default = self.project(self.document())
        document['master'] = default['master']
        document['fxBuses'] = default['fx']
        document['lanes'] = [dict(document['lanes'][0], ducker=dict(on=True, key=key))
                             for key in range(2, 10)]
        document['master']['bypass'] = True
        limiter = document['master']['limiter']
        limiter.update(key=9, gain=-5.0)
        self.assertEqual(self.project(document)['master']['limiter'], limiter)
        limiter['key'] = 10
        loaded = self.project(document)['master']['limiter']
        self.assertNotIn('key', loaded)
        self.assertEqual(loaded['gain'], -5.0)

    def test_version_28_projects_master_settings_and_earlier_versions_reject_them(self):
        document = self.document(28)
        earlier = self.project(self.document())
        document['master'] = earlier['master']
        document['fxBuses'] = earlier['fx']
        fields = {'busCompressor': {'scHpfHz': 110.0, 'mix': 65.0, 'makeupDb': 2.5},
                  'limiter': {'style': 'modern'}}
        for pedal, settings in fields.items():
            document['master'][pedal].update(settings)
        self.assertEqual(self.project(document)['master'], document['master'])

        document['formatVersion'] = 27
        for pedal, settings in fields.items():
            for field in settings:
                del document['master'][pedal][field]
        self.assertEqual(self.project(document)['master'], document['master'])
        for pedal, settings in fields.items():
            for field in settings:
                with self.subTest(pedal=pedal, field=field):
                    altered = copy.deepcopy(document)
                    altered['master'][pedal][field] = settings[field]
                    with self.assertRaisesRegex(RuntimeError, 'cannot contain v28 master parameters'):
                        self.project(altered)

    def test_master_and_pedals_require_named_fields(self):
        for version in (27, 28):
            document = self.document(version)
            earlier = self.project(self.document())
            document['fxBuses'] = earlier['fx']
            document['master'] = []
            with self.assertRaisesRegex(RuntimeError, 'master pedalboard must be a JSON object'):
                self.project(document)
            document['master'] = earlier['master']
            document['master']['busCompressor'] = [True, -16, 2, 10, 300, 0, 170, 44, 3]
            with self.assertRaisesRegex(RuntimeError, 'master pedals must be JSON objects'):
                self.project(document)

    def test_version_29_projects_channel_strip_settings(self):
        document = self.document(29)
        earlier = self.project(self.document())
        document['master'] = earlier['master']
        document['fxBuses'] = earlier['fx']
        eq = dict(earlier['tracks'][0]['eq'], on=True, cutSlope='24db')
        compressor = dict(earlier['tracks'][0]['compressor'], on=True, scHpfHz=120.0)
        settings = dict(eq=eq, compressor=compressor, monoBelowHz=140.0,
                        filterResonance=45.0, filterSlope='24db')
        for key, value in settings.items():
            with self.subTest(key=key):
                old = copy.deepcopy(document)
                old['formatVersion'] = 28
                old['lanes'][0][key] = value
                with self.assertRaisesRegex(RuntimeError, 'v29 channel strip keys'):
                    self.project(old)
        document['lanes'][0].update(settings)
        track = self.project(document)['tracks'][0]
        self.assertEqual(track['eq'], eq)
        self.assertEqual(track['compressor'], compressor)
        self.assertEqual((track['mono_below_hz'], track['filter_resonance'], track['filter_slope']),
                         (140.0, 45.0, '24db'))
        track = earlier['tracks'][0]
        self.assertEqual((track['mono_below_hz'], track['filter_resonance'], track['filter_slope']),
                         (20.0, 0.0, '12db'))

    def test_version_29_rejects_invalid_channel_strip_settings(self):
        document = self.document(29)
        earlier = self.project(self.document())
        document['master'] = earlier['master']
        document['fxBuses'] = earlier['fx']
        lane = document['lanes'][0]
        lane['eq'] = earlier['tracks'][0]['eq']
        lane['compressor'] = earlier['tracks'][0]['compressor']
        for record, key, invalid in [
            (lane['eq'], 'cutSlope', '48db'),
            (lane['compressor'], 'scHpfHz', 251),
            (lane, 'monoBelowHz', 301),
            (lane, 'filterResonance', -1),
            (lane, 'filterSlope', '48db'),
        ]:
            for value in (None, True, invalid):
                with self.subTest(key=key, value=value):
                    record[key] = value
                    with self.assertRaisesRegex(RuntimeError, key):
                        self.project(document)
            del record[key]

    def test_version_11_preserves_booster_and_adds_unity_limiter(self):
        document = self.document(11)
        defaults = self.project(self.document())['master']
        (eq, booster_eq), (compressor, booster_compressor), (wide, booster_wide) = BOOSTER_KEYS
        document['master'] = {earlier: copy.deepcopy(defaults[current])
                              for earlier, current in BOOSTER_KEYS}
        document['master']['order'] = [wide, eq, compressor]
        document['master'][wide].update(on=True, spread=700)
        result = self.project(document)['master']
        self.assertEqual(result['order'][:3], [booster_wide, booster_eq, booster_compressor])
        self.assertEqual(result[booster_wide], {'on': True, 'spread': 700})
        self.assertNotIn(wide, result)
        self.assertEqual(result['trim'], 0.0)
        for key in defaults['order'][3:]:
            self.assertEqual(result[key], defaults[key])
            self.assertEqual(result[key]['on'], key == 'limiter')

    def test_earlier_songs_keep_signed_gain_and_default_mute_semantics(self):
        for version in (8, 9, 10):
            document = self.document(version)
            if version == 8:
                document['lanes'][0]['gain'] = -0.5
            project = self.project(document)
            self.assertEqual(project['tracks'][0]['gain'], 0.5)
            self.assertEqual(project['tracks'][0]['polarity_inverted'], version == 8)
            self.assertFalse(project['tracks'][0]['muted'])
            self.assertEqual([key for key in project['master']['order']
                              if project['master'][key]['on']], ['limiter'])
            self.assertEqual(project['master']['limiter']['gain'], 0.0)

    def test_disabled_limiter_drops_only_dormant_gain_and_key(self):
        earlier = self.project(self.document())
        document = self.document(FORMAT_VERSION)
        document.update(master=earlier['master'], fxBuses=earlier['fx'])
        document['master']['bypass'] = True
        limiter = document['master']['limiter']
        limiter.update(on=False, gain=11, key=4, ceiling=-2.5, style='modern')
        self.assertEqual(self.project(document)['master']['limiter'],
                         dict(on=True, gain=0.0, ceiling=-2.5, style='modern'))
        limiter.update(on=True, gain=-11)
        self.assertEqual(self.project(document)['master']['limiter'], limiter)
        for field, value in (('gain', -60.1), ('gain', 12.1), ('key', 65)):
            limiter.update(on=False, gain=0, key=1)
            limiter[field] = value
            with self.assertRaisesRegex(RuntimeError, 'Limiter'):
                self.project(document)

    def test_version_13_keeps_sends_and_fx_buses_and_earlier_songs_default_them(self):
        document = self.document(13)
        document['master'] = self.project(self.document())['master']
        document['lanes'][0]['sends'] = [0.0, 0.25, 0.0, 1.0]
        buses = self.project(self.document())['fx']
        buses[1] = {'module': {'type': 'aetherform-reverb', 'decaySeconds': 2.8},
                    'powered': False, 'returnLevel': 0.5, 'limiter': True}
        document['fxBuses'] = buses
        project = self.project(document)
        self.assertEqual(project['tracks'][0]['sends'], [0.0, 0.25, 0.0, 1.0])
        self.assertEqual(project['fx'], buses)
        earlier = self.project(self.document(10))
        self.assertEqual(earlier['tracks'][0]['sends'], [0.0] * 4)
        self.assertTrue(all(bus['module'] == {'type': 'empty'} for bus in earlier['fx']))

    def test_version_14_keeps_fades_pitch_and_automation_and_earlier_songs_default_them(self):
        document = self.document(14)
        document['master'] = self.project(self.document())['master']
        document['fxBuses'] = self.project(self.document())['fx']
        document['lanes'][0]['sends'] = [0.0] * 4
        fades = {'in': {'ticks': 64, 'curve': 'equal-power'},
                 'out': {'ticks': 0, 'curve': 'linear'}}
        automation = {'volume': [{'tick': 0, 'value': -60.0}, {'tick': 256, 'value': 0.0}],
                      'filter': [{'tick': 512, 'value': -0.5}]}
        document['lanes'][0]['automation'] = automation
        document['lanes'][0]['placements'] = [
            {'id': 1, 'sampleId': 5, 'startTick': 0, 'durationTicks': 256,
             'offsetFrames': 0, 'gain': 1.0, 'fades': fades, 'pitchCents': -30},
            {'id': 2, 'sampleId': 5, 'startTick': 256, 'durationTicks': 256,
             'offsetFrames': 0, 'gain': 1.0}]
        project = self.project(document)
        self.assertEqual(project['tracks'][0]['automation'], automation)
        self.assertEqual((project['clips'][0]['fades'], project['clips'][0]['pitch_cents']),
                         (fades, -30))
        self.assertEqual(project['clips'][1]['pitch_cents'], 0)
        self.assertEqual(project['clips'][1]['fades']['in']['ticks'], 0)
        self.assertEqual(self.project(self.document(10))['tracks'][0]['automation'], {})

    def test_version_15_keeps_the_channel_eq_and_bypass_and_earlier_songs_default_them(self):
        document = self.document(15)
        master = self.project(self.document())['master']
        master['bypass'] = True
        document['master'] = master
        document['fxBuses'] = self.project(self.document())['fx']
        document['lanes'][0]['sends'] = [0.0] * 4
        eq = dict(self.project(self.document())['tracks'][0]['eq'], on=True, highDb=-9.0)
        document['lanes'][0]['eq'] = eq
        document['lanes'].append(copy.deepcopy(document['lanes'][0]))
        del document['lanes'][1]['eq']
        project = self.project(document)
        self.assertEqual(project['master']['bypass'], True)
        self.assertEqual(project['tracks'][0]['eq'], eq)
        self.assertFalse(project['tracks'][1]['eq']['on'])
        self.assertEqual(project['tracks'][1]['eq']['highCut'], 20000.0)
        earlier = self.project(self.document(10))
        self.assertFalse(earlier['tracks'][0]['eq']['on'])
        self.assertNotIn('bypass', earlier['master'])
        # Each lane's default is its own copy.
        earlier['tracks'][0]['eq']['on'] = True
        self.assertFalse(self.project(self.document(10))['tracks'][0]['eq']['on'])

    def test_version_16_keeps_its_booster_keys_and_earlier_songs_rename_theirs(self):
        current = self.project(self.document())['master']
        current['boosterWide'].update(on=True, spread=700)
        current['order'][:3] = ['boosterWide', 'boosterEq', 'boosterCompressor']
        renamed = {current_key: earlier for earlier, current_key in BOOSTER_KEYS}
        earlier = {renamed.get(key, key): value for key, value in current.items()}
        earlier['order'] = [renamed.get(name, name) for name in current['order']]
        for version, master in ((12, earlier), (15, earlier), (16, current)):
            document = self.document(version)
            document['master'] = copy.deepcopy(master)
            document['fxBuses'] = self.project(self.document())['fx']
            self.assertEqual(self.project(document)['master'], current, version)

    def test_unsupported_version_rejects(self):
        earlier = self.project(self.document())
        for version in (7, float(FORMAT_VERSION), FORMAT_VERSION + 1):
            with self.subTest(version=version):
                document = self.document(version)
                document.update(master=earlier['master'], fxBuses=earlier['fx'])
                with self.assertRaisesRegex(RuntimeError, 'is not a format version'):
                    self.project(document)

    def test_version_24_keeps_pitch_automation_in_the_json_project(self):
        document = self.document(24)
        earlier = self.project(self.document())
        document['master'] = earlier['master']
        document['fxBuses'] = earlier['fx']
        document['lanes'][0]['sends'] = [0.0] * 4
        stop = [dict(tick=128, value=0.0), dict(tick=256, value=-4800.0)]
        document['lanes'][0]['automation'] = {'pitch': stop}
        projected = self.project(document)
        self.assertEqual(projected['tracks'][0]['automation']['pitch'], stop)
        self.assertNotIn('pitch', earlier['tracks'][0]['automation'])

    def test_version_26_keeps_compression_automation_in_the_json_project(self):
        document = self.document(26)
        earlier = self.project(self.document())
        document['master'] = earlier['master']
        document['fxBuses'] = earlier['fx']
        document['lanes'][0]['sends'] = [0.0] * 4
        mix = [dict(tick=128, value=100.0), dict(tick=256, value=0.0)]
        document['lanes'][0]['automation'] = {'compression': mix}
        projected = self.project(document)
        self.assertEqual(projected['tracks'][0]['automation']['compression'], mix)
        self.assertNotIn('compression', earlier['tracks'][0]['automation'])

    def test_version_23_keeps_return_lanes_gates_and_reversed_clips(self):
        document = self.document(23)
        earlier = self.project(self.document())
        document['master'] = earlier['master']
        document['fxBuses'] = copy.deepcopy(earlier['fx'])
        throw = [dict(tick=0, value=0.25), dict(tick=448, value=2.0), dict(tick=512, value=0.25)]
        document['fxBuses'][1]['returnAutomation'] = throw
        document['lanes'][0]['sends'] = [0.0] * 4
        gate = [dict(tick=256, value=25.0)]
        document['lanes'][0]['automation'] = {'repeat': [dict(tick=256, value=16.0)], 'repeatGate': gate}
        placement = dict(id=1, sampleId=1, startTick=0, durationTicks=256, offsetFrames=0, gain=1.0)
        document['lanes'][0]['placements'] = [dict(placement, reverse=True),
                                              dict(placement, id=2, startTick=256)]
        projected = self.project(document)
        # The project holds the return lanes apart from the buses' settings.
        self.assertEqual(projected['return_automation'], [[], throw, [], []])
        self.assertNotIn('returnAutomation', projected['fx'][1])
        self.assertEqual(projected['fx'][1], earlier['fx'][1])
        self.assertEqual(projected['tracks'][0]['automation']['repeatGate'], gate)
        self.assertEqual([clip.get('reverse') for clip in projected['clips']], [True, None])
        # A song without them projects none, as earlier songs do.
        del document['fxBuses'][1]['returnAutomation']
        self.assertNotIn('return_automation', self.project(document))
        self.assertNotIn('return_automation', earlier)

    def test_version_22_keeps_the_drive_and_earlier_songs_have_it_off(self):
        document = self.document(22)
        earlier = self.project(self.document())
        document['master'] = earlier['master']
        document['fxBuses'] = earlier['fx']
        document['lanes'][0]['sends'] = [0.0] * 4
        drive = dict(on=True, amount=18.0, character=60.0, mix=40.0, focus=98.0, output=-1.5)
        document['lanes'][0]['drive'] = drive
        document['lanes'].append(copy.deepcopy(document['lanes'][0]))
        del document['lanes'][1]['drive']
        projected = self.project(document)
        self.assertEqual(projected['tracks'][0]['drive'], drive)
        off = dict(on=False, amount=12.0, character=25.0, mix=50.0, focus=100.0, output=0.0)
        self.assertEqual(projected['tracks'][1]['drive'], off)
        self.assertEqual(earlier['tracks'][0]['drive'], off)
        # Each lane's default is its own copy.
        projected['tracks'][1]['drive']['on'] = True
        self.assertFalse(self.project(document)['tracks'][1]['drive']['on'])

    def test_version_21_keeps_repeat_automation_in_the_json_project(self):
        document = self.document(21)
        earlier = self.project(self.document())
        document['master'] = earlier['master']
        document['fxBuses'] = earlier['fx']
        automation = {'pan': [{'tick': 0, 'value': -1.0}, {'tick': 64, 'value': 1.0}],
                      'repeat': [{'tick': 0, 'value': 8.0}, {'tick': 32, 'value': 16.0},
                                 {'tick': 48, 'value': 32.0}, {'tick': 64, 'value': 0.0}]}
        document['lanes'][0]['automation'] = automation
        self.assertEqual(self.project(document)['tracks'][0]['automation'], automation)

    def test_version_20_keeps_pan_automation_in_the_json_project(self):
        document = self.document(20)
        earlier = self.project(self.document())
        document['master'] = earlier['master']
        document['fxBuses'] = earlier['fx']
        automation = {'volume': [{'tick': 0, 'value': -6.0}],
                      'pan': [{'tick': 0, 'value': -1.0}, {'tick': 16, 'value': 1.0}]}
        document['lanes'][0]['automation'] = automation
        self.assertEqual(self.project(document)['tracks'][0]['automation'], automation)

    def test_version_19_keeps_sections_in_the_json_project(self):
        document = self.document(19)
        earlier = self.project(self.document())
        document['master'] = earlier['master']
        document['fxBuses'] = earlier['fx']
        document['song']['sections'] = [dict(startTick=0, name='Intro'),
                                        dict(startTick=2048, name='Outro')]
        self.assertEqual(self.project(document)['sections'],
                         [dict(start_tick=0, name='Intro'), dict(start_tick=2048, name='Outro')])
        del document['song']['sections']
        self.assertEqual(self.project(document)['sections'], [])
        self.assertEqual(earlier['sections'], [])

    def test_version_18_keeps_the_second_peak_compressor_and_width(self):
        document = self.document(18)
        earlier = self.project(self.document())
        document['master'] = earlier['master']
        document['fxBuses'] = earlier['fx']
        document['lanes'][0]['sends'] = [0.0] * 4
        eq = dict(earlier['tracks'][0]['eq'], on=True, peak2Hz=191.0, peak2Db=-9.0)
        compressor = dict(on=True, threshold=-24.0, ratio=6.0, attack=0.5, release=100.0, makeup=3.0)
        document['lanes'][0].update(eq=eq, compressor=compressor, width=40.0)
        document['lanes'].append(copy.deepcopy(document['lanes'][0]))
        for key in ('eq', 'compressor', 'width'):
            del document['lanes'][1][key]
        projected = self.project(document)
        self.assertEqual(projected['tracks'][0]['eq'], eq)
        self.assertEqual(projected['tracks'][0]['compressor'], compressor)
        self.assertEqual(projected['tracks'][0]['width'], 40.0)
        self.assertEqual(projected['tracks'][1]['compressor'], dict(compressor, on=False, threshold=-20.0,
                                                                     ratio=4.0, attack=10.0, makeup=0.0))
        self.assertEqual(projected['tracks'][1]['width'], 100.0)
        self.assertEqual(earlier['tracks'][0]['width'], 100.0)
        self.assertFalse(earlier['tracks'][0]['compressor']['on'])

    def test_version_17_preserves_duckers_and_master_and_fx_keys(self):
        document = self.document(17)
        # At a master gain of 1 the ducker threshold does not move.
        document['song']['masterGain'] = 1.0
        earlier = self.project(self.document())
        document['master'] = earlier['master']
        document['master']['busCompressor'].update(on=True, key=2)
        document['fxBuses'] = earlier['fx']
        document['fxBuses'][0]['module'] = {'type': 'echoform-delay', 'duckKey': 3}
        ducker = dict(on=True, key=2, threshold=-30.0, depth=6.0, attack=2.0, release=120.0)
        document['lanes'][0]['ducker'] = ducker
        document['lanes'].append(copy.deepcopy(document['lanes'][0]))
        del document['lanes'][1]['ducker']
        projected = self.project(document)
        self.assertEqual(projected['tracks'][0]['ducker'], ducker)
        self.assertEqual(projected['tracks'][1]['ducker'], dict(ducker, on=False, key=1))
        self.assertEqual(projected['master'], document['master'])
        self.assertEqual(projected['fx'], document['fxBuses'])
        self.assertEqual(earlier['tracks'][0]['ducker'], dict(ducker, on=False, key=1))

    def test_version_17_ducker_thresholds_move_by_the_master_gain(self):
        # A version 17 key held the master gain; version 18 leaves it out, so a
        # version 17 threshold rises 6.02 dB at a master gain of 0.5.
        def opened(version, master_gain, threshold, on=True):
            document = self.document(version)
            document['song']['masterGain'] = master_gain
            earlier = self.project(self.document())
            document['master'] = earlier['master']
            document['fxBuses'] = earlier['fx']
            document['lanes'][0]['sends'] = [0.0] * 4
            document['lanes'][0]['ducker'] = dict(on=on, key=2, threshold=threshold, depth=6.0,
                                                  attack=2.0, release=120.0)
            document['lanes'].append(copy.deepcopy(document['lanes'][0]))
            del document['lanes'][1]['ducker']
            tracks = self.project(document)['tracks']
            self.assertEqual(tracks[1]['ducker']['threshold'], -30.0)
            return tracks[0]['ducker']
        ducker = opened(17, 0.5, -18.0)
        self.assertAlmostEqual(ducker['threshold'], -18.0 + 6.0206, places=3)
        self.assertEqual(ducker, dict(on=True, key=2, threshold=ducker['threshold'], depth=6.0,
                                      attack=2.0, release=120.0))
        self.assertEqual(opened(18, 0.5, -18.0)['threshold'], -18.0)
        for master_gain, threshold, moved in ((0.5, -3.0, 0.0), (2.0, -58.0, -60.0),
                                              (0.0, -18.0, -18.0)):
            self.assertAlmostEqual(opened(17, master_gain, threshold, on=False)['threshold'],
                                   moved, places=3)
        # A threshold outside its range stays, so the application still rejects it.
        for master_gain, threshold in ((1.0, 5.0), (0.5, -61.0), (2.0, 3.0)):
            self.assertEqual(opened(17, master_gain, threshold)['threshold'], threshold)

    def test_default_fades_are_independent_between_clips_and_reads(self):
        document = self.document(10)
        document['lanes'][0]['placements'] = [
            {'id': index, 'sampleId': 5, 'startTick': index * 256,
             'durationTicks': 256, 'offsetFrames': 0, 'gain': 1.0}
            for index in (1, 2)]
        project = self.project(document)
        project['clips'][0]['fades']['in']['ticks'] = 64
        self.assertEqual(project['clips'][1]['fades']['in']['ticks'], 0)
        self.assertEqual(self.project(document)['clips'][0]['fades']['in']['ticks'], 0)

    def test_version_30_projects_lane_groups_and_omits_when_absent(self):
        self.assertEqual(FORMAT_VERSION, 30)
        earlier = self.project(self.document())
        ungrouped = self.document(30)
        ungrouped['master'] = copy.deepcopy(earlier['master'])
        ungrouped['fxBuses'] = copy.deepcopy(earlier['fx'])
        self.assertNotIn('lane_groups', self.project(ungrouped))
        grouped = copy.deepcopy(ungrouped)
        grouped['lanes'] *= 4
        grouped['lanes'][0]['solo'] = True
        grouped['song']['laneGroups'] = [
            {'name': 'Bass', 'role': 'bass', 'tracks': [1, 4], 'gain': 0.5, 'muted': True, 'collapsed': True}
        ]
        projected = self.project(grouped)
        self.assertEqual(
            projected['lane_groups'],
            [{'name': 'Bass', 'role': 'bass', 'tracks': [0, 3], 'gain': 0.5, 'muted': True, 'collapsed': True}],
        )

        for field, value in (('gain', None), ('role', 'Bass'), ('tracks', [1, 1]),
                             ('tracks', [5]), ('muted', 1), ('name', ' Bass')):
            with self.subTest(field=field, value=value):
                invalid = copy.deepcopy(grouped)
                invalid['song']['laneGroups'][0][field] = value
                with self.assertRaisesRegex(RuntimeError, '[Ll]ane group'):
                    self.project(invalid)
        grouped['formatVersion'] = 29
        with self.assertRaisesRegex(RuntimeError, 'cannot contain laneGroups'):
            self.project(grouped)


if __name__ == '__main__':
    unittest.main()
