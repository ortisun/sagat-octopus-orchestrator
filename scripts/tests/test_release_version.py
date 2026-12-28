"""A release cannot ship an SDK, chart or API document for another version."""

import os
import re
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
FILES = [
    "Cargo.toml", "scripts/package-sdks.sh", "frontend/apps/studio/package.json",
    "frontend/package-lock.json", "infra/helm/Chart.yaml", "contracts/openapi.yaml",
    "infra/helm-migrate/Chart.yaml",
    "contracts/events.asyncapi.yaml", "runners/lake/pyproject.toml", "sdks/rust/Cargo.toml",
    "sdks/typescript/package.json", "sdks/typescript/package-lock.json",
    "sdks/typescript/src/config.ts", "sdks/python/pyproject.toml",
    "sdks/python/sagat_octopus_orchestrator/config.py", "sdks/go/version.go",
    "sdks/java/pom.xml", "sdks/java/sdk/pom.xml",
    "sdks/java/sdk/src/main/java/dev/sagatoctopusorchestrator/sdk/SagatSdk.java",
    "sdks/dotnet/src/SagatOctopusOrchestrator.Sdk/SagatOctopusOrchestrator.Sdk.csproj",
    "sdks/dotnet/src/SagatOctopusOrchestrator.Sdk/SdkInfo.cs",
]


class ReleaseVersion(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        for name in FILES:
            dest = self.root / name
            dest.parent.mkdir(parents=True, exist_ok=True)
            text = (ROOT / name).read_text()
            # Give the temporary distribution a common version even on a future release branch.
            dest.write_text(re.sub(r"(?<![\d.])\d+\.\d+\.\d+(?:-[a-zA-Z0-9.-]+)?(?![\d.])", "0.2.0", text))
        for script in (ROOT / "scripts").glob("release-version.*"):
            shutil.copy(script, self.root / "scripts")

    def check(self, *args):
        return subprocess.run(["bash", "scripts/release-version.sh", *args], cwd=self.root,
                              capture_output=True, text=True, timeout=10)

    def test_one_version(self):
        checked = self.check("--release")
        self.assertEqual(checked.returncode, 0, checked.stderr)
        self.assertEqual(checked.stdout, "0.2.0\n")

    def test_every_distributed_version_is_checked(self):
        for name in FILES[1:]:
            with self.subTest(name=name):
                path = self.root / name
                source = path.read_text()
                path.write_text(source.replace("0.2.0", "8.9.1"))
                result = self.check("--release")
                path.write_text(source)
                self.assertNotEqual(result.returncode, 0)
                self.assertIn(name, result.stderr)

    def test_development_reports_every_difference_without_changing_stdout(self):
        for name in ("sdks/rust/Cargo.toml", "contracts/events.asyncapi.yaml"):
            path = self.root / name
            path.write_text(path.read_text().replace("0.2.0", "8.9.1"))
        result = self.check()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout, "0.2.0\n")
        for name in ("sdks/rust/Cargo.toml", "contracts/events.asyncapi.yaml"):
            self.assertIn(name, result.stderr)

    def test_chart_application_version_is_independent_of_chart_version(self):
        path = self.root / "infra/helm/Chart.yaml"
        path.write_text(path.read_text().replace('appVersion: "0.2.0"', 'appVersion: "3.0.0"'))
        self.assertNotEqual(self.check("--release").returncode, 0)

    def test_missing_version_cannot_be_hidden_by_a_nested_schema_version(self):
        path = self.root / "contracts/openapi.yaml"
        path.write_text("info:\n  title: Example\ncomponents:\n  version: 0.2.0\n")
        self.assertNotEqual(self.check("--release").returncode, 0)


    def test_release_workflow_rejects_mixed_packages_before_publication(self):
        workflow = (ROOT / ".github/workflows/release.yml").read_text()
        start = workflow.index('mode=""')
        stop = workflow.index('if [[ "${REF_TYPE}"', start)
        script = "set -eu\n" + workflow[start:stop]
        path = self.root / "sdks/rust/Cargo.toml"
        path.write_text(path.read_text().replace("0.2.0", "8.9.1"))
        for kind, ref, base, head, allowed in [
            ("tag", "v0.2.0", "", "", False),
            ("branch", "main", "", "", False),
            ("branch", "release/0.2.0", "", "", False),
            ("branch", "hotfix/0.2.1", "", "", False),
            ("branch", "1/merge", "main", "bugfix/x", False),
            ("branch", "2/merge", "develop", "release/0.2.0", False),
            ("branch", "3/merge", "develop", "feature/x", True),
        ]:
            result = subprocess.run(["bash", "-c", script], cwd=self.root, timeout=10,
                                    env=dict(os.environ, REF_TYPE=kind, REF_NAME=ref,
                                             BASE_REF=base, HEAD_REF=head),
                                    capture_output=True, text=True)
            self.assertEqual(result.returncode == 0, allowed, (ref, result.stderr))
