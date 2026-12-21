"""Compute and apply the next semantic release version without Git history.

Used by `.github/workflows/release.yml` on shallow checkouts: reads the baseline
version from `Cargo.toml`, compares it against the highest published GitHub
Release tag (`vMAJOR.MINOR.PATCH`), increments monotonically, and patches
`Cargo.toml` and `Cargo.lock` in place without mutating third-party lock entries.
"""
from __future__ import annotations

import argparse
from hashlib import sha256
import json
from pathlib import Path
import re

SEMVER_RE = re.compile(r"^v?(\d+)\.(\d+)\.(\d+)$")
MANIFEST_VERSION_RE = re.compile(r'(?m)^version = "(\d+\.\d+\.\d+)"')
LOCK_WORKSPACE_RE = re.compile(r'(?m)^(name = "(mixjam-(?:techno|ui))"\r?\nversion = ")[^"]+')

SemVer = tuple[int, int, int]


def parse_semver(text: str) -> SemVer | None:
    match = SEMVER_RE.match(text.strip())
    if not match:
        return None
    return (int(match.group(1)), int(match.group(2)), int(match.group(3)))


def format_semver(ver: SemVer) -> str:
    return f"{ver[0]}.{ver[1]}.{ver[2]}"


def read_cargo_version(cargo_toml: Path) -> SemVer:
    text = cargo_toml.read_text(encoding="utf-8")
    match = MANIFEST_VERSION_RE.search(text)
    if not match:
        raise ValueError(f"Cannot read semantic version from {cargo_toml}.")
    parsed = parse_semver(match.group(1))
    assert parsed is not None
    return parsed


def highest_release_version(tags: list[str]) -> SemVer | None:
    versions = [v for tag in tags if (v := parse_semver(tag)) is not None]
    return max(versions) if versions else None


def bump_semver(ver: SemVer, bump: str) -> SemVer:
    major, minor, patch = ver
    if bump == "major":
        return (major + 1, 0, 0)
    if bump == "minor":
        return (major, minor + 1, 0)
    if bump == "patch":
        return (major, minor, patch + 1)
    raise ValueError(f"Unsupported bump kind: {bump!r}")


def next_version(
    cargo_version: SemVer,
    existing_tags: list[str],
    bump: str = "minor",
    explicit: str | None = None,
) -> SemVer:
    latest = highest_release_version(existing_tags)
    if explicit:
        parsed = parse_semver(explicit)
        if parsed is None:
            raise ValueError(f"Invalid explicit version: {explicit!r}")
        if latest is not None and parsed <= latest:
            raise ValueError(f"Release version must exceed {format_semver(latest)}.")
        return parsed
    if latest is None or cargo_version > latest:
        return cargo_version
    return bump_semver(latest, bump)


def apply_version(root: Path, version: SemVer) -> None:
    ver_str = format_semver(version)
    manifest = root / "Cargo.toml"
    text = manifest.read_bytes().decode("utf-8")
    updated, count = MANIFEST_VERSION_RE.subn(f'version = "{ver_str}"', text, count=1)
    if count != 1:
        raise ValueError(f"Cannot update workspace version in {manifest}.")
    lock = root / "Cargo.lock"
    lock_text = lock.read_bytes().decode("utf-8")
    packages = sorted(m.group(2) for m in LOCK_WORKSPACE_RE.finditer(lock_text))
    if packages != ["mixjam-techno", "mixjam-ui"]:
        raise ValueError(f"Expected one mixjam-techno and one mixjam-ui package in {lock}.")
    lock_updated = LOCK_WORKSPACE_RE.sub(rf"\g<1>{ver_str}", lock_text)
    manifest.write_text(updated, encoding="utf-8", newline="")
    lock.write_text(lock_updated, encoding="utf-8", newline="")


def visualizer_content_sha256(visualizer_dir: Path) -> str:
    """Deterministic digest over all sorted `assets/visualizer/*.png` files."""
    digest = sha256()
    pngs = sorted(
        (p for p in visualizer_dir.iterdir() if p.is_file() and p.suffix.lower() == ".png"),
        key=lambda p: p.name.lower(),
    )
    if not pngs:
        raise ValueError(f"No PNG files found in {visualizer_dir}.")
    for path in pngs:
        file_hash = sha256(path.read_bytes()).hexdigest()
        digest.update(f"{path.name.lower()}:{file_hash}\n".encode("utf-8"))
    return digest.hexdigest()


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="cmd", required=True)

    p_next = sub.add_parser("next", help="Compute and optionally apply the next release version.")
    p_next.add_argument("--root", type=Path, default=Path("."))
    p_next.add_argument("--tags-json", type=Path, help="JSON file containing a list of tag strings.")
    p_next.add_argument("--bump", choices=("major", "minor", "patch"), default="minor")
    p_next.add_argument("--explicit", default="", help="Optional explicit version override.")
    p_next.add_argument("--apply", action="store_true", help="Patch Cargo.toml and Cargo.lock.")

    p_hash = sub.add_parser("backdrop-hash", help="Compute content SHA-256 of visualizer PNGs.")
    p_hash.add_argument("--dir", type=Path, default=Path("assets/visualizer"))

    args = parser.parse_args(argv)
    if args.cmd == "backdrop-hash":
        print(visualizer_content_sha256(args.dir))
        return 0

    root = args.root.resolve(strict=True)
    cargo_ver = read_cargo_version(root / "Cargo.toml")
    tags: list[str] = []
    if args.tags_json:
        tags = json.loads(args.tags_json.read_text(encoding="utf-8"))
        if not isinstance(tags, list) or not all(isinstance(item, str) for item in tags):
            raise ValueError("Expected a JSON array of release tags.")
    chosen = next_version(cargo_ver, tags, bump=args.bump, explicit=args.explicit or None)
    if args.apply:
        apply_version(root, chosen)
    print(format_semver(chosen))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
