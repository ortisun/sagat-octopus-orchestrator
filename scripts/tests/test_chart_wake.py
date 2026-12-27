import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest


ROOT = Path(__file__).resolve().parents[2]
CHECKER = ROOT / "scripts" / "check-chart-wake.py"
COMPOSE = ROOT / "infra" / "docker" / "compose.yaml"
NATS_CONFIG = ROOT / "infra" / "docker" / "nats-wake.conf"


class ChartWakeContract(unittest.TestCase):
    def helm(self, *settings):
        command = [
            "helm",
            "template",
            "wake-test",
            str(ROOT / "infra" / "helm"),
            "-f",
            str(ROOT / "infra" / "helm" / "examples" / "ha.yaml"),
            "--set",
            "schedules.autoHandover.enabled=false",
        ]
        for setting in settings:
            command.extend(["--set", setting])
        return subprocess.run(command, capture_output=True, text=True, check=False)

    def test_wake_chart_contract(self):
        result = subprocess.run(
            ["python3", str(CHECKER)],
            cwd=ROOT,
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("wake chart contract passed", result.stdout)

    def test_missing_helm_is_a_failure(self):
        environment = os.environ.copy()
        with tempfile.TemporaryDirectory() as empty_path:
            environment["PATH"] = empty_path
            result = subprocess.run(
                [sys.executable, str(CHECKER)],
                cwd=ROOT,
                env=environment,
                capture_output=True,
                text=True,
                check=False,
            )
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("helm is required", result.stderr)

    def test_compose_keeps_wake_off_and_separates_broker_identities(self):
        compose = COMPOSE.read_text()
        config = NATS_CONFIG.read_text()
        self.assertIn("SAGAT_WAKE: ${SAGAT_WAKE:-false}", compose)
        self.assertIn("SAGAT_NATS_WAKE_USER: engine-wake", compose)
        self.assertIn("SAGAT_NATS_WAKE_USER: control-plane-wake", compose)
        self.assertIn('publish: ["sagat.wake.v1.>"]', config)
        self.assertIn('subscribe: ["sagat.wake.v1.>"]', config)
        control_plane = config.split("user: control-plane-wake", 1)[1]
        self.assertIn("subscribe: []", control_plane)
        anonymous = config.split("user: events", 1)[1].split("user: engine-wake", 1)[0]
        self.assertNotIn("sagat.wake.v1.>", anonymous)

    def test_the_control_plane_opens_no_broker_egress_without_the_nats_wake(self):
        rendered = self.helm("wake.enabled=false")
        self.assertEqual(rendered.returncode, 0, rendered.stderr)
        policy = next(
            document
            for document in rendered.stdout.split("\n---\n")
            if "kind: NetworkPolicy" in document
            and "control-plane-egress" in document
        )
        self.assertNotIn("port: 4222", policy)

    def test_the_chart_refuses_the_wake_without_its_credentials_secret(self):
        rendered = self.helm(
            "wake.enabled=true",
            "eventTransport=nats",
            "nats.wakeCredentialsSecret=",
        )
        self.assertNotEqual(rendered.returncode, 0)
        self.assertIn("nats.wakeCredentialsSecret is required", rendered.stderr)


if __name__ == "__main__":
    unittest.main()
