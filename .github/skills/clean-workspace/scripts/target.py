"""Audit this checkout's Cargo target. Only clear debug incremental sessions."""

import argparse
from collections import Counter
import json
import os
from pathlib import Path
import re
import stat
import subprocess
import sys


TARGET = Path("target")
DEBUG = TARGET / "debug"
CACHE = DEBUG / "incremental"
SESSION = re.compile(r"s-[a-z0-9]+-[a-z0-9]+-[a-z0-9]+")
BUILD_TOOLS = "cargo,rustc,rustdoc,clippy-driver,cargo-clippy,cargo-llvm-cov"


def inspect(path):
    info = path.lstat()
    attributes = getattr(info, "st_file_attributes", 0)
    if stat.S_ISLNK(info.st_mode) or attributes & stat.FILE_ATTRIBUTE_REPARSE_POINT:
        raise ValueError(f"Keep the link or reparse point at {path}.")
    if not (stat.S_ISDIR(info.st_mode) or stat.S_ISREG(info.st_mode)):
        raise ValueError(f"Keep the special file at {path}.")
    return info


def scan(directory):
    if not stat.S_ISDIR(inspect(directory).st_mode):
        raise ValueError(f"Expected a directory at {directory}.")
    pending = [directory]
    entries = {}
    while pending:
        for path in pending.pop().iterdir():
            info = inspect(path)
            entries[path] = info
            if stat.S_ISDIR(info.st_mode):
                pending.append(path)
    return entries


def sizes(entries):
    counts = Counter()
    files = {}
    logical = 0
    for info in entries:
        if stat.S_ISREG(info.st_mode):
            key = info.st_dev, info.st_ino
            counts[key] += 1
            files[key] = info
            logical += info.st_size
    return dict(files=counts.total(), logical_bytes=logical,
                unique_bytes=sum(s.st_size for s in files.values()),
                exclusive_bytes=sum(s.st_size for k, s in files.items()
                                    if counts[k] == s.st_nlink))


def audit():
    entries = scan(TARGET)
    for folder in (TARGET, DEBUG, CACHE, DEBUG / "deps", DEBUG / "build",
                   DEBUG / "examples", TARGET / "release", TARGET / "llvm-cov-target"):
        stats = sizes(s for p, s in entries.items() if p.is_relative_to(folder))
        print(json.dumps(dict(path=folder.as_posix(), **stats)))


def check_session(path, info):
    parts = path.relative_to(CACHE).parts
    if stat.S_ISDIR(info.st_mode):
        if len(parts) == 1 and re.fullmatch(r"[\w-]+-[a-z0-9]{13}", path.name):
            return
        if len(parts) == 2 and SESSION.fullmatch(path.name):
            return
    elif len(parts) == 2 and re.fullmatch(r"s-[a-z0-9]+-[a-z0-9]+\.lock", path.name):
        return
    elif len(parts) == 3 and (
        path.name in {"dep-graph.bin", "dep-graph.part.bin", "query-cache.bin",
                      "work-products.bin", "thin-lto-past-keys.bin", "metadata.rmeta"}
        or re.fullmatch(r"[a-z0-9]+\.(o|pre-lto\.bc)", path.name)
    ):
        return
    raise ValueError(f"Unexpected cache entry at {path}. Keep the cache.")


def require_idle():
    command = (f"if (Get-Process -Name {BUILD_TOOLS} -ErrorAction SilentlyContinue) "
               "{ exit 1 } else { exit 0 }")
    if subprocess.run(["pwsh", "-NoProfile", "-NonInteractive", "-Command", command]).returncode:
        raise ValueError("Check for active Rust builds. Retry when all builds stop.")


def clear_incremental():
    if os.name != "nt":
        raise ValueError("Use Windows to clear the incremental cache.")
    import msvcrt

    require_idle()
    for path in (TARGET, DEBUG, CACHE):
        if not os.path.lexists(path):
            print("No debug incremental cache.")
            return
        if not stat.S_ISDIR(inspect(path).st_mode) or path.resolve(strict=True) != path.absolute():
            raise ValueError(f"Check the directory at {path}.")
    if subprocess.check_output(["git", "ls-files", "-z", "--", str(CACHE)]):
        raise ValueError("The cache contains tracked files.")
    subprocess.run(["git", "check-ignore", "-q", "--", str(CACHE)], check=True)
    lock = DEBUG / ".cargo-lock"
    if not stat.S_ISREG(inspect(lock).st_mode):
        raise ValueError("Check the Cargo lock file.")
    # Cargo locks the build directory. Never create or truncate its lock file.
    with lock.open("r+b") as handle:
        msvcrt.locking(handle.fileno(), msvcrt.LK_NBLCK, 1)
        entries = scan(CACHE)
        for path, info in entries.items():
            check_session(path, info)
        require_idle()
        # Children follow their parents in the scan. Remove only inspected paths.
        for path, before in reversed(entries.items()):
            now = inspect(path)
            if not os.path.samestat(before, now) or path.resolve(strict=True) != path.absolute():
                raise ValueError(f"The cache path changed at {path}. Stop cleanup.")
            if stat.S_ISDIR(now.st_mode):
                path.rmdir()
            elif (before.st_size, before.st_mtime_ns) == (now.st_size, now.st_mtime_ns):
                path.unlink()
            else:
                raise ValueError(f"The cache file changed at {path}. Stop cleanup.")
        if any(CACHE.iterdir()):
            raise ValueError("The incremental cache is no longer empty.")
    print(json.dumps(dict(cleared=CACHE.as_posix(), **sizes(entries.values()))))


def main():
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    parser.add_argument("--clear-incremental", action="store_true")
    args = parser.parse_args()
    root = subprocess.check_output(["git", "rev-parse", "--show-toplevel"]).decode().strip()
    cwd = Path.cwd().resolve(strict=True)
    if Path(root).resolve() != cwd or Path(__file__).resolve().parents[4] != cwd:
        raise ValueError("Run this helper from its project root.")
    # Expand Windows short names in the checkout prefix for the absolute cache path checks.
    os.chdir(cwd)
    if not os.path.lexists(TARGET):
        print("No target directory.")
    elif args.clear_incremental:
        clear_incremental()
    else:
        audit()


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        sys.exit(f"Target check stopped. {error}")
