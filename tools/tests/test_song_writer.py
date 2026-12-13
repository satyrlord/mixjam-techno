"""Verify that the Python song writer rejects invalid native controls without publishing them."""
from pathlib import Path
import re
import sys
import tempfile
import unittest
from unittest import mock

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'song'))
import mixjam  # noqa: E402
import render  # noqa: E402


class WriterTests(unittest.TestCase):
    def test_failed_sample_lookup_can_be_retried(self):
        song = mixjam.Song('lookup')
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / 'tone.wav'
            mixjam.write_wav(path, 44100, np.ones((8, 1)))
            with mock.patch('palette.product_file_name', side_effect=OSError('unavailable')):
                with self.assertRaises(OSError):
                    song.clip(1, path, 0, 1)
            self.assertFalse(song.sounds)
            self.assertFalse(song.samples)
            self.assertEqual(song.clip(1, path, 0, 1)['sampleId'], mixjam.IMPORTED_ID_START)

    def test_invalid_source_tempo_cannot_override_a_valid_tempo(self):
        song = mixjam.Song('tempo')
        song.tempo('tone.wav', 90)
        for value in (0, -1, float('nan'), float('inf')):
            with self.subTest(value=value), self.assertRaises(ValueError):
                song.tempo('tone.wav', value)
        self.assertEqual(song.tempos, {'tone.wav': 90})

    def test_invalid_rate_fails_before_timing_or_sample_registration(self):
        song = mixjam.Song('sample rate')
        data = np.ones((8, 1))
        with self.assertRaisesRegex(ValueError, 'sample rate'):
            mixjam.Sound('zero.wav', 140, decoded=(0, data))
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / 'source.wav'
            for rate in (384001, 768000):
                with self.subTest(rate=rate):
                    mixjam.write_wav(path, rate, data)
                    with self.assertRaisesRegex(ValueError, 'sample rate'):
                        song.clip(1, path, 0, 1)
                    self.assertFalse(song.sounds)
                    self.assertFalse(song.samples)
                    self.assertFalse(song.lanes[0]['placements'])
            for rate in (1, 384000):
                path = Path(directory) / f'{rate}.wav'
                mixjam.write_wav(path, rate, data)
                self.assertEqual(song.sound(path).rate, rate)
                self.assertEqual(song.samples[str(path)]['sourceSampleRate'], rate)

    def test_lane_settings_have_native_limits_and_reject_before_rename(self):
        song = mixjam.Song('mix')
        song.lane(1, 'Bass', 'bass', gain_db=mixjam.db(4), pan=-1, sends=(0, 0.1, 0.2, 1))
        before = song.lanes[0].copy()
        self.assertAlmostEqual(before['gain'], 4)
        for settings in (dict(gain_db=13), dict(gain_db=float('nan')), dict(pan=1.1),
                         dict(pan=-1.1), dict(pan=True), dict(sends=[1]), dict(sends=[0] * 5),
                         dict(sends=[0, 0, 0, -0.01]), dict(sends=[0, 1.1, 0, 0])):
            with self.subTest(settings=settings):
                with self.assertRaises(ValueError):
                    song.lane(1, 'Lead', 'lead', **settings)
                self.assertEqual(song.lanes[0], before)
                self.assertEqual((song.names[1], song.roles[1]), ('Bass', 'bass'))

    def test_bus_knob_and_return_automation_have_different_limits(self):
        song = mixjam.Song('FX')
        song.bus(1, mixjam.reverb(), return_level=1)
        song.automate_return(1, [(1, 2)])
        before = song.fx[0].copy()
        for level in (-0.1, 1.1, float('nan'), True):
            with self.subTest(level=level):
                with self.assertRaises(ValueError):
                    song.bus(1, mixjam.delay(), return_level=level)
                self.assertEqual(song.fx[0], before)

    def test_invalid_fx_switches_cannot_replace_the_bus(self):
        song = mixjam.Song('FX')
        song.bus(1, mixjam.reverb(), powered=False, limiter=False)
        before = song.fx[0].copy()
        self.assertIs(before['powered'], False)
        self.assertIs(before['limiter'], False)
        for field in ('powered', 'limiter'):
            for value in (1, 0, 'no', None):
                with self.subTest(field=field, value=value):
                    with self.assertRaisesRegex(ValueError, field):
                        song.bus(1, mixjam.delay(), **{field: value})
                    self.assertEqual(song.fx[0], before)

    def test_clip_limits_and_loop_overflow_do_not_leave_partial_placements(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / 'tone.wav'
            mixjam.write_wav(path, 44100, np.ones((44100, 1)))
            song = mixjam.Song('clips')
            end = mixjam.MAX_BARS * mixjam.TICKS_PER_BAR
            for settings in (dict(start_tick=-1), dict(length_ticks=0), dict(start_tick=end), dict(start_tick=0.5),
                             dict(gain_db=7), dict(pitch_cents=-2401), dict(pitch_cents=2401),
                             dict(offset_frames=-1), dict(offset_frames=2**32), dict(fade_out=-1),
                             dict(fade_in=1, curve_in='sine')):
                with self.subTest(settings=settings):
                    with self.assertRaises(ValueError):
                        song.clip(1, path, **dict({'start_tick': 0, 'length_ticks': 1}, **settings))
                    self.assertFalse(song.lanes[0]['placements'])
            with self.assertRaises(ValueError):
                song.loop(1, path, mixjam.MAX_BARS, mixjam.MAX_BARS + 1, size=0.25)
            with self.assertRaises(ValueError):
                song.loop(1, path, mixjam.MAX_BARS, mixjam.MAX_BARS, size=0.25, ring=True)
            with self.assertRaises(ValueError):
                song.loop(1, path, 1, 1, size=0.25, join_fade=float('nan'))
            with self.assertRaises(ValueError):
                song.phrase(1, path, 1, fade_in_beats=-1)
            clip = song.clip(1, path, end - 1, 1, pitch_cents=2400, gain_db=mixjam.db(2))
            self.assertEqual(clip['id'], 1)
            self.assertAlmostEqual(clip['gain'], 2)

    def test_tempo_list_matches_native_song_validation(self):
        source = (Path(__file__).resolve().parents[2] / 'src/engine.rs').read_text(encoding='utf-8')
        values = re.search(r'const SUPPORTED_BPMS: .*?= \[(.*?)\];', source).group(1)
        self.assertEqual(tuple(map(float, values.split(','))), mixjam.SUPPORTED_SONG_BPMS)
        with self.assertRaises(ValueError):
            mixjam.Song('unsupported', bpm=128).document()

    def test_invalid_song_does_not_replace_song_or_metadata(self):
        with tempfile.TemporaryDirectory() as directory:
            path = mixjam.Song('original').save(Path(directory) / 'song.mixjam')
            meta = path.with_suffix('.meta.json')
            before = path.read_bytes(), meta.read_bytes()
            for invalid_gain in (True, False):
                song = mixjam.Song('new', key='A minor')
                if invalid_gain:
                    song.master_gain = 4.1
                else:
                    song.master['trim'] = float('nan')
                with self.subTest(gain=invalid_gain), self.assertRaises(ValueError):
                    song.save(path)
                self.assertEqual((path.read_bytes(), meta.read_bytes()), before)

    def test_new_section_names_are_single_line_but_older_songs_remain_readable(self):
        song = mixjam.Song('sections')
        for name in ('A\u2028B', 'A\u2029B'):
            with self.subTest(name=name):
                with self.assertRaises(ValueError):
                    song.section(name, 1, 1)
                previous = song.document()
                previous['song']['sections'] = [dict(name=name, startTick=0)]
                self.assertTrue(render.cacheable_sections(previous))

    def test_loop_and_phrase_validate_before_registering_samples(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / 'tone.wav'
            mixjam.write_wav(path, 44100, np.ones((44100, 1)))
            song = mixjam.Song('precheck')
            for call in (
                lambda: song.loop(1, path, float('inf'), 2, size=0.25),
                lambda: song.loop(1, path, True, 2, size=0.25),
                lambda: song.loop(1, path, 1, 2, size=True),
                lambda: song.loop(1, path, 1, 2, size=0.25, ring=1),
                lambda: song.loop(1, path, 1, 2, size=0.25, gain_db=7),
                lambda: song.loop(1, path, 1, 2, size=0.25, pitch_cents=2401),
                lambda: song.phrase(1, path, float('nan')),
                lambda: song.phrase(1, path, True),
                lambda: song.phrase(1, path, 1, beat=False),
                lambda: song.phrase(1, path, 1, bars=0),
                lambda: song.phrase(1, path, 1, gain_db=7),
                lambda: song.phrase(1, path, 1, pitch_cents=-2401),
                lambda: song.phrase(1, path, 1, offset_frames=-1),
                lambda: song.clip(1, path, 0, 1, reverse=1),
            ):
                with self.assertRaises(ValueError):
                    call()
                self.assertFalse(song.sounds)
                self.assertFalse(song.samples)
                self.assertFalse(song.lanes[0]['placements'])

    def test_lane_group_and_strip_setters_reject_booleans_and_non_finite_numbers(self):
        from decimal import Decimal
        import math
        song = mixjam.Song('strict')
        song.lanes[0]['solo'] = True
        song.lanes[1]['solo'] = True
        for bad_gain in (True, False, float('nan'), float('inf'), 13):
            with self.subTest(gain=bad_gain), self.assertRaises(ValueError):
                song.lane_group('Bass', 'bass', [1], gain_db=bad_gain)
        for field in ('muted', 'solo', 'collapsed'):
            with self.subTest(field=field), self.assertRaises(ValueError):
                song.lane_group('Bass', 'bass', [1], **{field: 1})
        silent = song.lane_group('Silent', 'bass', [1], gain_db=-math.inf)
        self.assertEqual(silent['gain'], 0.0)
        dec = song.lane_group('Drums', 'drum', [2], gain_db=Decimal('-6'))
        self.assertAlmostEqual(dec['gain'], mixjam.gain(-6.0))

        for call in (
            lambda: song.eq(1, midDb=True),
            lambda: song.eq(1, on=1),
            lambda: song.drive(1, amount=True),
            lambda: song.drive(1, on=0),
            lambda: song.compressor(1, ratio=True),
            lambda: song.compressor(1, on='yes'),
            lambda: song.width(1, True),
            lambda: song.width(1, 100, mono_below=True),
            lambda: song.filter_settings(1, resonance=True),
            lambda: song.ducker(1, 2, depth=True),
            lambda: song.section('Intro', True, 4),
            lambda: song.section('Intro', 1, 0),
            lambda: song.section('Intro', 1, float('nan')),
            lambda: mixjam.board(trim=True),
            lambda: mixjam.board(trim=25),
            lambda: mixjam.board(limiter=dict(gain=True)),
            lambda: mixjam.board(limiter=dict(on=1)),
        ):
            with self.assertRaises(ValueError):
                call()
        self.assertEqual(song.sections, [])


if __name__ == '__main__':
    unittest.main()
