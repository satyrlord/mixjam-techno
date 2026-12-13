"""Inspect private files or create a recovery ZIP. Never remove a file."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import stat
import subprocess
import sys
import uuid
import zipfile


ROOTS = {"tmp", "local-data"}
ARCHIVE = Path("local-data/archive")


def inspect_path(path):
    status = path.lstat()
    attributes = getattr(status, "st_file_attributes", 0)
    if stat.S_ISLNK(status.st_mode) or attributes & stat.FILE_ATTRIBUTE_REPARSE_POINT:
        raise ValueError(f"Keep the link or reparse point at {path}.")
    if not (stat.S_ISDIR(status.st_mode) or stat.S_ISREG(status.st_mode)):
        raise ValueError(f"Keep the special file at {path}.")
    return status


def checked(name):
    path = Path(name)
    if (not path.parts or path.parts[0] not in ROOTS or path.as_posix() != name
            or ":" in name or any(part.endswith((" ", ".")) for part in path.parts)):
        raise ValueError("Use a project path with forward slashes.")
    for parent in reversed(path.parents):
        inspect_path(parent)
    status = inspect_path(path)
    if path.resolve(strict=True).parts != (Path.cwd() / path).parts:
        raise ValueError(f"Check the resolved path for {name}.")
    return status


def inventory(name):
    if not stat.S_ISDIR(checked(name).st_mode):
        raise ValueError("Select a directory for the inventory.")
    for group in sorted(Path(name).iterdir()):
        pending = [group]
        count = size = linked = skipped = 0
        while pending:
            path = pending.pop()
            try:
                status = inspect_path(path)
                if stat.S_ISDIR(status.st_mode):
                    pending.extend(path.iterdir())
                else:
                    count += 1
                    size += status.st_size
                    linked += status.st_nlink > 1
            except (OSError, ValueError):
                skipped += 1
        print(json.dumps(dict(path=group.as_posix(), files=count, logical_bytes=size,
                              linked_files=linked, skipped=skipped)))


def digest(stream):
    result = hashlib.sha256()
    for block in iter(lambda: stream.read(1024 * 1024), b""):
        result.update(block)
    return result.hexdigest()


def snapshot(name):
    status = checked(name)
    if not stat.S_ISREG(status.st_mode) or Path(name).is_relative_to(ARCHIVE):
        raise ValueError("Select individual files outside the recovery archive.")
    with Path(name).open("rb") as stream:
        return dict(volume=status.st_dev, file_id=status.st_ino, links=status.st_nlink,
                    size=status.st_size, modified_ns=status.st_mtime_ns, sha256=digest(stream))


def verify(folder, *, zip_only=False):
    if folder.parent != ARCHIVE or not folder.name.startswith("cleanup-"):
        raise ValueError("Select a cleanup archive directory.")
    manifest = folder / "manifest.json"
    archive = folder / "files.zip"
    for path in (manifest, archive):
        checked(path.as_posix())
    data = json.loads(manifest.read_text(encoding="utf-8"))
    with archive.open("rb") as stream:
        if digest(stream) != data["sha256"]:
            raise ValueError("The ZIP digest changed.")
    with zipfile.ZipFile(archive) as source:
        if source.namelist() != list(data["files"]) or not data["files"]:
            raise ValueError("The ZIP file list differs from the manifest.")
        for name, record in data["files"].items():
            with source.open(name) as stream:
                if digest(stream) != record["sha256"]:
                    raise ValueError(f"Check the ZIP entry for {name}.")
            if not zip_only and snapshot(name) != record:
                raise ValueError(f"The original file changed at {name}.")
    print(json.dumps(dict(verified=folder.as_posix(), files=len(data["files"]),
                          zip_bytes=archive.stat().st_size, sha256=data["sha256"])))


def create_archive(names):
    if not isinstance(names, list) or not names or not all(isinstance(n, str) for n in names):
        raise ValueError("Supply a nonempty JSON array of file paths.")
    if len(set(n.casefold() for n in names)) != len(names):
        raise ValueError("Remove duplicate paths from the list.")
    files = {name: snapshot(name) for name in names}
    folder = ARCHIVE / ("cleanup-" + uuid.uuid4().hex)
    targets = [*names, (folder / "files.zip").as_posix(), (folder / "manifest.json").as_posix()]
    paths = b"".join(os.fsencode(name) + b"\0" for name in targets)
    ignored = subprocess.run(["git", "check-ignore", "-z", "--stdin"], input=paths,
                             stdout=subprocess.PIPE, check=True)
    if ignored.stdout != paths:
        raise ValueError("Git must ignore every input and output file.")
    ARCHIVE.parent.mkdir(exist_ok=True)
    checked("local-data")
    ARCHIVE.mkdir(exist_ok=True)
    checked(ARCHIVE.as_posix())
    folder.mkdir()
    archive = folder / "files.zip"
    with zipfile.ZipFile(archive, "x", zipfile.ZIP_DEFLATED, allowZip64=True) as output:
        for name in files:
            checked(name)
            output.write(name, name)
    with archive.open("rb") as stream:
        data = dict(sha256=digest(stream), files=files)
    with (folder / "manifest.json").open("x", encoding="utf-8") as stream:
        json.dump(data, stream, indent=2)
    verify(folder)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="action", required=True)
    commands.add_parser("inventory").add_argument("root")
    commands.add_parser("archive")
    check = commands.add_parser("verify")
    check.add_argument("folder", type=Path)
    check.add_argument("--zip-only", action="store_true")
    args = parser.parse_args()
    root = subprocess.check_output(["git", "rev-parse", "--show-toplevel"]).decode().strip()
    if Path(root).resolve() != Path.cwd():
        raise ValueError("Start in the project root.")
    if args.action == "inventory":
        inventory(args.root)
    elif args.action == "archive":
        create_archive(json.load(sys.stdin))
    else:
        verify(args.folder, zip_only=args.zip_only)


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, KeyError, subprocess.CalledProcessError, zipfile.BadZipFile) as error:
        sys.exit(f"Keep the original files. {error}")
