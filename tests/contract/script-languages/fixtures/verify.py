#!/usr/bin/env python3
"""Verify the Feature 023 rejection fixtures without product dependencies."""

from __future__ import annotations

import json
import struct
import sys
import tomllib
from pathlib import Path


ROOT = Path(__file__).parent


def load_json(relative: str) -> object:
    return json.loads((ROOT / relative).read_text(encoding="utf-8"))


def require(condition: bool, message: str) -> None:
    if not condition:
        raise AssertionError(message)


def main() -> int:
    cases = load_json("cases.json")
    require(isinstance(cases, list), "cases.json must be an array")
    paths = [case["path"] for case in cases]
    require(len(paths) == len(set(paths)), "fixture paths must be unique")
    for relative in paths:
        require((ROOT / relative).is_file(), f"missing fixture: {relative}")
    for relative in {case["catalog"] for case in cases if "catalog" in case}:
        require((ROOT / relative).is_file(), f"missing fixture catalog: {relative}")
    rust_catalog = load_json("catalog/rust.json")
    php_catalog = load_json("catalog/php.json")
    require(
        {entry["name"] for entry in rust_catalog["entries"]}
        == {"approved", "dependency"},
        "Rust fixture catalog drifted",
    )
    require(
        {entry["name"] for entry in php_catalog["entries"]}
        == {"fixture/approved", "fixture/dependency"},
        "PHP fixture catalog drifted",
    )

    bundle_cases = {
        case["reason"]: case for case in cases if case["kind"] == "bundle-v4"
    }
    require(
        set(bundle_cases)
        == {
            "dot-segment",
            "dot-dot-segment",
            "too-many-segments",
            "path-too-long",
            "case-collision",
            "too-many-files",
            "decoded-content-too-large",
            "nul-content",
            "missing-composer-autoload",
            "wrong-entry",
            "wrong-language",
        },
        "bundle-v4 rejection inventory drifted",
    )
    for case in bundle_cases.values():
        bundle = load_json(case["path"])
        require(bundle["v"] == 4, f"{case['path']} is not bundle v4")

    dot_segment = load_json(bundle_cases["dot-segment"]["path"])
    require(
        "vendor/./Thing.php" in dot_segment["files"],
        "dot-segment is not the named case",
    )
    dot_dot = load_json(bundle_cases["dot-dot-segment"]["path"])
    require(
        "vendor/../Thing.php" in dot_dot["files"],
        "dot-dot-segment is not the named case",
    )
    segments = load_json(bundle_cases["too-many-segments"]["path"])
    require(
        max(name.count("/") + 1 for name in segments["files"]) == 11,
        "segment case must have 11",
    )
    long_path = load_json(bundle_cases["path-too-long"]["path"])
    require(
        max(len(name.encode("utf-8")) for name in long_path["files"]) == 256,
        "long path must be 256 bytes",
    )
    collision = load_json(bundle_cases["case-collision"]["path"])
    folded = [name.casefold() for name in collision["files"]]
    require(len(folded) != len(set(folded)), "case-collision has no folded duplicate")

    too_many = load_json(bundle_cases["too-many-files"]["path"])
    require(len(too_many["files"]) == 1_025, "too-many-files must carry 1,025 files")
    too_large = load_json(bundle_cases["decoded-content-too-large"]["path"])
    require(
        sum(len(value.encode("utf-8")) for value in too_large["files"].values())
        == 1_400 * 1_024 + 1,
        "decoded-content-too-large must exceed the ceiling by one byte",
    )
    nul = load_json(bundle_cases["nul-content"]["path"])
    require(
        any("\0" in value for value in nul["files"].values()), "nul-content has no NUL"
    )
    no_autoload = load_json(bundle_cases["missing-composer-autoload"]["path"])
    require(
        no_autoload["lockDigest"] and "vendor/autoload.php" not in no_autoload["files"],
        "autoload case drifted",
    )
    wrong_entry = load_json(bundle_cases["wrong-entry"]["path"])
    require(
        wrong_entry["entry"] == "index.php" and "index.php" in wrong_entry["files"],
        "entry case drifted",
    )
    wrong_language = load_json(bundle_cases["wrong-language"]["path"])
    require(wrong_language["language"] == "bash", "language case drifted")

    elf_cases = [case for case in cases if case["kind"] == "elf"]
    require(
        {case["reason"] for case in elf_cases}
        == {
            "static-pie",
            "interpreter",
            "wrong-machine",
            "writable-executable-segment",
            "executable-stack",
        },
        "ELF rejection inventory drifted",
    )
    elf_by_reason: dict[str, tuple[bytes, list[tuple[int, int]]]] = {}
    for case in elf_cases:
        image = (ROOT / case["path"]).read_bytes()
        require(image[:4] == b"\x7fELF", f"{case['path']} has no ELF magic")
        require(
            struct.unpack_from("<H", image, 16)[0] in {2, 3},
            f"{case['path']} has no ELF type",
        )
        program_offset = struct.unpack_from("<Q", image, 32)[0]
        program_width = struct.unpack_from("<H", image, 54)[0]
        program_count = struct.unpack_from("<H", image, 56)[0]
        programs = [
            (
                struct.unpack_from("<I", image, program_offset + index * program_width)[
                    0
                ],
                struct.unpack_from(
                    "<I", image, program_offset + index * program_width + 4
                )[0],
            )
            for index in range(program_count)
        ]
        elf_by_reason[case["reason"]] = (image, programs)
    require(
        struct.unpack_from("<H", elf_by_reason["static-pie"][0], 16)[0] == 3,
        "static PIE must be ET_DYN",
    )
    require(
        any(kind == 3 for kind, _ in elf_by_reason["interpreter"][1]),
        "interpreter case needs PT_INTERP",
    )
    require(
        struct.unpack_from("<H", elf_by_reason["wrong-machine"][0], 18)[0] == 183,
        "wrong machine must be ARM64",
    )
    require(
        any(
            kind == 1 and flags & 3 == 3
            for kind, flags in elf_by_reason["writable-executable-segment"][1]
        ),
        "writable-executable case needs a W+X PT_LOAD",
    )
    require(
        any(
            kind == 0x6474E551 and flags & 1
            for kind, flags in elf_by_reason["executable-stack"][1]
        ),
        "executable-stack case needs executable PT_GNU_STACK",
    )

    cargo_cases = {case["reason"] for case in cases if case["kind"] == "cargo-lock"}
    require(
        cargo_cases
        == {
            "unknown-package",
            "checksum-mismatch",
            "missing-closure-member",
            "extra-root",
            "lock-version-3",
        },
        "Cargo.lock rejection inventory drifted",
    )
    cargo_by_reason = {
        case["reason"]: tomllib.loads((ROOT / case["path"]).read_text(encoding="utf-8"))
        for case in cases
        if case["kind"] == "cargo-lock"
    }
    require(
        cargo_by_reason["lock-version-3"]["version"] == 3,
        "Cargo lock version case drifted",
    )
    require(
        any(
            package["name"] == "unknown"
            for package in cargo_by_reason["unknown-package"]["package"]
        ),
        "Cargo unknown package case drifted",
    )
    require(
        next(
            package
            for package in cargo_by_reason["checksum-mismatch"]["package"]
            if package["name"] == "approved"
        )["checksum"]
        == "f" * 64,
        "Cargo checksum case drifted",
    )
    require(
        not any(
            package["name"] == "dependency"
            for package in cargo_by_reason["missing-closure-member"]["package"]
        ),
        "Cargo missing closure case drifted",
    )
    require(
        sum(
            "source" not in package
            for package in cargo_by_reason["extra-root"]["package"]
        )
        == 2,
        "Cargo extra root case must have two source-free packages",
    )
    composer_cases = {
        case["reason"] for case in cases if case["kind"] == "composer-lock"
    }
    require(
        composer_cases
        == {
            "unknown-package",
            "reference-mismatch",
            "missing-closure-member",
            "packages-dev",
            "composer-plugin",
        },
        "composer.lock rejection inventory drifted",
    )
    composer_by_reason = {
        case["reason"]: load_json(case["path"])
        for case in cases
        if case["kind"] == "composer-lock"
    }
    require(
        composer_by_reason["unknown-package"]["packages"][0]["name"]
        == "fixture/unknown",
        "Composer unknown case drifted",
    )
    require(
        composer_by_reason["reference-mismatch"]["packages"][0]["dist"]["reference"]
        == "f" * 40,
        "Composer reference case drifted",
    )
    require(
        composer_by_reason["missing-closure-member"]["packages"][0]["require"]
        == {"fixture/dependency": "1.0.0"}
        and len(composer_by_reason["missing-closure-member"]["packages"]) == 1,
        "Composer missing closure case drifted",
    )
    require(
        bool(composer_by_reason["packages-dev"]["packages-dev"]),
        "Composer packages-dev case drifted",
    )
    require(
        composer_by_reason["composer-plugin"]["packages"][0]["type"]
        == "composer-plugin",
        "Composer plugin case drifted",
    )
    print(f"verified {len(cases)} Feature 023 rejection fixtures")
    return 0


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except (AssertionError, KeyError, OSError, ValueError) as error:
        print(f"fixture verification failed: {error}", file=sys.stderr)
        raise SystemExit(1)
