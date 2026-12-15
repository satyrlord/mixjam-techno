"""Run with python -m unittest discover -s tools/visualizer."""
import unittest

import numpy as np

from collect_audio import features
from train_director import ASSETS, HERE, TAGS, fit_encoder, fit_policy, grid, scene_vector


class TrainingTests(unittest.TestCase):
    def test_silence_short_audio_and_the_native_reference_tone(self):
        self.assertIsNone(features(np.zeros(1024), 48000))
        self.assertIsNone(features(np.ones(1023), 48000))
        signal = np.sin(np.arange(192000) * (2*np.pi*375/48000))
        x = features(signal, 48000)
        self.assertEqual(len(x), 64)
        self.assertEqual(x.argmax(), 10)
        np.testing.assert_allclose(x[9:12], [.924901, 1, .924901], atol=.0001)

    def test_no_shared_recording_between_training_and_evaluation(self):
        data = {"group": np.array(["same", "same"]), "split": np.array(["train", "test"])}
        with self.assertRaisesRegex(ValueError, "both sides"):
            fit_encoder(data)

    def test_packaged_action_weights_and_tag_order(self):
        raw = np.fromfile(ASSETS / "director.bin", dtype="<f4")
        self.assertEqual(raw.size, 4531)
        self.assertTrue(np.isfinite(raw).all())
        policy, travel = fit_policy(HERE / "direction.csv", None)
        np.testing.assert_array_equal(raw[-525:], travel.astype("<f4").ravel())
        packaged = raw[3316:4006].reshape(23, 30)
        np.testing.assert_array_equal(packaged[:, 9:], policy[:, 9:].astype("<f4"))
        for i, tag in enumerate(TAGS):
            self.assertEqual(np.argmax(packaged[:18, 9+i]), i, tag)
        # A forest stream and a citadel both have the nature tag.
        heard = packaged[:, 27]
        self.assertGreater(heard @ scene_vector("realm-forest-creek"),
                           heard @ scene_vector("realm-citadel"))

    def test_travel_speed_and_holds_follow_energy_and_tempo(self):
        _, travel = fit_policy(HERE / "direction.csv", None)
        points = np.linspace(0, 1, 21)
        scores = np.array([[travel @ grid(e, t, 5) for t in points] for e in points])
        for axis in (0, 1):
            self.assertTrue((np.diff(scores[:, :, -1], axis=axis) >= 0).all())
        self.assertTrue((scores[:, :, -1] >= .65).all())
        self.assertTrue((scores[:, :, -1] <= 1.35).all())
        self.assertEqual(set(np.argmax(scores[:, :, :17], axis=2).ravel()), set(range(17)))
        self.assertEqual(set(np.argmax(scores[:, :, 17:20], axis=2).ravel()), {0, 1, 2})


if __name__ == "__main__":
    unittest.main()
