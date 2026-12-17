"""Shared numeric probes and training isolation for the stereo background features."""
import unittest

import numpy as np

import ambience
from train_director import ASSETS


class AmbienceTests(unittest.TestCase):
    def test_spectrum_matches_native_and_is_channel_symmetric(self):
        raw = np.fromfile(ASSETS / "director.bin", dtype="<f4")
        center, scale = np.split(raw[3954:3978], 2)
        for rate, expected in [(44100, (80.082, 9.71381, .059515)),
                               (48000, (60.143, 9.83056, .087862))]:
            i = np.arange(4*rate, dtype=np.int64)
            a = ((i*1664525 + 1013904223) & 65535) / 65536 - .5
            b = ((i*22695477 + 1) & 65535) / 65536 - .5
            x = np.column_stack([a, b]) * (.2 + .8*i[:, None]/(4*rate))
            values, rise, initial = ambience.describe(x.astype("f4"), rate)
            distance = np.mean(((values-center)/scale)**2)
            np.testing.assert_allclose([distance, rise, initial], expected, atol=.0005)
            swapped = ambience.describe(x[:, ::-1].astype("f4"), rate)
            np.testing.assert_allclose(values, swapped[0])

    def test_missing_stereo_or_partial_excerpt_supplies_no_profile(self):
        x = np.ones((192000, 2))
        self.assertIsNone(ambience.describe(x, 48000))
        x[:, 1] = -1
        self.assertIsNone(ambience.describe(x, 48000))
        x[:, 1] = 0
        self.assertIsNone(ambience.describe(x[:-1], 48000))
        x[200, 1] = np.nan
        self.assertIsNone(ambience.describe(x, 48000))

    def test_robust_profile_rejects_bad_data_and_limits_outlier_influence(self):
        x = np.repeat(np.arange(5.)[:, None], ambience.FEATURES, axis=1)
        x[-1] = 10000
        center, scale = ambience.fit(x)
        np.testing.assert_array_equal(center, x[2])
        np.testing.assert_array_equal(scale, x[1])
        self.assertGreater(ambience.support((center, scale), x[1:3]), .85)
        self.assertLess(ambience.support((center, scale), x[3:]), .01)
        for invalid in [np.ones_like(x), x[:1], x[:, :-1], np.full_like(x, np.nan)]:
            with self.assertRaises(ValueError):
                ambience.fit(invalid)

    def test_no_test_feedback_or_conflicting_label_in_profile(self):
        data = dict(group=np.array(list("abcc")), split=np.array(["test", "feedback", "train", "train"]),
                    y=np.array(["nature", "nature", "nature", "water"]))
        for key in "abcd":
            with self.assertRaisesRegex(ValueError, "training split"):
                list(ambience.excerpts(data, [dict(label="nature", key=key)]))
