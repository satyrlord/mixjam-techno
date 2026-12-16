"""Audio augmentation checks. Run with NumPy and SciPy installed."""
import unittest
from unittest.mock import patch

import numpy as np

from augment_audio import RATES, augment, mix, views
from collect_audio import features
from field_mixes import prepare, training_fields
from train_director import paired_crops, predict, refine_field_mixes, train_sound


def field_batch(key, label, size=4):
    return dict(group=np.repeat(key, size), y=np.repeat(label, size),
                split=np.repeat("train", size), x=np.eye(size, 64))


class AugmentationTests(unittest.TestCase):
    def test_reserved_families_and_music_cannot_enter_field_mixes(self):
        test = dict(key="a", family="ducks", split="test", label="nature")
        self.assertEqual(list(training_fields([test])), [])
        with self.assertRaisesRegex(ValueError, "family"):
            list(training_fields([test, dict(test, key="b", split="train")]))
        with patch("field_mixes.music_crops", return_value=[(None, 48000, "other")]):
            with self.assertRaisesRegex(ValueError, "music crops"):
                prepare(field_batch("song", "music"), [], [])

    def test_field_training_excludes_reserved_audio_and_incomplete_groups(self):
        base = field_batch("old", "water")
        for split in ("test", "feedback"):
            reserved = dict(base, split=np.repeat(split, 4))
            with self.assertRaisesRegex(ValueError, "training field"):
                paired_crops(reserved, base)
        with self.assertRaisesRegex(ValueError, "conflicting"):
            paired_crops(base, field_batch("old", "urban"))
        with self.assertRaisesRegex(ValueError, "four adjacent"):
            paired_crops(base, field_batch("new", "nature", 3))
        with self.assertRaisesRegex(ValueError, "four adjacent"):
            paired_crops(field_batch("old", "water", 1), field_batch("old", "water", 3))
        with self.assertRaisesRegex(ValueError, "one source"):
            paired_crops(base, dict(base, split=np.array(["train"])))
        invalid = field_batch("new", "nature")
        invalid["group"][0] = "bad"
        with self.assertRaisesRegex(ValueError, "four adjacent"):
            paired_crops(base, invalid)

    def test_field_fit_reduces_rate_variation_and_learns_new_label(self):
        base = field_batch("song", "music")
        base["x"] *= -1
        extra = field_batch("field", "nature")
        encoder = np.eye(4, 64), np.zeros(4), np.eye(4), np.zeros(4)
        fitted = refine_field_mixes(encoder, base, extra)
        before = predict(encoder, extra["x"])
        after = predict(fitted, extra["x"])
        self.assertLess(after.std(axis=0).mean(), before.std(axis=0).mean())
        self.assertGreater(after[:, 0].mean(), before[:, 0].mean())

    def test_feedback_only_changes_the_final_event_layer(self):
        batches = [field_batch(label, label) for label in ("nature", "water", "urban", "music")]
        base = {k: np.concatenate([batch[k] for batch in batches]) for k in batches[0]}
        extra = field_batch("forest", "nature")
        # A reviewed single crop must never enter a four-rate training group.
        review = dict(field_batch("review", "music", 1), split=np.array(["feedback"]))
        reviewed = {k: np.concatenate([base[k], review[k]]) for k in base}
        plain = train_sound(base, None, extra)
        fitted = train_sound(reviewed, None, extra)
        for before, after in zip(plain[:2], fitted[:2]):
            np.testing.assert_array_equal(before, after)
        self.assertGreater(fitted[3][3], plain[3][3])
        reviewed["group"][-1] = "music"
        with self.assertRaisesRegex(ValueError, "both sides"):
            train_sound(reviewed, None, extra)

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
