"""Check the stress fixture and its audio comparison without opening an output device."""
import json
from pathlib import Path
import struct
import sys
import tempfile
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import verify_player as verify  # noqa: E402


class PlayerStressTests(unittest.TestCase):
    def test_fixture_exercises_all_lanes_and_keeps_unused_library_files_out_of_the_song(self):
        with tempfile.TemporaryDirectory() as folder:
            library, path = verify.fixture(Path(folder), 9)
            song = json.loads(path.read_bytes())
            self.assertEqual(len(list(library.rglob('*.wav'))), 73)
            self.assertEqual(len(song['samples']), 64)
            self.assertTrue(all(Path(item['path']).is_file() for item in song['samples']))
            self.assertEqual([len(lane['placements']) for lane in song['lanes']], [16] * 64)
            self.assertEqual(sum('drive' in lane for lane in song['lanes']), 8)
            self.assertTrue(all(all(lane['sends']) for lane in song['lanes']))
            self.assertTrue(all(bus['powered'] and bus['module']['type'] != 'empty'
                                for bus in song['fxBuses']))
            self.assertTrue(song['master']['limiter']['on'])
            self.assertEqual(song['master']['limiter']['gain'], verify.GAIN_DB)
            self.assertIsNone(song['song']['loopRegion'])

    def test_capture_skips_metadata_and_checks_float_format_and_complete_frames(self):
        def chunk(name, data):
            return name + struct.pack('<I', len(data)) + data + bytes(len(data) % 2)

        def wav(code, data):
            header = struct.pack('<HHIIHH', code, 2, 48000, 384000, 8, 32)
            parts = chunk(b'fmt ', header) + chunk(b'JUNK', b'data!') + chunk(b'data', data)
            return b'RIFF' + struct.pack('<I', len(parts) + 4) + b'WAVE' + parts

        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / 'device.wav'
            samples = struct.pack('<ff', .75, -.25)
            path.write_bytes(wav(3, samples))
            rate, pcm = verify.read_capture(path)
            self.assertEqual(rate, 48000)
            np.testing.assert_array_equal(pcm, [[.75, -.25]])
            for data in [wav(1, samples), wav(3, samples[:4]), wav(3, samples)[:-1]]:
                path.write_bytes(data)
                with self.assertRaises(RuntimeError):
                    verify.read_capture(path)

    def test_comparison_checks_every_frame_and_rejects_a_short_reference(self):
        reference = np.arange(60, dtype=np.float32).reshape(-1, 2)
        actual = reference[:25].copy()
        self.assertEqual(verify.compare(actual, reference)['changed_frames'], 0)
        actual[-1, 1] = 0
        actual[4] = actual[3]
        diff = verify.compare(actual, reference)
        self.assertEqual(diff['first_change'], 4)
        self.assertEqual(diff['changed_frames'], 2)
        self.assertEqual(diff['peak_difference'], 49)
        with self.assertRaises(RuntimeError):
            verify.compare(reference, actual)

    def test_run_detection_rejects_a_wrapped_ring_silence_and_a_partial_restart(self):
        rate = 48000
        position = 2 * verify.RATE
        tone = np.full((2 * rate, 2), 0.1, dtype=np.float32)
        blank = np.zeros((rate, 2), dtype=np.float32)
        samples = np.vstack([tone, blank, tone])
        np.testing.assert_array_equal(verify.last_run(samples, rate, position), tone)
        samples[-rate:-rate // 2] = 0
        for invalid in [samples, tone, blank, np.vstack([blank, tone * np.nan])]:
            with self.assertRaises(RuntimeError):
                verify.last_run(invalid, rate, position)


if __name__ == '__main__':
    unittest.main()
