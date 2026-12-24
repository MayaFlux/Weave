#!/usr/bin/env python3
"""Copy the MayaFlux guide into Weave as the bundled `mayaflux` skill.

Usage: python3 scripts/sync-guide.py <path to an autonomous-guide checkout>

Replaces resources/skills/mayaflux/ with the checkout's mayaflux/ folder and its
licence files, unaltered, and records the revision and its date in REVISION.
Update GUIDE_SKILL in src/resources.rs if the set of files changed; a test fails
until it matches.
"""

import shutil
import subprocess
import sys
from datetime import datetime, timezone
from pathlib import Path


def git(checkout, *arguments):
    return subprocess.run(["git", "-C", str(checkout), *arguments],
                          capture_output=True, text=True, check=True).stdout.strip()


def revision(checkout):
    commit = git(checkout, "rev-parse", "HEAD")
    if git(checkout, "status", "--porcelain"):
        return f"{commit}-dirty", datetime.now(timezone.utc)
    return commit, datetime.fromisoformat(git(checkout, "log", "-1", "--format=%cI"))


def main():
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    checkout = Path(sys.argv[1]).expanduser().resolve()
    source = checkout / "mayaflux"
    if not (source / "SKILL.md").is_file():
        raise SystemExit(f"{source} has no SKILL.md")
    target = Path(__file__).resolve().parent.parent / "resources/skills/mayaflux"
    if target.exists():
        shutil.rmtree(target)
    shutil.copytree(source, target, ignore=shutil.ignore_patterns(".*", "__pycache__"))
    for name in ("LICENSE-CODE", "LICENSE-TEXT"):
        shutil.copyfile(checkout / name, target / name)
    commit, date = revision(checkout)
    stamp = date.astimezone(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    (target / "REVISION").write_text(f"{commit} {stamp}\n", encoding="utf-8")
    for path in sorted(target.rglob("*")):
        if path.is_file():
            print(path.relative_to(target))


if __name__ == "__main__":
    main()
