"""Checks for the director's mixed-recording features."""
import unittest

import numpy as np

import calls
from train_director import ASSETS


class CallTests(unittest.TestCase):
    def test_sweep_matches_native_features_and_out_of_range_inputs_are_skipped(self):
        for rate, reference in [
            (44100, [-70.75157, 12.05945, 9.02518, 2.34586, 2.81668, -38.60289, 2.30160]),
            (48000, [-69.93871, 11.97283, 9.46902, 2.29750, 3.31675, -38.02308, 2.25684]),
        ]:
            i = np.arange(4*rate, dtype=np.int64)
            t = i/rate
            ramp = ((i*1664525 + 1013904223) & 65535) / 65536 - .5
            mono = .15*np.sin(2*np.pi*440*t) + .06*np.sin(2*np.pi*(2600*t+600*t*t)) + .012*ramp
            x = calls.describe(mono.astype("f4"), rate)
            self.assertEqual(len(x), 104)
            np.testing.assert_allclose(x[[0,12,13,43,70,99,103]], reference, atol=.0001)
            self.assertIsNone(calls.describe(mono[:-1], rate))
            self.assertIsNone(calls.describe(mono, 96000))
            self.assertIsNone(calls.describe(np.zeros_like(mono), rate))
            gap_nan = mono.astype("f4")
            gap_nan[1100] = np.nan
            self.assertIsNone(calls.describe(gap_nan, rate))

    def test_noise_and_high_confidence_music_cannot_make_strong_calls(self):
        weights = np.fromfile(ASSETS / "director.bin", dtype="<f4")
        params = np.split(weights[3641:3954], [104, 208])
        for rate in calls.RATES:
            noise = np.random.default_rng(42).normal(size=4*rate)
            x = calls.describe(noise, rate)
            self.assertEqual(calls.support(params, x), 0)
        x = np.zeros((3, calls.FEATURES))
        x[:, 6] = 20
        params = np.zeros(104), np.ones(104), np.r_[np.zeros(104), 50]
        base = np.array([[.02,.01,.01,.96], [1.,0.,0.,0.], [.1,.2,.3,.4]])
        result = calls.include_calls(base, params, x)
        np.testing.assert_allclose(result.sum(axis=1), 1)
        self.assertAlmostEqual(result[0, 0], .12)
        np.testing.assert_allclose(result[1], base[1])
        self.assertGreater(result[2, 0], .85)
        nan_features = np.full((1, calls.FEATURES), np.nan)
        np.testing.assert_array_equal(calls.include_calls(base[:1], params, nan_features), base[:1])

    def test_reserved_and_mislabeled_sources_are_rejected_before_io(self):
        data = dict(group=np.array(list("abc")), split=np.array(["train", "feedback", "test"]),
                    y=np.array(["water", "music", "nature"]))
        for key, label in [("a","nature"),("b","bed"),("c","nature"),("d","urban")]:
            with self.assertRaisesRegex(ValueError, "training split"):
                calls.checked_sources(data, [dict(label=label, key=key)])
        conflicting = dict(group=np.array(["a", "a"]), split=np.array(["train", "train"]),
                           y=np.array(["nature", "music"]))
        with self.assertRaisesRegex(ValueError, "training split"):
            calls.checked_sources(conflicting, [dict(label="bed", key="a")])

    def test_fit_requires_controls_and_learns_from_labeled_examples(self):
        x = np.zeros((5, calls.FEATURES))
        labels = np.array(["nature", "music", "bed", "water", "urban"])
        x[:, 6] = 19
        x[0, 0] = 1
        params = calls.fit(x, labels)
        scores = calls.support(params, x)
        self.assertGreater(scores[0], scores[1])
        with self.assertRaisesRegex(ValueError, "training labels"):
            calls.fit(x[:4], labels[:4])
        x[0, 0] = np.nan
        with self.assertRaisesRegex(ValueError, "finite"):
            calls.fit(x, labels)
