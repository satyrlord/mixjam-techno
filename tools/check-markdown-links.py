"""Check the relative links in public Markdown files.

The check reads each Markdown file that Git tracks or does not ignore. A link
fails if its target does not exist, is ignored by Git, or is outside the
repository. A #fragment fails if no heading or HTML anchor of the target has
that GitHub slug. A link in a chat file (a skill, agent, prompt, or
instruction file) must not have a #fragment, because the VS Code validator of
those files reads the fragment as part of the file name.
"""
import argparse
from html.parser import HTMLParser
import json
from pathlib import Path, PurePosixPath
import posixpath
import re
import subprocess
import unicodedata
from urllib.parse import unquote


ROOT = Path(__file__).resolve().parents[1]
FENCE = re.compile(r"^ {0,3}(`{3,}|~{3,})")
INLINE = re.compile(r"!?\[(?:[^\[\]]|\[[^\]]*\])*\]\(\s*(<[^>]*>|[^)\s]+)(?:\s+(?:\"[^\"]*\"|'[^']*'))?\s*\)")
REFERENCE = re.compile(r"^ {0,3}\[[^\]]+\]:\s*(<[^>]*>|\S+)")
HTML = re.compile(r"<(?:a|img)\b[^>]*?\s(?:href|src)\s*=\s*[\"']([^\"']+)[\"']", re.IGNORECASE)
SCHEME = re.compile(r"^[A-Za-z][A-Za-z0-9+.-]*:")
DRIVE = re.compile(r"^[A-Za-z]:[\\/]")
CHAT_FILE = re.compile(
    r"(?:^|/)(?:SKILL\.md|AGENTS\.md|CLAUDE\.md|copilot-instructions\.md|[^/]+\.(?:agent|prompt|instructions)\.md)$"
    r"|^\.github/agents/[^/]+\.md$"
)


def public_files(root: Path) -> set[str]:
    """Paths that Git tracks or does not ignore, as Git spells them."""
    result = subprocess.run(
        ["git", "-C", str(root), "ls-files", "--cached", "--others", "--exclude-standard", "-z"],
        check=True, capture_output=True,
    )
    return {name for name in result.stdout.decode("utf-8").split("\0")
            if name and (root / name).exists()}


def prose_lines(text: str):
    """(line number, line) for each line outside fenced code.

    Code spans are removed because they contain examples.
    """
    fence = None
    for number, line in enumerate(text.split("\n"), 1):
        match = FENCE.match(line)
        if fence:
            if match and match.group(1)[0] == fence[0] and len(match.group(1)) >= len(fence) \
                    and not line.strip().lstrip(fence[0]):
                fence = None
            continue
        if match:
            fence = match.group(1)
            continue
        yield number, re.sub(r"(`+)(?!`).*?(?<!`)\1(?!`)", "", line)


def slug(heading: str) -> str:
    """The GitHub slug of the visible heading text."""
    return "".join(char for char in heading.strip().lower()
                   if char in " -" or unicodedata.category(char)[0] in "LMN"
                   or unicodedata.category(char) == "Pc").replace(" ", "-")


def without_front_matter(text: str) -> str:
    """The text with a leading YAML front matter block blanked, so its lines stay numbered."""
    lines = text.split("\n")
    if lines and lines[0].rstrip() == "---":
        for index in range(1, len(lines)):
            if lines[index].rstrip() in ("---", "..."):
                return "\n".join([""] * (index + 1) + lines[index + 1:])
    return text


class CustomAnchors(HTMLParser):
    def __init__(self):
        super().__init__()
        self.names = set()

    def handle_starttag(self, tag, attrs):
        if tag == "a":
            self.names.update(value for key, value in attrs if key in ("id", "name") and value)


def anchors(headings: list[str], html: list[str]) -> set[str]:
    found, counts = set(), {}
    for heading in headings:
        base = slug(heading)
        if not base:
            continue
        count = counts.get(base, 0)
        label = base if count == 0 else f"{base}-{count}"
        while label in found:
            count += 1
            label = f"{base}-{count}"
        counts[base] = count + 1
        found.add(label)
    custom = CustomAnchors()
    custom.feed("\n".join(html))
    custom.close()
    return found | custom.names


def anchor_index(documents: dict[str, str]) -> dict[str, set[str]]:
    """Parse the Markdown documents in one call to the pinned parser."""
    if not documents:
        return {}
    parser = Path(__file__).with_name("markdown-anchors.mjs")
    if not (ROOT / "node_modules" / "markdown-it").is_dir():
        raise SystemExit("The Markdown parser is missing. Run npm ci.")
    try:
        result = subprocess.run(["node", str(parser)], input=json.dumps(documents).encode("utf-8"),
                                check=True, capture_output=True)
    except FileNotFoundError:
        raise SystemExit("Node.js is missing. Install Node.js to check Markdown anchors.") from None
    except subprocess.CalledProcessError as error:
        detail = error.stderr.decode("utf-8", errors="replace").strip()
        raise SystemExit(f"Cannot parse Markdown anchors. {detail}") from None
    return {name: anchors(**data) for name, data in json.loads(result.stdout).items()}


def link_targets(line: str):
    for pattern in (INLINE, REFERENCE, HTML):
        for match in pattern.finditer(line):
            target = match.group(1)
            if target.startswith("<") and target.endswith(">"):
                target = target[1:-1]
            yield target


def violations(root: Path) -> list[str]:
    public = public_files(root)
    folders = {str(parent) for name in public for parent in PurePosixPath(name).parents} - {"."}
    documents = {name: without_front_matter((root / name).read_text(encoding="utf-8", errors="replace"))
                 for name in sorted(public) if name.lower().endswith(".md") and (root / name).is_file()}
    labels = anchor_index(documents)
    found = []
    for name, text in documents.items():
        for number, line in prose_lines(text):
            for target in link_targets(line):
                where = f"{name}:{number}: {target}"
                if DRIVE.match(target) or target.startswith("\\\\"):
                    found.append(f"{where}: local file system path")
                    continue
                if SCHEME.match(target) or target.startswith("//"):
                    continue
                path_part, _, fragment = target.partition("#")
                path_part = unquote(path_part.split("?", 1)[0])
                if path_part:
                    if path_part.startswith("/"):
                        joined = path_part.lstrip("/")
                    else:
                        joined = posixpath.join(posixpath.dirname(name), path_part)
                    resolved = posixpath.normpath(joined)
                    if resolved == ".." or resolved.startswith("../"):
                        found.append(f"{where}: target is outside the repository")
                        continue
                    if resolved not in public and resolved not in folders:
                        if (root / resolved).exists():
                            found.append(f"{where}: target is ignored by Git")
                        else:
                            found.append(f"{where}: target does not exist")
                        continue
                else:
                    resolved = name
                if not fragment:
                    continue
                if CHAT_FILE.search(name):
                    found.append(f"{where}: chat files cannot link to a #fragment;"
                                 " link the file and name the section")
                    continue
                if resolved in labels and unquote(fragment) not in labels[resolved]:
                    found.append(f"{where}: no heading or anchor '{fragment}' in {resolved}")
    return found


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=ROOT)
    args = parser.parse_args()
    found = violations(args.root.resolve(strict=True))
    if found:
        print("\n".join(found))
        return 1
    print("PASS: each relative Markdown link reaches a tracked or non-ignored target.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
