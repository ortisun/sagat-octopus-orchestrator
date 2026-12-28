#!/usr/bin/env python3
"""Generate the bounded rejection corpus specified by Task 023-003."""

from __future__ import annotations

import json
import struct
from pathlib import Path


ROOT = Path(__file__).parent
POLICY = (
    "v1;memory=268435456;cpu=1000;wall=30;pids=64;"
    "output=65536;scratch=33554432;egress=none"
)
SHA256 = "sha256:" + "0" * 64
CRATES_SOURCE = "registry+https://github.com/rust-lang/crates.io-index"


def write_text(relative: str, value: str) -> None:
    path = ROOT / relative
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(value, encoding="utf-8", newline="\n")


def write_json(relative: str, value: object) -> None:
    write_text(
        relative, json.dumps(value, sort_keys=True, separators=(",", ":")) + "\n"
    )


def php_bundle(
    files: dict[str, str] | None = None, **changes: object
) -> dict[str, object]:
    value: dict[str, object] = {
        "entry": "main.php",
        "files": files or {"main.php": "<?php return null;\n"},
        "inputSchema": None,
        "language": "php",
        "lockDigest": None,
        "outputSchema": None,
        "policy": POLICY,
        "runtimeCatalog": None,
        "v": 4,
    }
    value.update(changes)
    return value


def elf(
    *,
    elf_type: int = 2,
    machine: int = 62,
    load_flags: int = 5,
    stack_flags: int = 6,
    interpreter: bool = False,
) -> bytes:
    program_count = 3 if interpreter else 2
    data_offset = 64 + 56 * program_count
    header = bytearray(64)
    header[:16] = b"\x7fELF\x02\x01\x01\0\0\0\0\0\0\0\0\0"
    struct.pack_into(
        "<HHIQQQIHHHHHH",
        header,
        16,
        elf_type,
        machine,
        1,
        0x400000,
        64,
        0,
        0,
        64,
        56,
        program_count,
        0,
        0,
        0,
    )

    def program(kind: int, flags: int, offset: int, address: int, size: int) -> bytes:
        return struct.pack(
            "<IIQQQQQQ", kind, flags, offset, address, address, size, size, 0x1000
        )

    programs = [program(1, load_flags, data_offset, 0x400000, 1)]
    if interpreter:
        programs.append(program(3, 4, data_offset, 0x500000, 1))
    programs.append(program(0x6474E551, stack_flags, 0, 0, 0))
    return bytes(header) + b"".join(programs) + b"\xc3"


def cargo_package(
    name: str,
    version: str,
    *,
    checksum: str | None = None,
    dependencies: tuple[str, ...] = (),
    source: bool = True,
) -> str:
    lines = ["[[package]]", f'name = "{name}"', f'version = "{version}"']
    if source:
        lines.append(f'source = "{CRATES_SOURCE}"')
    if checksum is not None:
        lines.append(f'checksum = "{checksum}"')
    if dependencies:
        values = ", ".join(f'"{item}"' for item in dependencies)
        lines.append(f"dependencies = [{values}]")
    return "\n".join(lines) + "\n"


def cargo_lock(version: int, packages: list[str]) -> str:
    return f"# Generated fixture. Do not edit.\nversion = {version}\n\n" + "\n".join(
        packages
    )


def composer_package(
    name: str,
    *,
    reference: str = "1" * 40,
    package_type: str = "library",
    require: dict[str, str] | None = None,
) -> dict[str, object]:
    value: dict[str, object] = {
        "name": name,
        "version": "1.0.0",
        "type": package_type,
        "dist": {
            "type": "zip",
            "reference": reference,
            "url": "https://invalid.example/fixture.zip",
        },
    }
    if require:
        value["require"] = require
    return value


def composer_lock(
    packages: list[dict[str, object]],
    packages_dev: list[dict[str, object]] | None = None,
) -> dict[str, object]:
    return {
        "_readme": ["Generated fixture. Do not edit."],
        "content-hash": "0" * 32,
        "packages": packages,
        "packages-dev": packages_dev or [],
        "plugin-api-version": "2.6.0",
    }


def main() -> None:
    cases: list[dict[str, str]] = []

    review = {"advisoryAudit": "fixture", "by": "fixture", "on": "2026-11-24"}
    rust_catalog = {
        "entries": [
            {
                "archiveSha256": "a" * 64,
                "dependencies": ["dependency"],
                "licence": "MIT",
                "name": "approved",
                "review": review,
                "upstream": {
                    "checksum": "1" * 64,
                    "kind": "crates-io",
                    "source": CRATES_SOURCE,
                },
                "version": "1.0.0",
            },
            {
                "archiveSha256": "b" * 64,
                "dependencies": [],
                "licence": "MIT",
                "name": "dependency",
                "review": review,
                "upstream": {
                    "checksum": "2" * 64,
                    "kind": "crates-io",
                    "source": CRATES_SOURCE,
                },
                "version": "1.0.0",
            },
        ],
        "language": "rust",
        "rustc": "fixture",
        "targets": ["linux-amd64", "linux-arm64"],
        "v": 1,
    }
    php_catalog = {
        "entries": [
            {
                "archiveSha256": "c" * 64,
                "dependencies": ["fixture/dependency"],
                "licence": "MIT",
                "name": "fixture/approved",
                "review": review,
                "upstream": {
                    "distReference": "1" * 40,
                    "distType": "zip",
                    "kind": "composer",
                    "packageType": "library",
                },
                "version": "1.0.0",
            },
            {
                "archiveSha256": "d" * 64,
                "dependencies": [],
                "licence": "MIT",
                "name": "fixture/dependency",
                "review": review,
                "upstream": {
                    "distReference": "2" * 40,
                    "distType": "zip",
                    "kind": "composer",
                    "packageType": "library",
                },
                "version": "1.0.0",
            },
        ],
        "language": "php",
        "phpExtensions": [],
        "v": 1,
    }
    write_json("catalog/rust.json", rust_catalog)
    write_json("catalog/php.json", php_catalog)

    def bundle(name: str, reason: str, value: dict[str, object]) -> None:
        relative = f"bundles/{name}.json"
        write_json(relative, value)
        cases.append({"kind": "bundle-v4", "path": relative, "reason": reason})

    bundle(
        "dot-segment",
        "dot-segment",
        php_bundle({"main.php": "", "vendor/./Thing.php": ""}),
    )
    bundle(
        "dot-dot-segment",
        "dot-dot-segment",
        php_bundle({"main.php": "", "vendor/../Thing.php": ""}),
    )
    bundle(
        "too-many-segments",
        "too-many-segments",
        php_bundle({"main.php": "", "/".join(["a"] * 11): ""}),
    )
    long_path = "/".join(["a" * 64, "b" * 64, "c" * 64, "d" * 61])
    bundle(
        "path-too-long", "path-too-long", php_bundle({"main.php": "", long_path: ""})
    )
    bundle(
        "case-collision",
        "case-collision",
        php_bundle({"main.php": "", "Vendor/Thing.php": "", "vendor/thing.php": ""}),
    )
    many_files = {"main.php": ""}
    many_files.update({f"f{index:04}.php": "" for index in range(1_024)})
    bundle("too-many-files", "too-many-files", php_bundle(many_files))
    bundle(
        "decoded-content-too-large",
        "decoded-content-too-large",
        php_bundle({"main.php": "x" * (1_400 * 1_024 + 1)}),
    )
    bundle(
        "nul-content", "nul-content", php_bundle({"main.php": "<?php\0return null;"})
    )
    bundle(
        "missing-composer-autoload",
        "missing-composer-autoload",
        php_bundle({"main.php": "<?php return null;"}, lockDigest=SHA256),
    )
    bundle(
        "wrong-entry",
        "wrong-entry",
        php_bundle(
            {"main.php": "<?php return null;", "index.php": "<?php return null;"},
            entry="index.php",
        ),
    )
    bundle("wrong-language", "wrong-language", php_bundle(language="bash"))

    def elf_case(
        name: str, reason: str, value: bytes, target: str = "linux-amd64"
    ) -> None:
        relative = f"elf/{name}.elf"
        path = ROOT / relative
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(value)
        cases.append(
            {"kind": "elf", "path": relative, "reason": reason, "target": target}
        )

    elf_case("static-pie-amd64", "static-pie", elf(elf_type=3))
    elf_case("interpreter-amd64", "interpreter", elf(interpreter=True))
    elf_case("wrong-machine-amd64", "wrong-machine", elf(machine=183))
    elf_case(
        "writable-executable-amd64", "writable-executable-segment", elf(load_flags=7)
    )
    elf_case("executable-stack-amd64", "executable-stack", elf(stack_flags=7))

    approved = cargo_package("approved", "1.0.0", checksum="1" * 64)
    dependency = cargo_package("dependency", "1.0.0", checksum="2" * 64)
    root = cargo_package(
        "sagat-script", "0.0.0", dependencies=("approved",), source=False
    )

    def cargo(name: str, reason: str, value: str) -> None:
        relative = f"locks/cargo/{name}.lock"
        write_text(relative, value)
        cases.append(
            {
                "catalog": "catalog/rust.json",
                "kind": "cargo-lock",
                "path": relative,
                "reason": reason,
            }
        )

    cargo(
        "unknown-package",
        "unknown-package",
        cargo_lock(
            4,
            [
                cargo_package(
                    "sagat-script", "0.0.0", dependencies=("unknown",), source=False
                ),
                cargo_package("unknown", "1.0.0", checksum="3" * 64),
            ],
        ),
    )
    cargo(
        "checksum-mismatch",
        "checksum-mismatch",
        cargo_lock(4, [root, cargo_package("approved", "1.0.0", checksum="f" * 64)]),
    )
    cargo(
        "missing-closure-member",
        "missing-closure-member",
        cargo_lock(
            4,
            [
                root,
                cargo_package(
                    "approved", "1.0.0", checksum="1" * 64, dependencies=("dependency",)
                ),
            ],
        ),
    )
    cargo(
        "extra-root",
        "extra-root",
        cargo_lock(
            4,
            [
                root,
                cargo_package("rogue-root", "0.0.0", source=False),
                approved,
                dependency,
            ],
        ),
    )
    cargo("lock-version-3", "lock-version-3", cargo_lock(3, [root, approved]))

    def composer(name: str, reason: str, value: dict[str, object]) -> None:
        relative = f"locks/composer/{name}.lock"
        write_json(relative, value)
        cases.append(
            {
                "catalog": "catalog/php.json",
                "kind": "composer-lock",
                "path": relative,
                "reason": reason,
            }
        )

    composer(
        "unknown-package",
        "unknown-package",
        composer_lock([composer_package("fixture/unknown")]),
    )
    composer(
        "reference-mismatch",
        "reference-mismatch",
        composer_lock([composer_package("fixture/approved", reference="f" * 40)]),
    )
    composer(
        "missing-closure-member",
        "missing-closure-member",
        composer_lock(
            [
                composer_package(
                    "fixture/approved", require={"fixture/dependency": "1.0.0"}
                )
            ]
        ),
    )
    composer(
        "packages-dev",
        "packages-dev",
        composer_lock(
            [composer_package("fixture/approved")],
            [composer_package("fixture/dev-only")],
        ),
    )
    composer(
        "composer-plugin",
        "composer-plugin",
        composer_lock(
            [composer_package("fixture/approved", package_type="composer-plugin")]
        ),
    )

    write_json("cases.json", cases)
    print(f"generated {len(cases)} Feature 023 rejection fixtures")


if __name__ == "__main__":
    main()
