"""Contract for the dependency-light, secure Helm installation profile."""

from __future__ import annotations

import re
import shutil
import subprocess
import unittest
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]
CHART = ROOT / "infra" / "helm"
PROFILE = CHART / "examples" / "standard.yaml"
README = CHART / "README.md"


class StandardHelmProfile(unittest.TestCase):
    def test_profile_names_pinned_images_and_secret_references(self) -> None:
        values = PROFILE.read_text(encoding="utf-8")
        self.assertRegex(values, r"(?m)^\s*registry: registry\.example\.com/team/$")
        self.assertIn("requireDigests: true", values)
        for secret in (
            "sagat-runtime-db",
            "sagat-secret-ring",
            "sagat-handover",
            "sagat-api-tls",
            "sagat-api-client-ca",
            "sagat-engine-tls",
        ):
            self.assertIn(secret, values)
        self.assertNotRegex(values, r"(?i)(password|token|privateKey):\s*[^#\s]")
        self.assertNotIn("0.0.0.0/0", values)
        self.assertNotIn("::/0", values)

    def test_profile_keeps_optional_runtime_dependencies_out(self) -> None:
        values = PROFILE.read_text(encoding="utf-8")
        self.assertRegex(values, r'(?m)^eventTransport: "none"$')
        self.assertRegex(values, r"(?m)^workerPools: \[\]$")
        self.assertRegex(values, r"(?ms)^\s*keda:\n\s+enabled: false$")
        self.assertRegex(values, r"(?ms)^\s+hpa:\n\s+enabled: false$")
        self.assertNotIn("prometheusAddress: http", values)

    def test_readme_orders_migration_before_the_runtime_release(self) -> None:
        page = README.read_text(encoding="utf-8")
        migration = page.index("helm install sagat-schema")
        runtime = page.index("helm upgrade --install sagat ")
        self.assertLess(migration, runtime)
        self.assertNotIn("helm upgrade --install sagat-schema", page)
        self.assertGreaterEqual(page.count("--namespace sagat-system"), 2)
        self.assertIn("../helm-migrate/README.md", page)
        self.assertIn("--timeout 35m", page)
        self.assertIn("sagat-schema-migrate", page)
        self.assertRegex(page, r"Do not retry the Job\s+blindly")
        self.assertIn("sagat-owner-db", page)
        self.assertIn("sagat-runtime-db", page)
        self.assertIn("separate Helm release", page)
        self.assertIn("helm get notes sagat", page)
        self.assertIn("wait --for=condition=complete", (CHART / "templates/NOTES.txt").read_text())

    @unittest.skipUnless(shutil.which("helm"), "Helm is not installed")
    def test_profile_lints_and_renders_only_the_standard_runtime(self) -> None:
        lint = subprocess.run(
            ["helm", "lint", str(CHART), "-f", str(PROFILE)],
            cwd=ROOT,
            text=True,
            capture_output=True,
            check=False,
        )
        self.assertEqual(lint.returncode, 0, lint.stdout + lint.stderr)
        rendered = subprocess.run(
            [
                "helm",
                "template",
                "sagat",
                str(CHART),
                "--namespace",
                "sagat-system",
                "-f",
                str(PROFILE),
            ],
            cwd=ROOT,
            text=True,
            capture_output=True,
            check=False,
        )
        self.assertEqual(rendered.returncode, 0, rendered.stderr)
        output = rendered.stdout
        self.assertIn(
            "registry.example.com/team/sagat-octopus-orchestrator/control-plane@sha256:",
            output,
        )
        self.assertIn(
            "registry.example.com/team/sagat-octopus-orchestrator/execution-engine@sha256:",
            output,
        )
        self.assertIn("app.kubernetes.io/component: schedule-trigger-handover", output)
        self.assertRegex(output, r"kind: Job\s+metadata:\s+name: sagat-schedule-trigger-handover-1-[a-f0-9]{10}")
        self.assertRegex(
            output,
            r"secretKeyRef:\s*(?:\n\s+|\{)name: [\"']?sagat-runtime-db",
        )
        self.assertRegex(output, r"name: [\"']?sagat-handover")
        self.assertNotIn("kind: ScaledObject", output)
        self.assertNotIn("kind: HorizontalPodAutoscaler", output)
        self.assertNotIn("app.kubernetes.io/component: worker-", output)
        self.assertNotRegex(output, r"(?m)^kind: Secret$")
        self.assertNotIn("0.0.0.0/0", output)
        self.assertNotIn("::/0", output)


if __name__ == "__main__":
    unittest.main()
