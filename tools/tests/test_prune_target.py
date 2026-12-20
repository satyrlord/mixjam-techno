"""Verify that tools/runtime/prune-target.ps1 prunes stale workspace artifacts only."""
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import time
import unittest


ROOT = Path(__file__).resolve().parents[2]
PRUNE_SCRIPT = ROOT / "tools" / "runtime" / "prune-target.ps1"


def _find_powershell() -> str:
    for candidate in ("pwsh", "powershell"):
        found = shutil.which(candidate)
        if found:
            return found
    raise RuntimeError("PowerShell executable not found on PATH.")


def _set_mtime(path: Path, epoch_seconds: float) -> None:
    os.utime(path, (epoch_seconds, epoch_seconds))


def _write_sized(path: Path, size: int, mtime: float) -> Path:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(b"x" * size)
    _set_mtime(path, mtime)
    return path


class PruneTargetTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.shell = _find_powershell()

    def _run_prune(self, target_dir: Path, *extra_args: str) -> subprocess.CompletedProcess:
        cmd = [
            self.shell,
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
            str(PRUNE_SCRIPT),
            "-TargetDir",
            str(target_dir),
            "-IgnoreActiveBuilds",
            *extra_args,
        ]
        return subprocess.run(cmd, capture_output=True, text=True, check=True)

    def test_workspace_version_change_bypasses_the_daily_throttle(self) -> None:
        with tempfile.TemporaryDirectory(prefix="prune-version-") as folder:
            target = Path(folder) / "target"
            target.mkdir()
            manifest = target.parent / "Cargo.toml"
            args = ("-WorkspaceRoot", folder)
            manifest.write_text('[workspace.package]\nversion = "1.222.0"\n')
            self._run_prune(target, *args)
            stale = _write_sized(target / "debug/deps/mixjam_ui-0123456789abcdef.pdb",
                                 128, time.time() - 48 * 3600)
            self._run_prune(target, *args)
            self.assertTrue(stale.exists())
            manifest.write_text('[workspace.package]\nversion = "1.222.1"\n')
            self._run_prune(target, *args)
            self.assertFalse(stale.exists())

    def test_prunes_only_stale_workspace_artifacts(self) -> None:
        now = time.time()
        old = now - 3 * 3600
        fresh = now - 60
        release_time = now - 30 * 60
        old_release = release_time - 3600

        with tempfile.TemporaryDirectory(prefix="prune-target-") as folder:
            target = Path(folder) / "target"

            # Incremental: one stale, one fresh, one old parent with fresh child session.
            inc_old = _write_sized(target / "debug/incremental/mixjam_techno-old01/s-1/dep.bin", 128, old)
            _set_mtime(target / "debug/incremental/mixjam_techno-old01/s-1", old)
            _set_mtime(target / "debug/incremental/mixjam_techno-old01", old)

            inc_fresh = _write_sized(target / "debug/incremental/mixjam_techno-new01/s-1/dep.bin", 128, fresh)

            inc_nested_fresh = _write_sized(target / "debug/incremental/mixjam_ui-act01/s-live/dep.bin", 128, fresh)
            _set_mtime(target / "debug/incremental/mixjam_ui-act01/s-live", fresh)
            _set_mtime(target / "debug/incremental/mixjam_ui-act01", old)

            # Debug deps: old workspace (prune), fresh workspace (keep), old third-party (keep).
            dep_old_ws = _write_sized(target / "debug/deps/mixjam_techno-0123456789abcdef.pdb", 256, old)
            dep_old_ui = _write_sized(target / "debug/deps/libmixjam_ui-fedcba9876543210.rlib", 256, old)
            dep_fresh_ws = _write_sized(target / "debug/deps/libmixjam_techno-1111222233334444.rlib", 256, fresh)
            dep_old_third_party = _write_sized(target / "debug/deps/libwindows-aaaaaaaaaaaaaaaa.rlib", 256, old)

            # Debug build: old workspace (prune), fresh workspace (keep), old third-party (keep).
            bld_old_nested = _write_sized(target / "debug/build/mixjam-techno/0d0106ddb3ac3d66/out/a.pdb", 128, old)
            _set_mtime(target / "debug/build/mixjam-techno/0d0106ddb3ac3d66/out", old)
            _set_mtime(target / "debug/build/mixjam-techno/0d0106ddb3ac3d66", old)
            bld_fresh_nested = _write_sized(target / "debug/build/mixjam-techno/ffffffffffffffff/out/b.pdb", 128, fresh)
            bld_old_flat = _write_sized(target / "debug/build/mixjam-ui-0123456789abcdef/out/icon.lib", 128, old)
            _set_mtime(target / "debug/build/mixjam-ui-0123456789abcdef/out", old)
            _set_mtime(target / "debug/build/mixjam-ui-0123456789abcdef", old)
            bld_old_third_party = _write_sized(target / "debug/build/ring-1234567890abcdef/out/ring.lib", 128, old)
            _set_mtime(target / "debug/build/ring-1234567890abcdef/out", old)
            _set_mtime(target / "debug/build/ring-1234567890abcdef", old)

            # Debug examples: old hashed (prune), unhashed (keep), fresh hashed (keep).
            ex_old_hashed = _write_sized(target / "debug/examples/export_catalog-0123456789abcdef.pdb", 128, old)
            ex_unhashed = _write_sized(target / "debug/examples/export_catalog.exe", 128, old)
            ex_fresh_hashed = _write_sized(target / "debug/examples/export_catalog-fedcba9876543210.pdb", 128, fresh)

            # Release: exe + matching deps (keep), older workspace deps/build (prune), old third-party (keep).
            rel_exe = _write_sized(target / "release/mixjam-techno.exe", 512, release_time)
            rel_cur_dep = _write_sized(target / "release/deps/libmixjam_techno-2222333344445555.rlib", 256, release_time - 60)
            rel_old_dep = _write_sized(target / "release/deps/libmixjam_techno-0000111122223333.rlib", 256, old_release)
            rel_old_third_party = _write_sized(target / "release/deps/libeframe-9999888877776666.rlib", 256, old_release)
            rel_old_bld = _write_sized(target / "release/build/mixjam-ui-0000111122223333/out/icon.lib", 128, old_release)
            _set_mtime(target / "release/build/mixjam-ui-0000111122223333/out", old_release)
            _set_mtime(target / "release/build/mixjam-ui-0000111122223333", old_release)

            # Dry run reports without deleting.
            dry = self._run_prune(target, "-DebugMaxAgeMinutes", "60", "-WhatIf")
            self.assertIn("Would prune", dry.stdout)
            self.assertTrue(dep_old_ws.exists())

            # Real prune with 60-minute debug cutoff.
            self._run_prune(target, "-DebugMaxAgeMinutes", "60", "-Force")

            # Stale workspace entries removed.
            for removed in (
                inc_old.parents[1],
                dep_old_ws,
                dep_old_ui,
                bld_old_nested.parents[1],
                bld_old_flat.parents[1],
                ex_old_hashed,
                rel_old_dep,
                rel_old_bld.parents[1],
            ):
                self.assertFalse(removed.exists(), f"Expected stale entry removed: {removed}")

            # Current workspace, third-party deps, unhashed examples, and release exe preserved.
            for kept in (
                inc_fresh,
                inc_nested_fresh,
                dep_fresh_ws,
                dep_old_third_party,
                bld_fresh_nested,
                bld_old_third_party,
                ex_unhashed,
                ex_fresh_hashed,
                rel_exe,
                rel_cur_dep,
                rel_old_third_party,
            ):
                self.assertTrue(kept.exists(), f"Expected entry preserved: {kept}")

            # 24-hour throttle skips unforced rerun until forced.
            later_stale = _write_sized(target / "debug/deps/mixjam_techno-abababababababab.pdb", 128, old)
            self._run_prune(target, "-DebugMaxAgeMinutes", "60")
            self.assertTrue(later_stale.exists(), "24-hour throttle should skip unforced run")
            self._run_prune(target, "-DebugMaxAgeMinutes", "60", "-Force")
            self.assertFalse(later_stale.exists(), "-Force should bypass 24-hour throttle")

    def test_preserves_deep_in_place_writes_active_release_chain_and_honors_cargo_target_dir(self) -> None:
        now = time.time()
        very_old = now - 5 * 3600
        active_build_script = now - 4 * 3600
        old = now - 3 * 3600
        active_backend_rel = now - 2 * 3600
        within_cutoff = now - 30 * 60
        fresh = now - 60
        relinked_exe_time = now - 5 * 60

        with tempfile.TemporaryDirectory(prefix="prune-target-deep-") as folder:
            target = Path(folder) / "custom-target"

            # Depth-2 file modified in place while intermediate and top directories stay old.
            inc_deep = _write_sized(target / "debug/incremental/mixjam_ui-deep01/s-live/dep.bin", 128, fresh)
            _set_mtime(target / "debug/incremental/mixjam_ui-deep01/s-live", old)
            _set_mtime(target / "debug/incremental/mixjam_ui-deep01", old)

            bld_deep = _write_sized(
                target / "debug/build/mixjam-techno/0123456789abcdef/out/generated.rs", 128, fresh
            )
            _set_mtime(target / "debug/build/mixjam-techno/0123456789abcdef/out", old)
            _set_mtime(target / "debug/build/mixjam-techno/0123456789abcdef", old)

            # Workspace member legacy-format: stale hash removed, fresh hash kept.
            leg_old = _write_sized(target / "debug/deps/liblegacy_format-0123456789abcdef.rlib", 128, old)
            leg_fresh = _write_sized(target / "debug/deps/liblegacy_format-fedcba9876543210.rlib", 128, fresh)

            # Release relink: exe is 5m old, ui dep is 30m old (within 60m cutoff),
            # backend rlib is 2h old (matches top-level release/libmixjam_techno.rlib),
            # and active ui build-script out dir is 4h old (referenced by newest fingerprint).
            _write_sized(target / "release/mixjam-techno.exe", 512, relinked_exe_time)
            _write_sized(target / "release/libmixjam_techno.rlib", 256, active_backend_rel)
            rel_ui_within_cutoff = _write_sized(
                target / "release/deps/libmixjam_ui-aaaa111122223333.rlib", 256, within_cutoff
            )
            rel_backend_active = _write_sized(
                target / "release/deps/libmixjam_techno-bbbb111122223333.rlib", 256, active_backend_rel
            )
            rel_backend_superseded = _write_sized(
                target / "release/deps/libmixjam_techno-9999000011112222.rlib", 256, very_old
            )

            _write_sized(
                target / "release/.fingerprint/mixjam-ui-cccc111122223333/run-build-script-build-script-build",
                32,
                active_build_script,
            )
            _set_mtime(target / "release/.fingerprint/mixjam-ui-cccc111122223333", active_build_script)
            rel_bld_active = _write_sized(
                target / "release/build/mixjam-ui-cccc111122223333/out/icon.lib", 128, active_build_script
            )
            _set_mtime(target / "release/build/mixjam-ui-cccc111122223333/out", active_build_script)
            _set_mtime(target / "release/build/mixjam-ui-cccc111122223333", active_build_script)

            _write_sized(
                target / "release/.fingerprint/mixjam-ui-dddd000000000000/run-build-script-build-script-build",
                32,
                very_old,
            )
            _set_mtime(target / "release/.fingerprint/mixjam-ui-dddd000000000000", very_old)
            rel_bld_superseded = _write_sized(
                target / "release/build/mixjam-ui-dddd000000000000/out/icon.lib", 128, very_old
            )
            _set_mtime(target / "release/build/mixjam-ui-dddd000000000000/out", very_old)
            _set_mtime(target / "release/build/mixjam-ui-dddd000000000000", very_old)

            env = os.environ.copy()
            env["CARGO_TARGET_DIR"] = str(target)
            cmd = [
                self.shell,
                "-NoProfile",
                "-ExecutionPolicy",
                "Bypass",
                "-File",
                str(PRUNE_SCRIPT),
                "-WorkspaceRoot",
                str(folder),
                "-IgnoreActiveBuilds",
                "-DebugMaxAgeMinutes",
                "60",
                "-Force",
            ]
            subprocess.run(cmd, capture_output=True, text=True, check=True, env=env)

            self.assertFalse(leg_old.exists(), "Stale legacy_format dep should be pruned via CARGO_TARGET_DIR")
            self.assertFalse(rel_backend_superseded.exists(), "Superseded release backend dep should be pruned")
            self.assertFalse(rel_bld_superseded.parents[1].exists(), "Superseded release build output should be pruned")

            for kept in (
                inc_deep,
                bld_deep,
                leg_fresh,
                rel_ui_within_cutoff,
                rel_backend_active,
                rel_bld_active,
            ):
                self.assertTrue(kept.exists(), f"Expected active entry preserved: {kept}")


if __name__ == "__main__":
    unittest.main()
