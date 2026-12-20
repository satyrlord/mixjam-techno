"""Exercise the workspace skill in a separate repository with synthetic Cargo files."""

import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest


HELPER = Path(".github/skills/clean-workspace/scripts/target.py")
ROOT = Path(__file__).resolve().parents[2]


class TargetCacheTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory(prefix="mixjam-target-test-")
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        subprocess.run(["git", "init", "-q"], cwd=self.root, check=True)
        (self.root / ".gitignore").write_text("/target/\n", encoding="utf-8")
        (self.root / HELPER).parent.mkdir(parents=True)
        shutil.copyfile(ROOT / HELPER, self.root / HELPER)
        self.cache = self.root / "target/debug/incremental"
        self.session = self.cache / "mixjam_ui-123456789abcd" / "s-one-two-three"
        self.session.mkdir(parents=True)
        self.lock = self.cache.parent / ".cargo-lock"
        self.lock.touch()
        self.item = self.session / "query-cache.bin"
        self.item.write_bytes(b"cache")
        self.keep = []
        for name in ("debug/deps/metadata.rmeta", "debug/examples/example.exe",
                     "release/mixjam-techno.exe", "llvm-cov-target/debug/incremental/data"):
            path = self.root / "target" / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(b"keep")
            self.keep.append(path)
        os.link(self.keep[0], self.session / "metadata.rmeta")

    def invoke(self, *args, cwd=None):
        return subprocess.run(
            [sys.executable, "-I", "-B", str(HELPER), *args],
            cwd=cwd or self.root, capture_output=True, text=True,
            env=dict(os.environ, CARGO_TARGET_DIR=str(self.keep[-1].parent)),
        )

    @unittest.skipUnless(os.name == "nt", "Windows short paths")
    def test_audit_and_clear_from_short_project_path(self):
        import ctypes

        short = ctypes.create_unicode_buffer(32768)
        length = ctypes.windll.kernel32.GetShortPathNameW(str(self.root), short, len(short))
        self.assertTrue(0 < length < len(short))
        if Path(short.value) == self.root.resolve():
            self.skipTest("This volume does not provide a short path.")
        result = self.invoke(cwd=short.value)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertTrue(self.item.exists())
        result = self.invoke("--clear-incremental", cwd=short.value)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(list(self.cache.iterdir()), [])

    def test_audit_counts_hard_links_without_removing_anything(self):
        result = self.invoke()
        self.assertEqual(result.returncode, 0, result.stderr)
        rows = {r["path"]: r for r in map(json.loads, result.stdout.splitlines())}
        self.assertEqual(rows["target"]["unique_bytes"], 21)
        self.assertEqual(rows["target"]["logical_bytes"], 25)
        self.assertEqual(rows["target/debug/incremental"]["exclusive_bytes"], 5)
        self.assertEqual(self.item.read_bytes(), b"cache")
        self.assertNotEqual(self.invoke("--clear").returncode, 0)
        self.assertTrue(self.item.exists())

    @unittest.skipUnless(os.name == "nt", "Windows Cargo lock")
    def test_clear_preserves_every_other_directory(self):
        result = self.invoke("--clear-incremental")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(json.loads(result.stdout)["exclusive_bytes"], 5)
        self.assertEqual(list(self.cache.iterdir()), [])
        for path in self.keep:
            self.assertEqual(path.read_bytes(), b"keep")

    @unittest.skipUnless(os.name == "nt", "Windows Cargo lock")
    def test_refuses_unknown_files_and_tracked_files(self):
        extra = self.session / "draft.bin"
        extra.touch()
        result = self.invoke("--clear-incremental")
        self.assertIn("Unexpected cache entry", result.stderr)
        self.assertTrue(self.item.exists())
        extra.unlink()
        subprocess.run(["git", "add", "-f", str(self.item)], cwd=self.root, check=True)
        result = self.invoke("--clear-incremental")
        self.assertIn("tracked files", result.stderr)
        self.assertTrue(self.item.exists())

    @unittest.skipUnless(os.name == "nt", "Windows Cargo lock")
    def test_refuses_locked_build_directory(self):
        import msvcrt

        with self.lock.open("r+b") as handle:
            msvcrt.locking(handle.fileno(), msvcrt.LK_NBLCK, 1)
            result = self.invoke("--clear-incremental")
        self.assertNotEqual(result.returncode, 0)
        self.assertTrue(self.item.exists())

    @unittest.skipUnless(os.name == "nt", "Windows junction")
    def test_refuses_a_junction_to_another_directory(self):
        junction = self.cache / "second-123456789abcd"
        subprocess.run(
            ["pwsh", "-NoProfile", "-NonInteractive", "-Command",
             "New-Item -ItemType Junction -Path $env:LINK_PATH -Target $env:LINK_TARGET "
             "-ErrorAction Stop | Out-Null"],
            env=dict(os.environ, LINK_PATH=str(junction), LINK_TARGET=str(self.keep[0].parent)),
            check=True,
        )
        for args in ([], ["--clear-incremental"]):
            result = self.invoke(*args)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("reparse point", result.stderr)
            self.assertTrue(self.item.exists())
            self.assertEqual(self.keep[0].read_bytes(), b"keep")
