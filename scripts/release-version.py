"""Check product versions. Only --release certifies agreement for publication."""

import argparse
import json
import re
import sys
import tomllib
import xml.etree.ElementTree as ET
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DOTNET = "sdks/dotnet/src/SagatOctopusOrchestrator.Sdk"
VERSIONS = {
    "scripts/package-sdks.sh": r'^readonly SDK_VERSION="([^"]+)"$',
    "sdks/typescript/src/config.ts": r"^export const SDK_VERSION = '([^']+)';$",
    "sdks/python/sagat_octopus_orchestrator/config.py": r'^SDK_VERSION = "([^"]+)"$',
    "sdks/go/version.go": r'^const Version = "([^"]+)"$',
    f"{DOTNET}/SdkInfo.cs": r'^ +public const string Version = "([^"]+)";$',
    "sdks/java/sdk/src/main/java/dev/sagatoctopusorchestrator/sdk/SagatSdk.java":
        r'^ +public static final String VERSION = "([^"]+)";$',
}
REQUIRED = {"scripts/package-sdks.sh", "frontend/apps/studio/package.json"}


def single(text, pattern):
    matches = re.findall(pattern, text, flags=re.MULTILINE)
    if len(matches) != 1:
        raise ValueError("expected one declaration")
    return matches[0]


def yaml_version(text, key):
    # Accept the repository's single-line scalars. Unknown layouts fail closed.
    raw = single(text, rf"^{key}:[ \t]*([^\n#]+?)[ \t]*(?:#.*)?$")
    if raw[:1] in ("'", '"') and raw[:1] == raw[-1:]:
        return raw[1:-1]
    return raw


def declarations():
    for path, pattern in VERSIONS.items():
        yield path, lambda text, pattern=pattern: single(text, pattern)
    for path in ("frontend/apps/studio/package.json", "sdks/typescript/package.json",
                 "sdks/typescript/package-lock.json"):
        yield path, lambda text: json.loads(text)["version"]
    yield "frontend/package-lock.json", lambda text: json.loads(text)["packages"]["apps/studio"]["version"]
    yield "sdks/typescript/package-lock.json", lambda text: json.loads(text)["packages"][""]["version"]
    yield "sdks/rust/Cargo.toml", lambda text: tomllib.loads(text)["package"]["version"]
    for path in ("sdks/python/pyproject.toml", "runners/lake/pyproject.toml"):
        yield path, lambda text: tomllib.loads(text)["project"]["version"]
    yield "sdks/java/pom.xml", lambda text: ET.fromstring(text).findtext("{*}version")
    yield "sdks/java/sdk/pom.xml", lambda text: ET.fromstring(text).findtext("{*}parent/{*}version")
    yield f"{DOTNET}/SagatOctopusOrchestrator.Sdk.csproj", lambda text: ET.fromstring(text).findtext("PropertyGroup/Version")
    for field in ("version", "appVersion"):
        yield "infra/helm/Chart.yaml", lambda text, field=field: yaml_version(text, field)
    yield "infra/helm-migrate/Chart.yaml", lambda text: yaml_version(text, "version")
    for path in ("contracts/openapi.yaml", "contracts/events.asyncapi.yaml"):
        yield path, lambda text: yaml_version(single(text, r"^info:[ \t]*\n((?:[ \t].*(?:\n|$)|\n)+)"), "  version")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--release", action="store_true", help="fail on every version difference")
    options = parser.parse_args()
    version = tomllib.loads((ROOT / "Cargo.toml").read_text())["workspace"]["package"]["version"]
    if not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+(?:-[0-9A-Za-z.-]+)?", version):
        raise SystemExit("invalid workspace version in Cargo.toml")
    failed = False
    for path, read in declarations():
        try:
            actual = read((ROOT / path).read_text(encoding="utf-8"))
            if not isinstance(actual, str) or not actual:
                raise ValueError("missing version")
        except (KeyError, OSError, ValueError, TypeError, ET.ParseError):
            print(f"{path}: cannot read product version", file=sys.stderr)
            failed = True
            continue
        if actual != version:
            print(f"{path} states {actual}, the workspace states {version}", file=sys.stderr)
            failed |= options.release or path in REQUIRED
    if failed:
        raise SystemExit(1)
    print(version)


if __name__ == "__main__":
    main()
