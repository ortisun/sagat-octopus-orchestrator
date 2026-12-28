#!/usr/bin/env python3
"""SessionStart: tell the agent where it is, so it does not rebuild what a sibling session already built.

Branch names are untrusted: only plain names are printed.
"""
import os
import re
import shutil
import subprocess

PLAIN_NAME = re.compile(r"[A-Za-z0-9._/-]{1,80}")
FEATURE_NAME = re.compile(r"(?:origin/)?feature/[0-9]{3}-[a-z0-9-]{1,40}")


def git(*args: str) -> str:
    try:
        return subprocess.run(["git", *args], capture_output=True, text=True, timeout=10).stdout.strip()
    except Exception:
        return ""


def other_branches(branch: str, number: str) -> list:
    names = []
    for name in git("branch", "-a", "--format=%(refname:short)").splitlines():
        if number not in name or not FEATURE_NAME.fullmatch(name):
            continue
        name = name.removeprefix("origin/")
        if name != branch and name not in names:
            names.append(name)
    return names


lines = []
branch = git("rev-parse", "--abbrev-ref", "HEAD")
if branch:
    shown = branch if PLAIN_NAME.fullmatch(branch) else "(unusual name)"
    lines.append(f"Branch: {shown}" + ("  (protected: cut a branch before committing)" if branch in ("main", "develop") else ""))
    match = re.match(r"feature/([0-9]{3})-", branch)
    if match:
        others = other_branches(branch, match.group(1))
        if others:
            lines.append(f"Other branches mention {match.group(1)}: {', '.join(others[:6])}"
                         + (" ..." if len(others) > 6 else "") + " — check they are not the same work (git worktree list).")
behind = git("rev-list", "--count", "HEAD..origin/develop")
if branch == "develop" and behind.isdigit() and int(behind) > 0:
    lines.append(f"This checkout is {behind} commits behind origin/develop: run `git pull --ff-only` before reading it.")
free = shutil.disk_usage(os.path.expanduser("~")).free / 2**30
if free < 20:
    lines.append(f"Disk: only {free:.0f} GiB free. Use a private CARGO_TARGET_DIR and do not start parallel builds.")
if lines:
    print("\n".join(lines))
