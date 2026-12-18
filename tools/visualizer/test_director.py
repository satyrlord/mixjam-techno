"""Run with python -m unittest discover -s tools/visualizer."""
import json
from pathlib import Path
import tempfile
import unittest
import wave

import numpy as np

from collect_audio import features
from train_director import (ASSETS, HERE, TAGS, ROLES, add_corrections, fit_encoder,
                            fit_field_recordings, fit_policy, fit_roles, grid, predict,
                            refine_events, scene_vector)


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
        for pair in [('train', 'test'), ('feedback', 'test'), ('feedback', 'train')]:
            data = {"group": np.array(["same", "same"]), "split": np.array(pair)}
            with self.assertRaisesRegex(ValueError, "both sides"):
                fit_encoder(data)

    def test_field_and_role_training_reject_test_sources(self):
        data = dict(group=np.array(['a']), split=np.array(['test']), y=np.array(['music']))
        with self.assertRaisesRegex(ValueError, 'training sources'):
            fit_field_recordings(data, [dict(key='a', split='train')])
        with self.assertRaisesRegex(ValueError, 'training music'):
            fit_roles(data, dict(zip('abcde', ROLES)))

    def test_role_fit_gives_each_source_equal_influence(self):
        x = np.eye(5, 64)
        roles = dict(zip('abcde', ROLES))
        def fit(indices):
            data = dict(group=np.array(list(roles))[indices], split=np.repeat('train', len(indices)),
                        y=np.repeat('music', len(indices)), x=x[indices])
            return fit_roles(data, roles)
        matrix, bias = fit([0,1,2,3,4])
        repeated, offset = fit([0,1,2,3,4,0,0,0,0])
        np.testing.assert_allclose(matrix, repeated, atol=1e-10)
        np.testing.assert_allclose(bias, offset, atol=1e-10)
        np.testing.assert_array_equal((x @ matrix.T + bias).argmax(1), np.arange(5))

    def test_feedback_updates_the_event_output_only(self):
        x = np.eye(2)
        model = (np.eye(2), np.zeros(2), np.zeros((4, 2)), np.zeros(4))
        revised = refine_events(model, x, ['music', 'nature'])
        for old, new in zip(model[:2], revised[:2]):
            np.testing.assert_array_equal(old, new)
        self.assertEqual(predict(revised, x).argmax(axis=1).tolist(), [3, 0])

    def test_direct_corrections_require_the_requested_audio_and_training_role(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "clip.wav"
            with wave.open(str(path), "wb") as file:
                file.setparams((1, 2, 44100, 0, "NONE", "not compressed"))
                file.writeframes(bytes(2048))
            manifest = path.with_suffix(".json")
            for extra, message in [({"sha256": "wrong"}, "hash"), ({"feedback": True}, "feedback")]:
                row = {"wav": str(path), "label": "music", **extra}
                manifest.write_text(json.dumps([row]), encoding="utf-8")
                with self.assertRaisesRegex(ValueError, message):
                    add_corrections({"group": []}, manifest)
            base = dict(
                x=np.eye(4, 64, dtype="f4"),
                y=np.array(["music", "music", "music", "music"]),
                group=np.array(["a", "b", "c", "d"]),
                split=np.array(["train", "train", "train", "train"]),
            )
            manifest.write_text("[]", encoding="utf-8")
            self.assertEqual(set(add_corrections(base, manifest)["group"]), {"a", "b", "c", "d"})
            tone = (np.sin(np.arange(44100) * (2 * np.pi * 440 / 44100)) * 20000).astype("<i2")
            with wave.open(str(path), "wb") as file:
                file.setparams((1, 2, 44100, 0, "NONE", "not compressed"))
                file.writeframes(tone.tobytes())
            manifest.write_text(json.dumps([{"wav": str(path), "label": "music"}]), encoding="utf-8")
            expanded = add_corrections(base, manifest)
            keys = list(dict.fromkeys(expanded["group"]))
            self.assertEqual(len(keys), 5)
            fit_roles(expanded, dict(zip(keys, ROLES)))
            prefs = Path(folder) / "preferences.json"
            prefs.write_text(
                json.dumps([{"winner": "aurora", "loser": "old-town", "mood": [0.4, 0.5]}]),
                encoding="utf-8-sig",
            )
            fit_policy(HERE / "direction.csv", prefs)

    def test_packaged_action_weights_and_tag_order(self):
        raw = np.fromfile(ASSETS / "director.bin", dtype="<f4")
        self.assertEqual(raw.size, 5354)
        self.assertTrue(np.isfinite(raw).all())
        self.assertTrue((raw[3745:3849] > 0).all())
        policy, travel = fit_policy(HERE / "direction.csv", None)
        np.testing.assert_array_equal(raw[-525:], travel.astype("<f4").ravel())
        self.assertTrue((raw[3966:3978] > 0).all())
        packaged = raw[3978:-525].reshape(23, 37)
        np.testing.assert_array_equal(packaged[:, 9:], policy[:, 9:].astype("<f4"))
        np.testing.assert_allclose(packaged[:, 30:35].mean(axis=1), 0, atol=1e-7)
        self.assertGreater(packaged[20, 35], packaged[18, 35])
        self.assertGreater(packaged[18, 36], packaged[20, 36])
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
