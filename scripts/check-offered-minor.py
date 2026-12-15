#!/usr/bin/env python3
"""Check that the worker-protocol minor the server offers is the one sdks/SPEC.md states.

`PROTOCOL_MINOR` in crates/application/src/worker.rs is the newest minor of worker protocol 1 the server offers. A minor
above it can be defined, with its own `*_PROTOCOL_MINOR` constant, before the server reads everything it carries; a
compile-time assertion `PROTOCOL_MINOR < <that constant>` then stops a build that would offer it.

The checks, over the Rust sources under crates/ and the register of minors in sdks/SPEC.md:

1. `PROTOCOL_MINOR` is defined once, and sdks/SPEC.md states it once, in the line
   "**The minor this server offers is `1.N`**", with the same N.
2. Every `*_PROTOCOL_MINOR` constant has a row in the register (a row of one minor, or of a range "1.a to 1.b").
3. Every `*_PROTOCOL_MINOR` constant above the offered minor has its compile-time assertion.
4. Nowhere else does sdks/SPEC.md say that the server, or this build, offers another minor.

Usage:
    python3 scripts/check-offered-minor.py
"""
import argparse
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DOCUMENT = "sdks/SPEC.md"
SOURCES = "crates"
OFFERED = "PROTOCOL_MINOR"

CONSTANT = re.compile(r"(?m)^\s*(?:pub(?:\([a-z]+\))?\s+)?const\s+([A-Z_]*PROTOCOL_MINOR)\s*:\s*u32\s*=\s*([0-9]+)\s*;")
ASSERTION = re.compile(
    r"const\s+_\s*:\s*\(\)\s*=\s*assert!\(\s*(?:[a-z_]+::)*" + OFFERED + r"\s*<\s*(?:[a-z_]+::)*([A-Z_]+_PROTOCOL_MINOR)\b"
)
STATED = re.compile(r"\*\*The minor this server offers is `1\.([0-9]+)`\*\*")
ROW = re.compile(r"(?m)^\s*\|\s*1\.([0-9]+)(?:\s+to\s+1\.([0-9]+))?\s*\|")
CLAIM = re.compile(r"\b(?:[Tt]he server|[Tt]his build) offers (?:at most |up to )?`?1\.([0-9]+)")


def check(sources, document):
    """Return the errors: `sources` maps a path to the text of a Rust file, `document` is the text of sdks/SPEC.md."""
    errors = []
    constants = []
    guarded = set()
    for path, text in sorted(sources.items()):
        for match in CONSTANT.finditer(text):
            constants.append((match.group(1), int(match.group(2)), path))
        guarded.update(match.group(1) for match in ASSERTION.finditer(text))

    offered = [(value, path) for name, value, path in constants if name == OFFERED]
    if len(offered) != 1:
        places = ", ".join(path for _, path in offered)
        errors.append(f"{OFFERED} is defined {len(offered)} times under {SOURCES}/, not once{': ' + places if places else ''}")
    stated = STATED.findall(document)
    if len(stated) != 1:
        errors.append(f"{DOCUMENT} states \"**The minor this server offers is `1.N`**\" {len(stated)} times, not once")
    if len(offered) != 1 or len(stated) != 1:
        return errors
    minor, path = offered[0]
    if int(stated[0]) != minor:
        errors.append(f"{path}: the server offers 1.{minor}; {DOCUMENT} says 1.{stated[0]}")

    registered = set()
    for match in ROW.finditer(document):
        first = int(match.group(1))
        last = int(match.group(2) or first)
        registered.update(range(first, last + 1))
    for name, value, place in constants:
        if name == OFFERED:
            continue
        if value not in registered:
            errors.append(f"{place}: {name} is 1.{value}, which has no row in the register of minors of {DOCUMENT}")
        if value > minor and name not in guarded:
            errors.append(
                f"{place}: {name} is 1.{value}, above the offered 1.{minor}, and no "
                f"`const _: () = assert!({OFFERED} < {name}, ...)` stops a build that would offer it"
            )

    flat = re.sub(r"\s+", " ", document)
    for match in CLAIM.finditer(flat):
        if int(match.group(1)) != minor:
            errors.append(
                f"{DOCUMENT}: \"{match.group(0)}\" says elsewhere that the server offers 1.{match.group(1)}; "
                f"it offers 1.{minor}"
            )
    return errors


def read_sources(root):
    return {str(path.relative_to(root)): path.read_text() for path in sorted((root / SOURCES).rglob("*.rs"))}


def main():
    parser = argparse.ArgumentParser(description="Check that the offered worker-protocol minor is the one sdks/SPEC.md states.")
    parser.add_argument("--root", type=Path, default=ROOT, help="the repository (default: this one)")
    arguments = parser.parse_args()
    sources = read_sources(arguments.root)
    document = (arguments.root / DOCUMENT).read_text()
    errors = check(sources, document)
    for error in errors:
        print(f"error: {error}", file=sys.stderr)
    if errors:
        return 1
    count = sum(len(CONSTANT.findall(text)) for text in sources.values())
    minor = STATED.findall(document)[0]
    print(f"offered minor: 1.{minor}; {count} protocol-minor constants, each registered in {DOCUMENT}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
