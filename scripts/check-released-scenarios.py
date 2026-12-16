#!/usr/bin/env python3
"""Check that every change to what the conformance suite asked of the last release is declared.

CI plays the SDKs of the last release against today's scenarios and golden files (test-released-sdk-compat.sh). When
one of those files changed with the server, an old SDK that merely follows the server passes, although a worker that
relied on the old answer is broken. So tests/contract/sdk-conformance/released/<tag>.json declares each scenario and
golden file that the release had and that is different now, with the reason (README.md of that folder's parent,
"The SDKs of the last release"):

1. A file of the release that is missing or different today is listed in `changedFiles`, with the git blob id of
   today's file (null when it is gone). A later change to the same file has another id, and is declared again.
2. A golden result that differs only by fields of `absentFields` in its observations needs no entry: they declare it.
3. An entry for a file that did not change, or that the release did not have, is an error.

Usage:
    python3 scripts/check-released-scenarios.py [--release TAG]

Exit codes: 0 every change is declared; 1 a rule is broken; 2 the last tag cannot be found.
"""
import argparse
import hashlib
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SUITE = "tests/contract/sdk-conformance"
FOLDERS = ("scenarios", "expected")


def git(*arguments):
    return subprocess.run(["git", "-C", str(ROOT), *arguments], check=True, capture_output=True).stdout


def last_release_tag():
    """The newest `v*` release tag reachable from HEAD; on a commit a tag names, the one before."""
    exclude = [f"--exclude={tag}" for tag in git("tag", "--points-at", "HEAD").decode().split()]
    result = subprocess.run(
        ["git", "-C", str(ROOT), "describe", "--tags", "--abbrev=0", "--match", "v[0-9]*", "--exclude", "*-*",
         *exclude, "HEAD"], capture_output=True, text=True)
    return result.stdout.strip() if result.returncode == 0 else None


def blob_id(content):
    """The id git gives a file with this content, as `git hash-object` prints it."""
    return hashlib.sha1(b"blob %d\0" % len(content) + content).hexdigest()


def without_new_fields(now, then, fields):
    """`now` without the fields that `then` does not have in the same place."""
    if isinstance(now, dict) and isinstance(then, dict):
        return {key: without_new_fields(value, then.get(key), fields) for key, value in now.items()
                if key in then or key not in fields}
    if isinstance(now, list) and isinstance(then, list) and len(now) == len(then):
        return [without_new_fields(a, b, fields) for a, b in zip(now, then)]
    return now


def only_declared_fields(name, then, now, declared):
    """Whether a golden result differs only by fields that `absentFields` declares for its scenario."""
    folder, _, file = name.partition("/")
    scenario = file.removesuffix(".json")
    fields = {entry["field"] for entry in declared.get("absentFields", []) if scenario in entry["scenarios"]}
    if folder != "expected" or not fields:
        return False
    then, now = json.loads(then), json.loads(now)
    if "observations" not in then or "observations" not in now:
        return False
    now["observations"] = without_new_fields(now["observations"], then["observations"], fields)
    # Compared as text: to Python false equals 0, and 1 equals 1.0.
    return json.dumps(then, sort_keys=True) == json.dumps(now, sort_keys=True)


def check(then, now, declared, release):
    """The errors, given the suite's files of the release and of today (name -> bytes) and the release's file."""
    errors, listed = [], {}
    for entry in declared.get("changedFiles", []):
        if not entry.get("reason", "").strip():
            errors.append(f"released/{release}.json: an entry of changedFiles has no reason")
        for name, identity in entry["files"].items():
            if name in listed:
                errors.append(f"released/{release}.json lists {name} twice")
            listed[name] = identity
    for name in sorted(then):
        if then[name] == now.get(name):
            continue
        if name in now and only_declared_fields(name, then[name], now[name], declared):
            continue
        identity = blob_id(now[name]) if name in now else None
        if name not in listed:
            errors.append(
                f"{SUITE}/{name} is not what {release} had, and released/{release}.json does not say why. Read "
                f"`git diff {release} -- {SUITE}/{name}`: if a worker of {release} can notice, it is a breaking change "
                f"for the release notes. Then declare it in changedFiles with {json.dumps(identity)}")
        elif listed.pop(name) != identity:
            errors.append(
                f"{SUITE}/{name} changed again since released/{release}.json declared it: read "
                f"`git diff {release} -- {SUITE}/{name}`, then set {json.dumps(identity)} and review the reason")
    for name in sorted(listed):
        if name not in then or then[name] == now.get(name) or only_declared_fields(name, then[name], now[name], declared):
            errors.append(f"released/{release}.json lists {name}, which needs no entry: remove it")
    return errors


def files_of_release(release):
    names = git("ls-tree", "-r", "--name-only", release, "--", *(f"{SUITE}/{folder}" for folder in FOLDERS))
    return {name.removeprefix(f"{SUITE}/"): git("show", f"{release}:{name}") for name in names.decode().splitlines()}


def files_of_today():
    suite = ROOT / SUITE
    return {str(path.relative_to(suite)): path.read_bytes() for folder in FOLDERS
            for path in (suite / folder).rglob("*") if path.is_file()}


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--release", help="the release tag to compare with (default: the last v* tag of HEAD)")
    arguments = parser.parse_args(argv)
    release = arguments.release or last_release_tag()
    if not release:
        print("released scenarios: no v* tag is reachable from HEAD (is the history fetched?)")
        return 2
    then = files_of_release(release)
    if not then:
        print(f"released scenarios: {release} has no conformance scenarios")
        return 2
    path = ROOT / SUITE / "released" / f"{release}.json"
    declared = json.loads(path.read_text()) if path.exists() else {}
    errors = check(then, files_of_today(), declared, release)
    for error in errors:
        print(f"released scenarios: {error}")
    if not errors:
        print(f"released scenarios: {len(then)} files of {release}, every change declared")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
