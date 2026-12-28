"""Paired throughput decisions use a measured pilot, never a placeholder threshold."""
import importlib.util
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[1] / "throughput-gate.py"


class Throughput(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        spec = importlib.util.spec_from_file_location("throughput_gate", SCRIPT)
        cls.gate = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(cls.gate)

    def samples(self, pairs):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        root = Path(folder.name)
        for i, (a, b) in enumerate(pairs):
            for side, rate in [("A", a), ("B", b)]:
                index = i * 2 + 1 + (side == ("A" if i % 2 else "B"))
                sample = dict(mode="gate", runs=1000, transitions=3000, workers=16, replicas=1,
                              commit=side.lower() * 40, environment="Build profile of the test process and the services: release",
                              elapsed_us=round(3_000_000_000 / rate), transitions_per_second=rate)
                (root / f"{index:02}-{side}.json").write_text(json.dumps(sample))
        return root

    def test_order_and_median_must_both_hold(self):
        pairs = [(1200, 1000), (1000, 750)] * 3
        self.assertEqual(self.gate.read_pairs(self.samples(pairs), 6), pairs)
        self.assertFalse(self.gate.regression(pairs, 225))
        self.assertTrue(self.gate.regression(pairs, 224))
        self.assertFalse(self.gate.regression(pairs[:-1] + [(1000, 1000)], 0))
        self.assertTrue(self.gate.regression([(1000, 900)] * 9 + [(900, 1000)], 50))
        self.assertFalse(self.gate.regression([(1000, 900)] * 8 + [(900, 1000)] * 2, 50))

    def test_low_noise_selects_six_and_extreme_noise_blocks_comparison(self):
        clean = self.gate.pilot([(1000, 1000)] * 30)
        self.assertEqual(clean["pairs"], 6)
        self.assertEqual(clean["six"]["false_positive_rate"], 0)
        self.assertEqual(clean["six"]["power"], 1)
        intermediate = self.gate.pilot([(1000, 1000)] * 28 + [(1000, 1200)] * 2)
        self.assertLess(intermediate["six"]["power"], 0.8)
        self.assertGreaterEqual(intermediate["ten"]["power"], 0.8)
        self.assertEqual(intermediate["pairs"], 10)
        noisy = self.gate.pilot([(1000, 500), (1000, 1500)] * 15)
        self.assertIsNone(noisy["pairs"])
        self.assertAlmostEqual(noisy["ten"]["threshold"], noisy["sd"] * 0.995)
        self.assertAlmostEqual(noisy["six"]["threshold"], noisy["sd"] * 1.425)

    def test_mutation_revert_and_timeout(self):
        base = self.samples([(1000, 1000)] * 30)
        command = [sys.executable, str(SCRIPT), "compare", "--pilot", str(base)]
        for rate, status in [(850, 1), (1000, 0)]:
            path = self.samples([(1000, rate)] * 6)
            result = subprocess.run([*command, str(path)], capture_output=True, text=True)
            self.assertEqual(result.returncode, status, result.stderr)
        (path / "12-A.json").write_text('{"error":"timeout"}')
        failed = subprocess.run([*command, str(path)], capture_output=True, text=True)
        self.assertEqual(failed.returncode, 2)
        self.assertIn("timeout", failed.stderr)

    def test_bad_samples_never_produce_a_verdict(self):
        for key, value in [("mode", "open"), ("runs", 1), ("transitions", 2999),
                           ("replicas", 2), ("workers", 1), ("elapsed_us", 1),
                           ("commit", "c" * 40), ("environment", "debug"),
                           ("transitions_per_second", float("nan")), ("transitions_per_second", 0)]:
            with self.subTest(key=key):
                root = self.samples([(1000, 1000)] * 6)
                path = root / "04-A.json"
                data = json.loads(path.read_text())
                data[key] = value
                path.write_text(json.dumps(data))
                with self.assertRaises(ValueError):
                    self.gate.read_pairs(root, 6)
        path.unlink()
        with self.assertRaises(ValueError):
            self.gate.read_pairs(root, 6)


class PilotWorkflow(unittest.TestCase):
    def test_pilot_is_manual_and_the_selector_does_not_enable_a_pull_request_job(self):
        path = SCRIPT.parents[1] / ".github" / "workflows"
        pilot = (path / "throughput-pilot.yml").read_text()
        self.assertIn("on: workflow_dispatch", pilot)
        for forbidden in ["pull_request", "workflow_run", "contents: write", "git push", "continue-on-error"]:
            self.assertNotIn(forbidden, pilot)
        self.assertIn("contents: read", pilot)
        self.assertIn("refs/heads/develop", pilot)
        self.assertIn("persist-credentials: false", pilot)
        self.assertIn("SAGAT_PERF_TRANSITION_MODE: gate", pilot)
        self.assertIn("scripts/throughput-gate.py pilot", pilot)
        self.assertIn("git -C \"$root\" rev-parse HEAD", pilot)
        self.assertIn(".commit == $expected", pilot)
        ci = (path / "ci.yml").read_text()
        self.assertIn("throughput_gate: ${{ steps.select.outputs.throughput_gate }}", ci)
        self.assertNotIn("\n  throughput-gate:", ci)
