"""Verify that run.ps1 builds an absent or outdated release executable only."""
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest


ROOT = Path(__file__).resolve().parents[2]


@unittest.skipUnless(os.name == "nt", "The launcher is for Windows only.")
class LauncherTests(unittest.TestCase):
    def setUp(self) -> None:
        # The launcher starts through Windows PowerShell, so test that shell.
        self.shell = shutil.which("powershell") or shutil.which("pwsh")
        self.assertIsNotNone(self.shell, "PowerShell is not on PATH.")
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        shutil.copy(ROOT / "run.ps1", self.root)
        self.executable = self.root / "target" / "release" / "mixjam-techno.exe"
        self.executable.parent.mkdir(parents=True)
        # cmd.exe has version data, and exits with 0 when its input is empty.
        self.stand_in = Path(os.environ["SystemRoot"], "System32", "cmd.exe")
        shutil.copyfile(self.stand_in, self.executable)
        self.version = subprocess.check_output(
            [self.shell, "-NoProfile", "-Command",
             f"(Get-Item -LiteralPath '{self.executable}').VersionInfo.ProductVersion"],
            text=True,
        ).strip()
        cargo = self.root / "local-data" / "toolchain" / "cargo" / "bin" / "cargo.exe"
        cargo.parent.mkdir(parents=True)
        cargo.touch()
        self.runtime = self.root / "tools" / "runtime"
        self.runtime.mkdir(parents=True)
        (self.runtime / "local-data-root.ps1").write_text(
            f"'{self.root / 'local-data'}'\n", encoding="utf-8-sig"
        )

    def launch(self, version: str, *arguments: str, build_exit: int = 0):
        (self.root / "Cargo.toml").write_text(
            f'# Comment.\n[workspace.package]\nversion = "{version}"\n\n'
            '[dependencies.other]\nversion = "0.0.1"\n',
            encoding="utf-8",
        )
        (self.runtime / "cargo.ps1").write_text(
            "param([string[]]$CargoArguments)\n"
            "Set-Content -LiteralPath (Join-Path $PSScriptRoot 'built') -Value $CargoArguments\n"
            f"Copy-Item -LiteralPath '{self.stand_in}' -Destination '{self.executable}'\n"
            f"exit {build_exit}\n",
            encoding="utf-8-sig",
        )
        result = subprocess.run(
            [self.shell, "-NoProfile", "-ExecutionPolicy", "Bypass",
             "-File", str(self.root / "run.ps1"), *arguments],
            stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=60,
        )
        return result, (self.runtime / "built").exists()

    def test_current_executable_starts_without_a_build(self) -> None:
        result, built = self.launch(self.version)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertFalse(built)

    def test_outdated_executable_is_built(self) -> None:
        result, built = self.launch("999.0.0")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertTrue(built)
        self.assertIn("Building version 999.0.0", result.stdout)

    def test_absent_executable_is_built(self) -> None:
        self.executable.unlink()
        result, built = self.launch(self.version)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertTrue(built)

    def test_failed_automatic_build_starts_the_old_executable(self) -> None:
        result, built = self.launch("999.0.0", build_exit=1)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertTrue(built)
        self.assertIn("starts instead", result.stdout + result.stderr)

    def test_failed_requested_build_is_an_error(self) -> None:
        result, built = self.launch(self.version, "-Build", build_exit=1)
        self.assertNotEqual(result.returncode, 0)
        self.assertTrue(built)


if __name__ == "__main__":
    unittest.main()
