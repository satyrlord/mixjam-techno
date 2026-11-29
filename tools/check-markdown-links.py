"""Check the relative links in public Markdown files.

The check reads each Markdown file that Git tracks or does not ignore. A link
fails if its target does not exist, is ignored by Git, or is outside the
repository. A #fragment fails if no heading or HTML anchor of the target has
that GitHub slug. A link in a chat file (a skill, agent, prompt, or
instruction file) must not have a #fragment, because the VS Code validator of
those files reads the fragment as part of the file name.
"""
from pathlib import Path, PurePosixPath
import argparse
import posixpath
import re
import subprocess
from urllib.parse import unquote


ROOT = Path(__file__).resolve().parents[1]
FENCE = re.compile(r"^ {0,3}(`{3,}|~{3,})")
INLINE = re.compile(r"!?\[(?:[^\[\]]|\[[^\]]*\])*\]\(\s*(<[^>]*>|[^)\s]+)(?:\s+(?:\"[^\"]*\"|'[^']*'))?\s*\)")
REFERENCE = re.compile(r"^ {0,3}\[[^\]]+\]:\s*(<[^>]*>|\S+)")
HTML = re.compile(r"<(?:a|img)\b[^>]*?\s(?:href|src)\s*=\s*[\"']([^\"']+)[\"']", re.IGNORECASE)
ANCHOR = re.compile(r"<a\b[^>]*?\s(?:name|id)\s*=\s*[\"']([^\"']+)[\"']", re.IGNORECASE)
HEADING = re.compile(r"^ {0,3}(#{1,6})[ \t]+(.*?)(?:[ \t]+#+)?[ \t]*$")
SCHEME = re.compile(r"^[A-Za-z][A-Za-z0-9+.-]+:")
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


def prose_lines(text: str, keep_code_spans: bool = False):
    """(line number, line) for each line outside fenced code.

    Code spans are removed unless keep_code_spans is set, because a link in a
    code span is an example, not a link.
    """
    fence = None
    for number, line in enumerate(text.splitlines(), 1):
        match = FENCE.match(line)
        if fence:
            if match and match.group(1)[0] == fence[0] and len(match.group(1)) >= len(fence) \
                    and not line.strip().lstrip(fence[0]):
                fence = None
            continue
        if match:
            fence = match.group(1)
            continue
        yield number, line if keep_code_spans else re.sub(r"(`+)(?!`).*?(?<!`)\1(?!`)", "", line)


def slug(heading: str) -> str:
    """The GitHub anchor of a heading."""
    text = re.sub(r"!?\[([^\]]*)\]\([^)]*\)", r"\1", heading)
    text = re.sub(r"<[^>]+>", "", text).replace("`", "")
    text = re.sub(r"[^\w\- ]", "", text.strip().lower())
    return text.replace(" ", "-")


def anchors(path: Path) -> set[str]:
    found, counts = set(), {}
    text = path.read_text(encoding="utf-8", errors="replace")
    for _, line in prose_lines(text, keep_code_spans=True):
        match = HEADING.match(line)
        if match:
            base = slug(match.group(2))
            count = counts.get(base, 0)
            counts[base] = count + 1
            found.add(base if count == 0 else f"{base}-{count}")
    found.update(match.group(1) for match in ANCHOR.finditer(text))
    return found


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
    cache: dict[str, set[str]] = {}
    found = []
    for name in sorted(n for n in public if n.lower().endswith(".md")):
        source = root / name
        if not source.is_file():
            continue
        text = source.read_text(encoding="utf-8", errors="replace")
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
                if resolved.lower().endswith(".md") and resolved in public:
                    if resolved not in cache:
                        cache[resolved] = anchors(root / resolved)
                    if unquote(fragment).lower() not in cache[resolved]:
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
