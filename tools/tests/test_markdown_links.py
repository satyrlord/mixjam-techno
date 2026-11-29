"""Check the Markdown link check against tracked, new, and ignored targets."""
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest


ROOT = Path(__file__).resolve().parents[2]
CHECKER = ROOT / "tools/check-markdown-links.py"


class MarkdownLinkTests(unittest.TestCase):
    def run_checker(self, files: dict[str, str], ignore: str = "") -> subprocess.CompletedProcess:
        env = {key: value for key, value in os.environ.items()
               if not key.upper().startswith("GIT_")}
        folder = tempfile.TemporaryDirectory(prefix="markdown-links-")
        self.addCleanup(folder.cleanup)
        repo = Path(folder.name)
        subprocess.run(["git", "init", "--quiet"], cwd=repo, env=env,
                       capture_output=True, check=True)
        (repo / ".gitignore").write_text(ignore, encoding="utf-8")
        for name, text in files.items():
            path = repo / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(text, encoding="utf-8")
        subprocess.run(["git", "add", "--all"], cwd=repo, env=env,
                       capture_output=True, check=True)
        return subprocess.run([sys.executable, str(CHECKER), "--root", str(repo)],
                              env=env, capture_output=True, text=True)

    def test_valid_links_pass(self):
        checked = self.run_checker({
            "docs/guide.md": "# Guide\n\n## Set up the `tool`\n\n## Notes\n\n## Notes\n",
            "docs/new.md": "# New\n",
            "src/main.rs": "fn main() {}\n",
            "README.md": (
                "# Read me\n\n"
                "[Guide](docs/guide.md), [tool](docs/guide.md#set-up-the-tool),\n"
                "[second notes](docs/guide.md#notes-1), [top](#read-me),\n"
                "[source](src/main.rs), [folder](src/), [site](https://example.com),\n"
                "[ref]: <docs/guide.md#notes>\n\n"
                "Code is not a link: `[x](missing.md)`.\n\n"
                "```text\n[y](missing.md)\n```\n"
            ),
        }, ignore="")
        # A file that Git does not ignore is a valid target before its commit.
        self.assertEqual(checked.returncode, 0, checked.stdout + checked.stderr)
        self.assertIn("PASS", checked.stdout)

    def test_broken_links_fail(self):
        checked = self.run_checker({
            "private/notes.md": "# Notes\n\n[gone](gone.md)\n",
            "docs/guide.md": "# Guide\n",
            ".github/skills/demo/SKILL.md": "# Demo\n\nRead [Guide](../../../docs/guide.md#guide).\n",
            "README.md": (
                "# Read me\n\n"
                "[gone](docs/missing.md)\n"
                "[private](private/notes.md)\n"
                "[out](../elsewhere.md)\n"
                "[anchor](docs/guide.md#no-such-heading)\n"
                "[drive](D:/files/notes.md)\n"
                '<img src="art/missing.png">\n'
            ),
        }, ignore="/private/\n")
        self.assertEqual(checked.returncode, 1, checked.stdout + checked.stderr)
        report = checked.stdout
        for expected in (
            "README.md:3: docs/missing.md: target does not exist",
            "README.md:4: private/notes.md: target is ignored by Git",
            "README.md:5: ../elsewhere.md: target is outside the repository",
            "README.md:6: docs/guide.md#no-such-heading: no heading or anchor",
            "README.md:7: D:/files/notes.md: local file system path",
            "README.md:8: art/missing.png: target does not exist",
            ".github/skills/demo/SKILL.md:3: ../../../docs/guide.md#guide: chat files",
        ):
            self.assertIn(expected, report)
        # An ignored file is not a public source, so its own links are not checked.
        self.assertFalse([line for line in report.splitlines() if line.startswith("private/")],
                         report)


if __name__ == "__main__":
    unittest.main()
