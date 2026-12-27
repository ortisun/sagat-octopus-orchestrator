#!/usr/bin/env python3
"""Check that the PostgreSQL migrations can be applied in order to a database that is already upgraded.

`sqlx::migrate!` applies every pending migration in version order and records each one. It does not refuse a pending
version that sorts below one already applied: it applies it after the newer ones, so an upgraded database and a fresh
one end with different schemas. It does refuse to start when the text of an applied up migration has changed, or when an
applied version is missing from the binary.

The checks, for the migrations in crates/infra-postgres/migrations:

1. In the tree: every version has one name, and both its `.up.sql` and its `.down.sql`; no other file but README.md.
2. Against the last release tag (`v*` reachable from the head), every other release tag `vX.Y.Z` whose migrations the
   head holds in full (a hotfix merged forward whose tag `git describe` does not reach), and, with `--base`, against the
   base of a pull request:
   - every migration the reference holds is still there, with the same name and the same up migration;
   - every migration the reference does not hold sorts above the newest one it holds, except a hotfix merged forward
     (design 053, Requirement 053-009);
   - every migration the reference does not hold and that carries the hotfix header is proved, wherever it sorts.
3. The hotfix header is the line `-- hotfix: X.Y.Z`, first in the up file, or second after sqlx's `-- no-transaction`.
   `migrate` exempts a migration that carries it from its refusal of a pending version below the newest applied one,
   so the header is proved: both files are identical to the ones at tag `vX.Y.Z`, or, before that tag exists, `X.Y.Z`
   is the release CI names with `--hotfix-release`, or that `--hotfix-release-from-ci` reads from the event (only on a
   hotfix branch and on `main`). A header that does not
   name a version is an error. A proved file may sort below the newest migration of a reference only when that
   migration is not part of its release: a hotfix merged forward into `develop`, never the hotfix being made.

Usage:
    python3 scripts/check-migration-order.py                   # the working tree against the last release tag
    python3 scripts/check-migration-order.py --base origin/develop
    python3 scripts/check-migration-order.py --head HEAD --base HEAD^1   # CI, on the merge commit of a pull request
"""
import argparse
import hashlib
import json
import os
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DIRECTORY = "crates/infra-postgres/migrations"
FILE = re.compile(r"^(?P<version>[0-9]{14})_(?P<name>[a-z0-9_]+)\.(?P<direction>up|down)\.sql$")
IGNORED = {"README.md"}
WORKTREE = "WORKTREE"
HEADER = "-- hotfix: "
RELEASE = re.compile(r"\A([0-9]+\.[0-9]+\.[0-9]+)[ \t]*\Z")


class Migration:
    """One version: its name, and the blob id of each direction that exists."""

    def __init__(self, version, name):
        self.version = version
        self.name = name
        self.blobs = {}


def parse(files):
    """`files` maps a file name to its blob id. Returns the migrations by version and the errors of the tree."""
    migrations = {}
    errors = []
    for file_name in sorted(files):
        if file_name in IGNORED:
            continue
        match = FILE.match(file_name)
        if match is None:
            errors.append(
                f"{file_name}: not a migration file; the name must be <14 digits>_<lower_snake_name>.up.sql or .down.sql"
            )
            continue
        version = int(match["version"])
        migration = migrations.setdefault(version, Migration(version, match["name"]))
        if migration.name != match["name"]:
            error = (
                f"version {version} is used by two migrations, {migration.name} and {match['name']}; "
                "give the newer one a version above the newest on the base branch"
            )
            if error not in errors:
                errors.append(error)
            continue
        migration.blobs[match["direction"]] = files[file_name]
    for version, migration in sorted(migrations.items()):
        for direction in ("up", "down"):
            if direction not in migration.blobs:
                errors.append(f"{version}_{migration.name}: the {direction} migration is missing")
    return migrations, errors


def compare(reference, head, label, hotfixes=None):
    """Errors of `head` against `reference`, a tree an upgraded database may already have applied in full.

    `hotfixes` maps the version of each migration that carries the hotfix header to the set of migration versions of
    the release that proves it, or to the reason (a string) it is not proved."""
    hotfixes = hotfixes or {}
    errors = []
    if not reference:
        return errors
    newest = max(reference)
    for version, old in sorted(reference.items()):
        new = head.get(version)
        if new is None:
            errors.append(
                f"{version}_{old.name}: present at {label} and missing here; a database that applied it would refuse "
                "to start"
            )
        elif new.name != old.name:
            errors.append(f"{version}: named {old.name} at {label} and {new.name} here; a migration is never renamed")
        elif "up" in old.blobs and new.blobs.get("up") != old.blobs["up"]:
            errors.append(
                f"{version}_{old.name}.up.sql: changed since {label}; a database that applied it would refuse to "
                "start (its checksum differs), so write a new migration instead"
            )
    for version, migration in sorted(head.items()):
        if version in reference:
            continue
        proof = hotfixes.get(version)
        if isinstance(proof, str):
            errors.append(
                f"{version}_{migration.name}: new since {label} with a hotfix header that is not proved: {proof}; "
                "migrate would apply it below newer migrations without a word"
            )
            continue
        # a hotfix merged forward may sort below a migration its release does not hold, never below one it does
        if version < newest and (proof is None or newest in proof):
            errors.append(
                f"{version}_{migration.name}: sorts below {newest}, the newest migration at {label}; a database "
                f"upgraded to {label} would apply it after newer ones. Give it a version above {newest}"
            )
    return errors


def git(*arguments):
    return subprocess.run(["git", "-C", str(ROOT), *arguments], check=True, capture_output=True, text=True).stdout


def files_at(revision):
    """The migration files of a commit, or of the working tree, as a map of file name to blob id."""
    if revision == WORKTREE:
        paths = sorted(p for p in (ROOT / DIRECTORY).iterdir() if p.is_file())
        if not paths:
            return {}
        blobs = git("hash-object", "--", *(str(p) for p in paths)).split()
        return {p.name: blob for p, blob in zip(paths, blobs)}
    files = {}
    for line in git("ls-tree", revision, "--", f"{DIRECTORY}/").splitlines():
        meta, path = line.split("\t", 1)
        _, kind, blob = meta.split()
        if kind == "blob":
            files[Path(path).name] = blob
    return files


def text_at(revision, path):
    """The text of a file at a commit, or in the working tree, with its line endings as they are (as sqlx reads it)."""
    if revision == WORKTREE:
        with open(ROOT / path, encoding="utf-8", newline="") as file:
            return file.read()
    shown = subprocess.run(["git", "-C", str(ROOT), "show", f"{revision}:{path}"], check=True, capture_output=True)
    return shown.stdout.decode("utf-8")


def hotfix_release(text):
    """For an up file: None without the hotfix header, else the release it names, or "" when it names none."""
    first, _, rest = text.partition("\n")
    line = rest.partition("\n")[0] if first.rstrip("\r") == "-- no-transaction" else first
    if not line.startswith(HEADER):
        return None
    named = RELEASE.match(line[len(HEADER):].rstrip("\r"))
    return named[1] if named else ""


def tag_exists(tag):
    found = subprocess.run(
        ["git", "-C", str(ROOT), "rev-parse", "--verify", "--quiet", f"refs/tags/{tag}"], capture_output=True
    )
    return found.returncode == 0


def hotfix_status(revision, migrations, unreleased=None):
    """For each migration that carries the hotfix header: the set of migration versions of the release that proves it,
    or the reason (a string) it is not proved. `unreleased` is the hotfix release being made, before its tag exists;
    its migrations are those of the head. Also the errors of up files that cannot be read as UTF-8."""
    status, errors = {}, []
    for version, migration in sorted(migrations.items()):
        name = f"{version}_{migration.name}.up.sql"
        try:
            release = hotfix_release(text_at(revision, f"{DIRECTORY}/{name}"))
        except UnicodeDecodeError:
            errors.append(f"{name}: not UTF-8 text")
            continue
        if release is None:
            continue
        if release == "":
            status[version] = "the header must be `-- hotfix: X.Y.Z` and nothing else on its line"
            continue
        tag = f"v{release}"
        if not tag_exists(tag):
            if release == unreleased:
                status[version] = set(migrations)
            else:
                status[version] = f"its header names {release}, which has no tag {tag} and is not the hotfix being made"
            continue
        released, _ = parse(files_at(tag))
        there = released.get(version)
        if there is None or there.name != migration.name or there.blobs != migration.blobs:
            status[version] = f"its files are not identical to the ones at {tag}"
        else:
            status[version] = set(released)
    return status, errors


RELEASE_TAG = re.compile(r"\Av[0-9]+\.[0-9]+\.[0-9]+\Z")
HOTFIX_BRANCH = re.compile(r"\Ahotfix/([0-9]+\.[0-9]+\.[0-9]+)\Z")


def hotfix_release_for_ci(event, ref, head_ref, base_ref, main_version):
    """The hotfix release being made, as CI may name it: a pull request from hotfix/X.Y.Z into main, a push to
    hotfix/X.Y.Z, or a push to main (protected, so its workspace version, `main_version()`, is reviewed). None for
    anything else: a pull request into develop or a release branch, a release branch, a tag, a manual run."""
    if event == "pull_request":
        named = HOTFIX_BRANCH.match(head_ref or "")
        return named[1] if named and base_ref == "main" else None
    if event == "push" and (ref or "").startswith("refs/heads/"):
        branch = ref[len("refs/heads/"):]
        named = HOTFIX_BRANCH.match(branch)
        if named:
            return named[1]
        if branch == "main":
            return main_version()
    return None


def workspace_version():
    """The version every release file states, or the error of scripts/release-version.sh."""
    found = subprocess.run(["bash", str(ROOT / "scripts" / "release-version.sh")], capture_output=True, text=True)
    if found.returncode != 0:
        raise SystemExit(f"migration order: scripts/release-version.sh failed: {found.stdout}{found.stderr}")
    return found.stdout.strip()


def merged_releases(head):
    """The release tags `vX.Y.Z` whose migrations `head` holds in full, under the same names."""
    merged = []
    for tag in sorted(git("tag", "--list", "v*").split()):
        if not RELEASE_TAG.match(tag):
            continue
        released, _ = parse(files_at(tag))
        if released and all(head.get(v) is not None and head[v].name == m.name for v, m in released.items()):
            merged.append(tag)
    return merged


def references_for(head, revision, release, base):
    """What `head` (the migrations of `revision`) is compared with: `release`, or the last release tag and every other
    release whose migrations it holds in full; then `base`."""
    references = []
    if release:
        references.append(release)
    else:
        last = last_release_tag(revision)
        if last:
            references.append(last)
        references.extend(tag for tag in merged_releases(head) if tag not in references)
    if base:
        references.append(base)
    return references


def last_release_tag(head):
    """The newest `v*` tag reachable from the head. When the head is a commit that a tag names (CI on the push of a
    tag), the tag before it: comparing a release with itself proves nothing."""
    revision = "HEAD" if head == WORKTREE else head
    exclude = [] if head == WORKTREE else [f"--exclude={tag}" for tag in git("tag", "--points-at", revision).split()]
    result = subprocess.run(
        ["git", "-C", str(ROOT), "describe", "--tags", "--abbrev=0", "--match", "v[0-9]*", *exclude, revision],
        capture_output=True,
        text=True,
    )
    return result.stdout.strip() if result.returncode == 0 else None


def check_inventory(text, revision, head, hotfixes):
    """Compare an ordered, read-only SQLx export without echoing untrusted input."""
    try:
        inventory = json.loads(text)
    except (ValueError, RecursionError):
        return ["database inventory: invalid JSON"]
    if not isinstance(inventory, dict) or set(inventory) != {"total", "rows"}:
        return ["database inventory: expected total and rows"]
    rows = inventory["rows"]
    if (not isinstance(rows, list) or not rows or type(inventory["total"]) is not int
            or inventory["total"] != len(rows)):
        return ["database inventory: empty or inconsistent row count"]
    applied = {}
    previous = 0
    for index, row in enumerate(rows, 1):
        if not isinstance(row, list) or len(row) != 3:
            return [f"database inventory: invalid row {index}"]
        version, success, checksum = row
        if type(version) is not int or version <= previous or version not in head:
            return [f"database inventory: unknown, duplicate or unordered version at row {index}"]
        if success is not True:
            return [f"database inventory: unsuccessful migration {version}"]
        migration = head[version]
        sql = text_at(revision, f"{DIRECTORY}/{version}_{migration.name}.up.sql")
        if checksum != hashlib.sha384(sql.encode("utf-8")).hexdigest():
            return [f"database inventory: checksum differs for migration {version}"]
        applied[version] = migration
        previous = version
    return compare(applied, head, "the database", hotfixes)


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--head", default=WORKTREE, help="the commit to check (default: the working tree)")
    parser.add_argument("--base", help="the base of a pull request: the newest commit of the branch it merges into")
    parser.add_argument("--applied", type=Path, help="read a database inventory as described in the control plane runbook")
    parser.add_argument("--release", help="the release tag to compare with (default: the last v* tag of the head)")
    parser.add_argument(
        "--hotfix-release",
        help="X.Y.Z, the hotfix release being made, whose tag does not exist yet",
    )
    parser.add_argument(
        "--hotfix-release-from-ci",
        action="store_true",
        help="read the hotfix release being made from GITHUB_EVENT_NAME, GITHUB_REF, GITHUB_HEAD_REF, GITHUB_BASE_REF",
    )
    arguments = parser.parse_args(argv)

    unreleased = arguments.hotfix_release
    if arguments.hotfix_release_from_ci:
        unreleased = hotfix_release_for_ci(
            os.environ.get("GITHUB_EVENT_NAME"),
            os.environ.get("GITHUB_REF"),
            os.environ.get("GITHUB_HEAD_REF"),
            os.environ.get("GITHUB_BASE_REF"),
            workspace_version,
        )
        print(f"migration order: the hotfix release being made: {unreleased or 'none'}")
    head, errors = parse(files_at(arguments.head))
    hotfixes, unreadable = hotfix_status(arguments.head, head, unreleased)
    errors.extend(unreadable)
    references = references_for(head, arguments.head, arguments.release, arguments.base)
    if not references or references[0] == arguments.base:
        print("migration order: no release tag is reachable from the head; only the base is compared")
    for reference in references:
        # A reference with defects of its own is not this change's fault: compare with the part that parses.
        migrations, _ = parse(files_at(reference))
        errors.extend(compare(migrations, head, reference, hotfixes))

    if arguments.applied and not errors:
        try:
            inventory = arguments.applied.read_text(encoding="utf-8")
        except (OSError, UnicodeError):
            errors.append("database inventory: cannot read a UTF-8 export")
        else:
            errors.extend(check_inventory(inventory, arguments.head, head, hotfixes))
            if not errors:
                print(f"database inventory: {json.loads(inventory)['total']} applied migrations match")
    for error in errors:
        print(error)
    if errors:
        print(f"migration order: {len(errors)} error(s)")
        return 1
    compared = ", ".join(references) or "nothing"
    print(f"migration order: {len(head)} migrations, newest {max(head) if head else '-'}; compared with {compared}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
