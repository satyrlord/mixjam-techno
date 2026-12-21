"""Exercise the release workflow offline in a private checkout."""
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import textwrap
import unittest


ROOT = Path(__file__).resolve().parents[2]
WORKFLOW = (ROOT / ".github/workflows/release.yml").read_text(encoding="utf-8")


def script(step):
    body = WORKFLOW.split("      - name: " + step, 1)[1].split("\n      - name:", 1)[0]
    return textwrap.dedent(body.split("run: |\n", 1)[1])


class ReleaseWorkflowTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        helper = Path("tools/runtime/release_version.py")
        (self.root / helper).parent.mkdir(parents=True)
        for path in (helper, "Cargo.toml", "Cargo.lock"):
            shutil.copyfile(ROOT / path, self.root / path)

    def run_step(self, code, **environment):
        return subprocess.run(
            ["pwsh", "-NoProfile", "-NonInteractive", "-Command", code],
            cwd=self.root, capture_output=True, text=True, timeout=30,
            env=dict(os.environ, GITHUB_REPO="owner/project", GH_TOKEN="",
                     BUMP_KIND="minor", RUNNER_TEMP=str(self.root),
                     GITHUB_OUTPUT=str(self.root / "output"), **environment),
        )

    def version_step(self, response, git_output="", explicit=""):
        return self.run_step(
            "function Invoke-RestMethod($Uri, $Headers) {\n" + response + "\n}\n"
            "function git { " + git_output + " }\n"
            + script("Compute and apply next release version"), EXPLICIT_VER=explicit,
        )

    def test_selects_highest_published_version_across_pages(self):
        result = self.version_step("""
            if ($Uri -match '&page=2$') {
                return ,@(@{ tag_name = 'v9.10.0' }, @{ tag_name = 'v12.0.0'; draft = $true })
            }
            return ,(@(@{ tag_name = 'v9.9.0' }) * 99 + @{ tag_name = 'v11.0.0'; prerelease = $true })
        """)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("tag=v9.11.0", (self.root / "output").read_text())

    def test_api_error_cannot_publish_the_baseline(self):
        result = self.version_step("throw 'API unavailable'")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("API unavailable", result.stderr)
        self.assertFalse((self.root / "output").exists())

    def test_release_cannot_retarget_an_existing_tag(self):
        result = self.version_step("return ,@()", "'abc refs/tags/v9.11.0'", "9.11.0")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("already in use", result.stderr)
        self.assertFalse((self.root / "output").exists())
        self.assertIn("target_commitish: ${{ steps.revision.outputs.sha }}", WORKFLOW)

    def test_auto_bump_skips_unpublished_tag_and_draft(self):
        result = self.version_step(
            "return ,@(@{ tag_name = 'v9.10.0' }, @{ tag_name = 'v9.12.0'; draft = $true })",
            "'abc refs/tags/v9.11.0'",
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("tag=v9.13.0", (self.root / "output").read_text())

    def git(self, *args):
        return subprocess.run(
            ["git", *args], cwd=self.root, check=True, capture_output=True,
            text=True, timeout=15,
        ).stdout.strip()

    def prepare_origin(self):
        self.git("init", "-b", "main")
        self.git("config", "user.name", "Test")
        self.git("config", "user.email", "test@example.invalid")
        self.git("config", "commit.gpgsign", "false")
        self.git("add", "Cargo.toml", "Cargo.lock")
        self.git("commit", "-m", "Source")
        self.git("init", "--bare", "-b", "main", "origin.git")
        self.git("remote", "add", "origin", str(self.root / "origin.git"))
        self.git("push", "origin", "main")
        return self.git("rev-parse", "HEAD")

    def publish_revision(self, source, tag, event="push"):
        return self.run_step(
            script("Commit and tag"), GITHUB_SHA=source, RELEASE_TAG=tag,
            GITHUB_EVENT_NAME=event, GITHUB_RUN_ATTEMPT="1",
        )

    def remote(self, *args):
        return self.git("--git-dir=origin.git", *args)

    def test_release_commits_only_the_version_files_and_tags_that_commit(self):
        source = self.prepare_origin()
        version = self.version_step("return ,@(@{ tag_name = 'v9.10.0' })")
        self.assertEqual(version.returncode, 0, version.stderr)
        self.git("add", "output")
        result = self.publish_revision(source, "v9.11.0")
        self.assertEqual(result.returncode, 0, result.stderr)
        revision = self.remote("rev-parse", "main")
        self.assertEqual(self.remote("rev-parse", "v9.11.0"), revision)
        self.assertEqual(self.remote("rev-parse", "main^"), source)
        self.assertIn(f"sha={revision}", (self.root / "output").read_text())
        self.assertEqual(self.remote("diff", "--name-only", source, revision).splitlines(),
                         ["Cargo.lock", "Cargo.toml"])
        self.assertIn('version = "9.11.0"', self.remote("show", "main:Cargo.toml"))
        self.assertEqual(self.remote("show", "main:Cargo.lock").count('version = "9.11.0"'), 2)

    def test_manual_bump_needs_no_extra_commit(self):
        source = self.prepare_origin()
        version = self.version_step("return ,@()")
        self.assertEqual(version.returncode, 0, version.stderr)
        tag = (self.root / "output").read_text().split("tag=")[1].strip()
        result = self.publish_revision(source, tag)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.remote("rev-parse", tag), source)
        self.assertEqual(self.remote("rev-parse", "main"), source)

    def test_overlapping_pushes_keep_the_newer_work_on_main(self):
        source = self.prepare_origin()
        self.git("commit", "--allow-empty", "-m", "Later push")
        self.git("push", "origin", "main")
        later = self.remote("rev-parse", "main")
        self.git("checkout", "--detach", source)
        version = self.version_step("return ,@(@{ tag_name = 'v9.10.0' })")
        self.assertEqual(version.returncode, 0, version.stderr)
        result = self.publish_revision(source, "v9.11.0")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.remote("rev-parse", "main"), later)
        self.assertEqual(self.remote("rev-parse", "v9.11.0^"), source)
        self.assertIn('version = "9.11.0"', self.remote("show", "v9.11.0:Cargo.toml"))

    def test_late_run_cannot_publish_older_code_over_a_newer_release(self):
        source = self.prepare_origin()
        self.git("commit", "--allow-empty", "-m", "Newer release")
        self.git("push", "origin", "main", "HEAD:refs/tags/v9.11.0")
        self.git("checkout", "--detach", source)
        result = self.publish_revision(source, "v9.12.0")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("already has a release tag", result.stderr)
        self.assertEqual(self.remote("tag", "--list"), "v9.11.0")

    def test_headless_checks_stop_on_failure_and_match_ci_gpu_filter(self):
        gate = script("Verify headless tests before packaging")
        self.assertIn("$PSNativeCommandUseErrorActionPreference = $true", gate)
        ci = (ROOT / ".github/workflows/ci.yml").read_text(encoding="utf-8")
        self.assertIn(next(line.strip() for line in ci.splitlines()
                           if "cargo test -p mixjam-ui" in line), gate)

    def test_stages_font_notices_and_checks_the_portable_build(self):
        stage = script("Stage core app")
        for path in ("target/release/mixjam-techno.exe", "assets/visualizer/scene-tags.json",
                     "README.md", "CREDITS.md", "LICENSE"):
            file = self.root / path
            file.parent.mkdir(parents=True, exist_ok=True)
            file.touch()
        for folder in ("catalog", "album-review", "categories"):
            (self.root / "assets" / folder).mkdir()
        (self.root / "assets/fonts").mkdir()
        notices = list((ROOT / "assets/fonts").glob("LICENSE-*.txt"))
        for notice in notices:
            shutil.copyfile(notice, self.root / "assets/fonts" / notice.name)
        result = self.run_step(stage[:stage.index("# Compile per-user")])
        self.assertEqual(result.returncode, 0, result.stderr)
        for notice in notices:
            packaged = self.root / "dist/core-stage/assets/fonts" / notice.name
            self.assertTrue(packaged.is_file(), notice.name)
            self.assertEqual(packaged.read_bytes(), notice.read_bytes())
        self.assertIn("VersionInfo.ProductVersion", stage)
        self.assertIn("--help", stage)

    def test_only_reuses_an_available_pack_with_matching_metadata(self):
        stage = script("Stage core app")
        reuse = stage[stage.index("$reusedPack = $null"):stage.index("$baseUrl =")]
        result = self.run_step("""
            $ErrorActionPreference = 'Stop'
            $repo = $env:GITHUB_REPO
            $contentHash = 'a' * 64
            $file = 'mixjam-techno-visualizer-backdrops-v1.2.0.zip'
            $url = "https://github.com/$repo/releases/download/v1.2.0/$file"
            function Invoke-RestMethod($Uri, $Headers) {
                if ($Uri -like '*/update-manifest.json') {
                    $pack = @{ content_sha256 = $contentHash; url = $url; file = $file;
                               size = 123; sha256 = 'b' * 64 }
                    return @{ schema = 1; packs = @{ visualizer_backdrops = $pack } }
                }
                if ($case -eq 'deleted') { throw 'Gone' }
                $asset = @{ name = $file; browser_download_url = $url; size = 123;
                            state = 'uploaded'; digest = 'sha256:' + ('b' * 64) }
                if ($case -eq 'replaced') { $asset.digest = 'sha256:' + ('c' * 64) }
                return @{ assets = @($asset) }
            }
            foreach ($case in 'valid', 'deleted', 'replaced') {
        """ + reuse + """
                if (($null -ne $reusedPack) -ne ($case -eq 'valid')) {
                    throw "Wrong reuse decision for $case"
                }
            }
        """)
        self.assertEqual(result.returncode, 0, result.stderr)
