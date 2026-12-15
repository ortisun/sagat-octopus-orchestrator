#!/usr/bin/env python3
"""Check that the PostgreSQL migrations can be applied in order to a database that is already upgraded.

`sqlx::migrate!` applies every pending migration in version order and records each one. It does not refuse a pending
version that sorts below one already applied: it applies it after the newer ones, so an upgraded database and a fresh
one end with different schemas. It does refuse to start when the text of an applied up migration has changed, or when an
applied version is missing from the binary.

The checks, for the migrations in crates/infra-postgres/migrations:

1. In the tree: every version has one name, and both its `.up.sql` and its `.down.sql`; no other file but README.md.
2. Against the last release tag (`v*` reachable from the head) and, with `--base`, against the base of a pull request:
   - every migration the reference holds is still there, with the same name and the same up migration;
   - every migration the reference does not hold sorts above the newest one it holds, except a hotfix merged forward
     (design 053, Requirement 053-009): its up file starts with `-- hotfix: X.Y.Z`, and both its files are identical
     to the ones at tag `vX.Y.Z`. `migrate` exempts the same header from its own refusal of a pending version below
     the newest applied one, so the header is admitted only on such a file.

Usage:
    python3 scripts/check-migration-order.py                   # the working tree against the last release tag
    python3 scripts/check-migration-order.py --base origin/develop
    python3 scripts/check-migration-order.py --head HEAD --base HEAD^1   # CI, on the merge commit of a pull request
"""
import argparse
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DIRECTORY = "crates/infra-postgres/migrations"
FILE = re.compile(r"^(?P<version>[0-9]{14})_(?P<name>[a-z0-9_]+)\.(?P<direction>up|down)\.sql$")
IGNORED = {"README.md"}
WORKTREE = "WORKTREE"
HOTFIX = re.compile(r"\A-- hotfix: ([0-9]+\.[0-9]+\.[0-9]+)[ \t]*\r?$", re.MULTILINE)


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

    `hotfixes` maps the version of each migration whose up file has the hotfix header to None when it is identical to
    the one at its release's tag, or to the reason it is not."""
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
        if version not in reference and version < newest:
            if version in hotfixes:
                if hotfixes[version] is not None:
                    errors.append(
                        f"{version}_{migration.name}: sorts below {newest}, the newest migration at {label}, and its "
                        f"hotfix header is not proved: {hotfixes[version]}"
                    )
                continue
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


def up_text(revision, migration):
    """The text of a migration's up file at a commit, or in the working tree."""
    name = f"{migration.version}_{migration.name}.up.sql"
    if revision == WORKTREE:
        return (ROOT / DIRECTORY / name).read_text()
    return git("show", f"{revision}:{DIRECTORY}/{name}")


def hotfix_status(revision, migrations):
    """For each migration whose up file starts with `-- hotfix: X.Y.Z`: None when its up and down files are identical
    to the ones at tag `vX.Y.Z`, or the reason they are not."""
    status = {}
    for version, migration in sorted(migrations.items()):
        header = HOTFIX.match(up_text(revision, migration))
        if header is None:
            continue
        tag = f"v{header[1]}"
        exists = subprocess.run(
            ["git", "-C", str(ROOT), "rev-parse", "--verify", "--quiet", f"refs/tags/{tag}"], capture_output=True
        )
        if exists.returncode != 0:
            status[version] = f"its header names {header[1]}, and there is no tag {tag}"
            continue
        released, _ = parse(files_at(tag))
        there = released.get(version)
        if there is None or there.name != migration.name or there.blobs != migration.blobs:
            status[version] = f"its files are not identical to the ones at {tag}"
        else:
            status[version] = None
    return status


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


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--head", default=WORKTREE, help="the commit to check (default: the working tree)")
    parser.add_argument("--base", help="the base of a pull request: the newest commit of the branch it merges into")
    parser.add_argument("--release", help="the release tag to compare with (default: the last v* tag of the head)")
    arguments = parser.parse_args(argv)

    head, errors = parse(files_at(arguments.head))
    hotfixes = hotfix_status(arguments.head, head)
    references = []
    release = arguments.release or last_release_tag(arguments.head)
    if release:
        references.append(release)
    else:
        print("migration order: no release tag is reachable from the head; only the base is compared")
    if arguments.base:
        references.append(arguments.base)
    for reference in references:
        # A reference with defects of its own is not this change's fault: compare with the part that parses.
        migrations, _ = parse(files_at(reference))
        errors.extend(compare(migrations, head, reference, hotfixes))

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
