"""Unit tests for tools/runtime/release_version.py."""
from pathlib import Path
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools" / "runtime"))
import release_version as rv  # noqa: E402


class ReleaseVersionTests(unittest.TestCase):
    def test_first_release_uses_cargo_toml_baseline(self) -> None:
        self.assertEqual(rv.next_version((1, 222, 0), []), (1, 222, 0))

    def test_auto_increments_above_highest_semver_release(self) -> None:
        tags = ["v1.9.0", "v1.10.0", "v1.222.0", "not-a-tag"]
        self.assertEqual(rv.next_version((1, 222, 0), tags, bump="minor"), (1, 223, 0))
        self.assertEqual(rv.next_version((1, 222, 0), tags, bump="patch"), (1, 222, 1))
        self.assertEqual(rv.next_version((1, 222, 0), tags, bump="major"), (2, 0, 0))

    def test_manual_cargo_jump_overrides_older_releases(self) -> None:
        self.assertEqual(rv.next_version((2, 0, 0), ["v1.225.0"]), (2, 0, 0))

    def test_explicit_version_override(self) -> None:
        self.assertEqual(rv.next_version((1, 222, 0), ["v1.225.0"], explicit="v1.300.2"), (1, 300, 2))
        with self.assertRaises(ValueError):
            rv.next_version((1, 222, 0), [], explicit="bad")

    def test_explicit_version_cannot_replace_or_downgrade_a_release(self) -> None:
        for version in ("v1.225.0", "1.224.9"):
            with self.subTest(version=version), self.assertRaises(ValueError):
                rv.next_version((1, 222, 0), ["v1.225.0"], explicit=version)

    def test_invalid_tag_data_does_not_reset_the_version(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "Cargo.toml").write_text('[workspace.package]\nversion = "1.222.0"\n')
            tags = root / "tags.json"
            args = ["next", "--root", tmp, "--tags-json", str(tags)]
            with self.assertRaises(FileNotFoundError):
                rv.main(args)
            for body in ('{"message":"Service unavailable"}', '[null]'):
                tags.write_text(body)
                with self.subTest(body=body), self.assertRaises(ValueError):
                    rv.main(args)

    def test_apply_version_updates_manifest_and_workspace_lock_only(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "Cargo.toml").write_text(
                '[workspace.package]\nversion = "1.222.0"\nedition = "2024"\n',
                encoding="utf-8",
            )
            (root / "Cargo.lock").write_text(
                '[[package]]\nname = "mixjam-techno"\nversion = "1.222.0"\n\n'
                '[[package]]\nname = "mixjam-ui"\nversion = "1.222.0"\n\n'
                '[[package]]\nname = "serde"\nversion = "1.0.229"\n',
                encoding="utf-8",
            )
            rv.apply_version(root, (1, 223, 0))
            self.assertIn('version = "1.223.0"', (root / "Cargo.toml").read_text(encoding="utf-8"))
            lock = (root / "Cargo.lock").read_text(encoding="utf-8")
            self.assertEqual(lock.count('version = "1.223.0"'), 2)
            self.assertIn('name = "serde"\nversion = "1.0.229"', lock)

    def test_incomplete_lock_does_not_leave_manifest_at_a_new_version(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            manifest = root / "Cargo.toml"
            original = b'[workspace.package]\r\nversion = "1.222.0"\r\n'
            manifest.write_bytes(original)
            (root / "Cargo.lock").write_text(
                '[[package]]\nname = "mixjam-techno"\nversion = "1.222.0"\n'
            )
            with self.assertRaises(ValueError):
                rv.apply_version(root, (1, 223, 0))
            self.assertEqual(manifest.read_bytes(), original)

    def test_visualizer_content_sha256_is_deterministic_and_sensitive_to_edits(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp)
            (folder / "b.png").write_bytes(b"bbb")
            (folder / "a.png").write_bytes(b"aaa")
            (folder / "readme.md").write_text("ignored", encoding="utf-8")
            first = rv.visualizer_content_sha256(folder)
            (folder / "readme.md").write_text("changed", encoding="utf-8")
            self.assertEqual(rv.visualizer_content_sha256(folder), first)
            (folder / "a.png").write_bytes(b"aaa2")
            self.assertNotEqual(rv.visualizer_content_sha256(folder), first)


if __name__ == "__main__":
    unittest.main()
