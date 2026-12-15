"""Audio augmentation checks. Run with NumPy and SciPy installed."""
import unittest
from unittest.mock import patch

import numpy as np

from augment_audio import RATES, augment, mix, views
from collect_audio import features


class AugmentationTests(unittest.TestCase):
    def test_one_source_stays_together_at_all_training_rates(self):
        tone = np.sin(np.arange(44100) * (2*np.pi*440/44100))
        rows = list(views(tone, 44100, 'music', 'original'))
        self.assertEqual(len(rows), len(RATES))
        self.assertEqual({row[1:] for row in rows}, {('music', 'original', 'train')})
        self.assertTrue(all(np.isfinite(row[0]).all() for row in rows))
        np.testing.assert_array_equal(rows[RATES.index(44100)][0], features(tone, 44100))
        self.assertFalse(list(views(np.zeros(44100), 44100, 'music', 'silent')))

    def test_a_partial_rate_group_cannot_enter_training(self):
        with patch('augment_audio.features', side_effect=[np.ones(64), None]):
            self.assertFalse(list(views(np.ones(44100), 44100, 'music', 'short')))

    def test_mixing_preserves_the_requested_level_difference(self):
        sound = np.sin(np.arange(32000) * (2*np.pi*400/32000))
        bed = np.sin(np.arange(48000) * (2*np.pi*800/48000))
        mixed = mix(sound, 32000, bed, 48000, 6)
        self.assertEqual(len(mixed), 48000)
        self.assertLessEqual(np.max(abs(mixed)), 1.0)
        spectrum = abs(np.fft.rfft(mixed))
        self.assertAlmostEqual(20*np.log10(spectrum[400]/spectrum[800]), 6, places=2)
        self.assertIsNone(mix(sound, 32000, np.zeros_like(bed), 48000, 6))
        self.assertIsNone(mix(sound[:100], 32000, bed, 48000, 6))

    def test_overlap_rejected_before_loading_the_library(self):
        data = dict(group=np.array(['same', 'same']), split=np.array(['train', 'test']),
                    y=np.array(['nature', 'nature']))
        with self.assertRaisesRegex(ValueError, "both sides"):
            augment(None, data, [], [])

    def test_feedback_cannot_be_reused_as_test_data(self):
        with self.assertRaisesRegex(ValueError, "before feedback"):
            augment(None, {"split": np.array(["feedback"])}, [], [])


if __name__ == '__main__':
    unittest.main()
