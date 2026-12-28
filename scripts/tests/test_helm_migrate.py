"""Render the schema owner's release independently of the serving chart."""

import re
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

CHART = Path(__file__).resolve().parents[2] / "infra" / "helm-migrate"
EXAMPLE = CHART / "examples" / "standard.yaml"


@unittest.skipUnless(shutil.which("helm"), "requires Helm")
class MigrationChart(unittest.TestCase):
    def render(self, *args, valid=True, chart=CHART, example=True):
        command = ["helm", "template", "sagat-schema", str(chart), "-n", "sagat-system"]
        if example:
            command.extend(["-f", str(EXAMPLE)])
        result = subprocess.run([*command, *args], capture_output=True, text=True, check=False)
        if valid:
            self.assertEqual(0, result.returncode, result.stderr)
        else:
            self.assertNotEqual(0, result.returncode, "unsafe configuration accepted")
        return result.stdout

    def test_schema_owner_is_confined_to_a_single_migration(self):
        output = self.render()
        self.assertCountEqual(
            re.findall(r"^kind: (\S+)$", output, re.M),
            ["ServiceAccount", "NetworkPolicy", "Job"],
        )
        for expected in [
            "args: [migrate]", "backoffLimit: 0", "restartPolicy: Never",
            "automountServiceAccountToken: false", "enableServiceLinks: false",
            "runAsNonRoot: true", "readOnlyRootFilesystem: true",
            "allowPrivilegeEscalation: false", "drop: [ALL]", "type: RuntimeDefault",
            "sagat-owner-db", "key: DATABASE_URL", "key: SAGAT_HANDOVER_PASSWORD",
            "SAGAT_HANDOVER_MIN_LIVE", "sagat-handover", "port: 5432",
            "kube-dns", "postgresql", "ingress: []", "protocol: UDP", "protocol: TCP",
        ]:
            self.assertIn(expected, output)
        self.assertNotIn("helm.sh/hook", output)
        self.assertNotIn("0.0.0.0/0", output)
        self.assertNotIn("postgres://", output)
        self.assertNotIn("sagat-keys", output)

    def test_missing_inputs_and_unsafe_overrides_are_refused(self):
        self.render("--is-upgrade", valid=False)
        self.render(example=False, valid=False)
        for setting in [
            "database.existingSecret=", "database.url=inline-is-forbidden",
            "handover.passwordSecret=sagat-owner-db", "handover.minLive=0",
            "image.controlPlaneDigest=latest", "image.controlPlaneDigest=", "environment=dev",
            "networkPolicy.enabled=false", "networkPolicy.egress.postgres.to={}",
            "networkPolicy.egress.dnsTo={}", "networkPolicy.egress.postgres.port=65536",
            "deadlineSeconds=0",
        ]:
            with self.subTest(setting=setting):
                self.render("--set", setting, valid=False)

    def test_managed_database_requires_an_explicit_non_global_peer(self):
        flag = "networkPolicy.egress.postgres.to"
        output = self.render("--set-json", flag + '=[{"ipBlock":{"cidr":"192.0.2.9/32"}}]')
        self.assertIn("192.0.2.9/32", output)
        self.assertNotIn("postgresql", output)
        for peer in ['{}', '{"ipBlock":{"cidr":"0.0.0.0/0"}}', '{"ipBlock":{"cidr":"::/0"}}',
                     '{"namespaceSelector":{}}', '{"podSelector":{"matchLabels":{}}}',
                     '{"ipBlock":{"cidr":"10.0.0.2/32"},"podSelector":{}}']:
            with self.subTest(peer=peer):
                self.render("--set-json", flag + "=[" + peer + "]", valid=False)

    def test_packaged_chart_supports_manual_handover_and_private_images(self):
        with tempfile.TemporaryDirectory() as folder:
            subprocess.run(["helm", "package", str(CHART), "-d", folder], check=True, capture_output=True)
            output = self.render("--set", "handover.passwordSecret=",
                                 "--set", "image.pullSecrets[0].name=registry-auth",
                                 "--set-string", "image.controlPlaneDigest=sha256:" + "d" * 64,
                                 chart=next(Path(folder).glob("*.tgz")))
        self.assertNotIn("SAGAT_HANDOVER_PASSWORD", output)
        self.assertIn("registry-auth", output)
        self.assertIn("control-plane@sha256:" + "d" * 64, output)

    def test_standard_releases_pin_the_same_image_and_read_only_database_ca(self):
        runtime = CHART.parent / "helm"
        service = self.render("-f", str(runtime / "examples/standard.yaml"), chart=runtime, example=False)
        migration = self.render()
        image = re.search(r'image: "([^"]+/control-plane@sha256:[a-f0-9]{64})"', migration)
        self.assertIsNotNone(image)
        self.assertIn(image.group(1), service)
        for manifest, count in [(migration, 1), (service, 3)]:
            self.assertEqual(manifest.count("mountPath: /etc/sagat/postgres-ca, readOnly: true"), count)
            self.assertEqual(manifest.count('secretName: "sagat-postgres-ca"'), count)
        for field in ["controlPlaneDigest", "executionEngineDigest"]:
            self.render("-f", str(runtime / "examples/standard.yaml"), "--set-string",
                        f"image.{field}=latest", chart=runtime, example=False, valid=False)
