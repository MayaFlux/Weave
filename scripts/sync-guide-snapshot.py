#!/usr/bin/env python3
"""Copy the MayaFlux autonomous guide into Weave's bundled skill as a marked snapshot.

Usage: python3 scripts/sync-guide-snapshot.py <path to an autonomous-guide checkout>

Replaces resources/skills/mayaflux-weave/guide-snapshot/ with the checkout's
mayaflux/ folder, puts a snapshot banner at the top of every file, and records the
source revision in guide-snapshot/SNAPSHOT.md. Update src/resources.rs, the
packaging verify scripts and tests/cli.rs if the set of files changed.
"""

import shutil
import subprocess
import sys
from datetime import date
from pathlib import Path

REPOSITORY = "https://github.com/MayaFlux/autonomous-guide"
BANNER = (
    "**SNAPSHOT, MAY LAG BEHIND.** This is a copy of the MayaFlux autonomous guide bundled with "
    "Weave for use without a network. If a `mayaflux` skill is installed in this project, use that "
    f"instead. The current guide is {REPOSITORY}; the Weave skill's `SKILL.md` says how to fetch it."
)


def revision(checkout):
    try:
        commit = subprocess.run(["git", "-C", str(checkout), "rev-parse", "HEAD"],
                                capture_output=True, text=True, check=True).stdout.strip()
        dirty = subprocess.run(["git", "-C", str(checkout), "status", "--porcelain"],
                               capture_output=True, text=True, check=True).stdout.strip()
        return commit + (" with uncommitted changes" if dirty else "")
    except (subprocess.CalledProcessError, FileNotFoundError):
        return "unknown (not a git checkout, or no commit yet)"


def mark(path):
    text = path.read_text(encoding="utf-8")
    if path.suffix == ".md":
        if text.startswith("---\n"):
            end = text.index("\n---\n", 4) + 5
            text = text[:end] + "\n> " + BANNER + "\n" + text[end:]
        else:
            text = "> " + BANNER + "\n\n" + text
    elif path.suffix == ".py":
        lines = text.split("\n", 1)
        head = lines[0] + "\n" if lines[0].startswith("#!") else ""
        rest = lines[1] if head else text
        text = head + "# " + BANNER.replace("**", "") + "\n" + rest
    path.write_text(text, encoding="utf-8")


def main():
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    checkout = Path(sys.argv[1]).expanduser().resolve()
    source = checkout / "mayaflux"
    if not (source / "SKILL.md").is_file():
        raise SystemExit(f"{source} has no SKILL.md")
    target = Path(__file__).resolve().parent.parent / "resources/skills/mayaflux-weave/guide-snapshot"
    if target.exists():
        shutil.rmtree(target)
    shutil.copytree(source, target)
    for path in sorted(target.rglob("*")):
        if path.is_file():
            mark(path)
    (target / "SNAPSHOT.md").write_text(
        "# Snapshot of the MayaFlux autonomous guide\n\n"
        "**THIS COPY MAY LAG BEHIND THE GUIDE.** It ships inside Weave so the guide works without a network.\n\n"
        f"- Source: {REPOSITORY}\n"
        f"- Revision: {revision(checkout)}\n"
        f"- Copied: {date.today().isoformat()}\n\n"
        "Prefer an installed `mayaflux` skill, or fetch the current guide as the Weave skill's `SKILL.md` describes.\n\n"
        "Licence: the MayaFlux autonomous guide by MayaFlux contributors. Code blocks and `scripts/` are under "
        "the Zero-Clause BSD licence (0BSD); all other text is under Creative Commons Attribution-ShareAlike 4.0 "
        f"International (CC BY-SA 4.0, https://creativecommons.org/licenses/by-sa/4.0/). See {REPOSITORY} for the "
        "licence files. This snapshot adds a banner to each file and is otherwise unchanged.\n",
        encoding="utf-8")
    for path in sorted(target.rglob("*")):
        if path.is_file():
            print(path.relative_to(target.parent))


if __name__ == "__main__":
    main()
