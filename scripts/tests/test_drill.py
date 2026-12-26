"""Evidence accepted by the release recovery drill."""

import subprocess
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


class DrillEvidence(unittest.TestCase):
    def check(self, mode, output, expected=0, success=True):
        result = subprocess.run(
            ["bash", "-c", 'source infra/dr/verify.sh && verify_report "$1" "$2"',
             "bash", mode, str(expected)],
            cwd=ROOT, text=True, input="other process output\n" + output,
            capture_output=True, timeout=5,
        )
        self.assertNotIn("other process output", result.stdout + result.stderr)
        self.assertEqual(result.returncode == 0, success, result.stderr)
        return result.stdout.strip()

    def test_restore_requires_exact_population_and_success(self):
        self.check("restore", "verified=6 failed=0\nexternal_probe=ok\n", 6)
        for row in ("", "verified=5 failed=0", "verified=6 failed=1", "verified=0 failed=0",
                    "verified=6 failed=0\nverified=6 failed=0"):
            self.check("restore", row + "\nexternal_probe=ok\n", 6, success=False)

    def test_restore_requires_one_successful_external_probe(self):
        for probe in ("", "external_probe=failed", "external_probe=ok\nexternal_probe=ok"):
            self.check("restore", "verified=6 failed=0\n" + probe + "\n", 6, success=False)

    def test_async_loss_is_measured_and_sync_loss_fails(self):
        lost = "verified=4 failed=0\nacknowledged=5 present=4 lost=1\n"
        self.assertIn("lost=1", self.check("asynchronous", lost))
        self.check("synchronous", lost, success=False)
        self.check("synchronous", "verified=6 failed=0\nacknowledged=5 present=5 lost=0\n")

    def test_missing_or_inconsistent_evidence_fails_in_both_modes(self):
        for mode in ("asynchronous", "synchronous"):
            for sample in (
                "verified=3 failed=1\nacknowledged=3 present=3 lost=0",
                "verified=3 failed=0",
                "verified=3 failed=0\nacknowledged=0 present=0 lost=0",
                "verified=3 failed=0\nacknowledged=5 present=3 lost=0",
                "verified=3 failed=0\nacknowledged=4 present=4 lost=0",
                "verified=3 failed=0\nacknowledged=3 present=3 lost=0extra",
            ):
                self.check(mode, sample + "\n", success=False)
