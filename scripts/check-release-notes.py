#!/usr/bin/env python3
"""Check that the release notes name every switch that turned on by default since the last release.

The rules are in docs/releases/README.md, "What the notes must say". The `--help` text of the binaries under apps/
states each variable's default as a trailing `[default]` of its entry (an entry starts with four spaces and the
variable, and may go on over lines indented further). From it, at HEAD and at the last `v*` tag:

1. A switch (default `true`, `on` or `enforce`, or `false`, `off` or `report`) that is on at HEAD and was absent or not
   on at the tag is named, as its variable, in the notes being written.
2. A switch listed by several binaries is on in each, or off in each (other defaults, such as ports, may differ).
3. A variable that a file under apps/ reads only through `flag(get, "NAME")` (off unless set) or
   `flag_or(get, "NAME", true|false)` has that default in the help.
4. The notes being written are docs/releases/X.Y.Z.md when the workspace version X.Y.Z is not the version of the last
   tag, and docs/releases/unreleased.md otherwise. Every docs/releases/**/X.Y.Z.md names X.Y.Z in its first heading.

Usage:
    python3 scripts/check-release-notes.py [--release TAG]

Exit codes: 0 the notes are complete; 1 a rule is broken; 2 the last tag or the version cannot be found.
"""
import argparse
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
RELEASES = "docs/releases"
UNRELEASED = f"{RELEASES}/unreleased.md"
HELP_FILES = "apps/*/src/*.rs"

ON = {"true", "on", "enforce"}
OFF = {"false", "off", "report"}

ENTRY = re.compile(r"^ {4}(SAGAT_[A-Z0-9_]+)\b(.*)$")
CONTINUATION = re.compile(r"^ {6,}\S")
DEFAULT = re.compile(r"\[([^\[\]]*)\]\s*$")
FLAG = re.compile(r'\bflag\(\s*\w+\s*,\s*"(SAGAT_[A-Z0-9_]+)"\s*\)')
FLAG_OR = re.compile(r'\bflag_or\(\s*\w+\s*,\s*"(SAGAT_[A-Z0-9_]+)"\s*,\s*(true|false)\s*\)')
QUOTED = re.compile(r'"(SAGAT_[A-Z0-9_]+)"')
VERSION = re.compile(r'(?ms)^\[workspace\.package\].*?^version\s*=\s*"([^"]+)"')
NOTES_NAME = re.compile(r"^([0-9]+\.[0-9]+\.[0-9]+)\.md$")
HEADING = re.compile(r"(?m)^# (.+)$")


def git(*arguments):
    return subprocess.run(["git", "-C", str(ROOT), *arguments], check=True, capture_output=True, text=True).stdout


def last_release_tag():
    """The newest `v*` tag reachable from HEAD; on a commit a tag names (CI on the push of a tag), the one before."""
    exclude = [f"--exclude={tag}" for tag in git("tag", "--points-at", "HEAD").split()]
    result = subprocess.run(
        ["git", "-C", str(ROOT), "describe", "--tags", "--abbrev=0", "--match", "v[0-9]*", *exclude, "HEAD"],
        capture_output=True,
        text=True,
    )
    return result.stdout.strip() if result.returncode == 0 else None


def help_entries(text):
    """Map each variable listed in a help text to the defaults its entries state (None for an entry with none)."""
    found = {}
    name, last = None, ""

    def close():
        if name:
            stated = DEFAULT.search(last)
            found.setdefault(name, []).append(stated.group(1).strip() if stated else None)

    for line in text.splitlines():
        entry = ENTRY.match(line)
        if entry or not (name and CONTINUATION.match(line)):
            close()
            name, last = (entry.group(1), entry.group(2)) if entry else (None, "")
        else:
            last = line
    close()
    return found


def state(default):
    """`on`, `off`, or None when the default is not a switch's."""
    if default is None:
        return None
    word = default.split()[0].lower() if default.split() else ""
    return "on" if word in ON else "off" if word in OFF else None


def documented(files):
    """Map each variable to {default: [files]} over the help texts of `files` (path -> text)."""
    defaults = {}
    for path, text in sorted(files.items()):
        for name, stated in help_entries(text).items():
            for default in stated:
                defaults.setdefault(name, {}).setdefault(default, []).append(path)
    return defaults


def code_defaults(files):
    """Map each variable a file reads only through `flag`/`flag_or` to {(default, path)}."""
    found = {}
    for path, text in sorted(files.items()):
        direct = {name: "false" for name in FLAG.findall(text)}
        direct.update({name: default for name, default in FLAG_OR.findall(text)})
        for name, default in direct.items():
            calls = len(re.findall(r'\bflag(?:_or)?\(\s*\w+\s*,\s*"' + name + '"', text))
            if len(re.findall('"' + name + '"', text)) == calls:
                found.setdefault(name, set()).add((default, path))
    return found


def check(head, tagged, notes_path, notes, release_notes, version, tag):
    """Return the errors.

    `head` and `tagged` map the paths of HELP_FILES to their text at HEAD and at the tag; `notes` is the text of the
    notes being written (None when the file is missing); `release_notes` maps each docs/releases/**/X.Y.Z.md to its text.
    """
    errors = []
    now, before = documented(head), documented(tagged)

    for name, defaults in sorted(now.items()):
        switched = {state(d) for d in defaults if d is not None} - {None}
        if len(switched) > 1:
            places = "; ".join(f"[{d}] in {', '.join(defaults[d])}" for d in sorted(defaults, key=str) if state(d))
            errors.append(f"{name} is on in one binary and off in another: {places}")

    for name, reads in sorted(code_defaults(head).items()):
        stated = {d for d in now.get(name, {}) if d is not None}
        for default, path in sorted(reads):
            for help_default in sorted(stated):
                if state(help_default) != ("on" if default == "true" else "off"):
                    errors.append(f"{path}: {name} is {default} unless set; the help says [{help_default}]")

    if notes is None:
        errors.append(f"{notes_path} is missing: the workspace is at {version} and the last tag is {tag}")
    else:
        for name, defaults in sorted(now.items()):
            if not any(state(d) == "on" for d in defaults):
                continue
            if any(state(d) == "on" for d in before.get(name, {})):
                continue
            if not re.search(r"\b" + name + r"\b", notes):
                was = "absent" if name not in before else "not on (" + ", ".join(f"[{d}]" for d in before[name]) + ")"
                now_default = next(d for d in defaults if state(d) == "on")
                errors.append(f"{notes_path} does not name {name}: on by default now ([{now_default}]), {was} at {tag}")

    for path, text in sorted(release_notes.items()):
        number = Path(path).name.removesuffix(".md")
        heading = HEADING.search(text)
        if not heading or not re.search(r"(?<![0-9.])" + re.escape(number) + r"(?![0-9])", heading.group(1)):
            first = heading.group(1) if heading else "no heading"
            errors.append(f"{path}: its first heading does not name {number} ({first!r})")
    return errors


def read_tree(rev, pattern):
    """Map the paths that match `pattern` at `rev` (None for the working tree) to their text."""
    if rev is None:
        return {str(p.relative_to(ROOT)): p.read_text() for p in sorted(ROOT.glob(pattern))}
    paths = [p for p in git("ls-tree", "-r", "--name-only", rev).splitlines() if Path(p).match(pattern)]
    return {p: git("show", f"{rev}:{p}") for p in paths}


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--release", help="the release tag to compare with (default: the last v* tag of HEAD)")
    arguments = parser.parse_args(argv)

    tag = arguments.release or last_release_tag()
    if not tag:
        print("release notes: no v* tag is reachable from HEAD (is the history fetched?)")
        return 2
    found = VERSION.search((ROOT / "Cargo.toml").read_text())
    if not found:
        print("release notes: no version under [workspace.package] in Cargo.toml")
        return 2
    version = found.group(1)
    notes_path = UNRELEASED if version == tag.removeprefix("v") else f"{RELEASES}/{version}.md"
    notes_file = ROOT / notes_path
    release_notes = {
        str(p.relative_to(ROOT)): p.read_text()
        for p in sorted((ROOT / RELEASES).rglob("*.md"))
        if NOTES_NAME.match(p.name)
    }
    errors = check(
        read_tree(None, HELP_FILES),
        read_tree(tag, HELP_FILES),
        notes_path,
        notes_file.read_text() if notes_file.exists() else None,
        release_notes,
        version,
        tag,
    )
    for error in errors:
        print(f"release notes: {error}")
    if errors:
        return 1
    print(f"release notes: {notes_path} names every switch turned on since {tag}; {len(release_notes)} notes name "
          "their version")
    return 0


if __name__ == "__main__":
    sys.exit(main())
