"""The hot-path campaign brackets its ceiling and never hides an invalid run."""

import importlib.util
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path


SCRIPT = Path(__file__).resolve().parents[1] / "hot-path-campaign.py"


class HotPathCampaign(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        spec = importlib.util.spec_from_file_location("hot_path_campaign", SCRIPT)
        cls.campaign = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(cls.campaign)

    def folder(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        return Path(temporary.name)

    def sample(self, rate=10, dispatch="baseline", pollers=8, sustained=True, repetition=1):
        seconds = 180
        runs = rate * seconds
        accepted = [rate] * seconds
        chains = [rate] * seconds
        lateness = [100] * runs
        if not sustained:
            chains[-1] -= 2
        probes = 3.0 if dispatch != "baseline" else 6.0
        statements = 8.0 if dispatch != "baseline" else 12.0
        throughput = rate * (1.02 if dispatch != "baseline" else 1.0)
        return {
            "mode": "open",
            "commit": "a" * 40,
            "environment": "Build profile of the test process and the services: release\nload: 1.0",
            "workers": pollers * 2,
            "replicas": 2,
            "tenant_count": 1,
            "runs": runs,
            "transitions": runs,
            "elapsed_us": round(runs * 1_000_000 / throughput),
            "wall_us": 180_000_000,
            "transitions_per_second": throughput,
            "arrival_rate": rate,
            "window_seconds": seconds,
            "accepted_by_second": accepted,
            "chains_by_second": chains,
            "accepted_us": list(range(runs)),
            "arrival_lateness_us": lateness,
            "chain_end_us": list(range(runs)),
            "poll_attempts": runs,
            "poll_retries": 0,
            "empty_polls": 0,
            "logical_poll_us": [1],
            "complete_us": [1],
            "activities_per_run": 1,
            "dispatch": {
                "mode": dispatch,
                "statements": round(statements * runs),
                "poll_statements": runs,
                "bounded": runs if dispatch == "bound" else 0,
                "refetched": 0,
                "spread": runs if dispatch == "spread" else 0,
                "fetched": runs,
                "probed": round(probes * runs),
                "opened": runs,
                "leased": runs,
                "statements_per_lease": statements,
                "probes_per_lease": probes,
            },
            "campaign_repetition": repetition,
        }

    def test_plan_starts_with_only_the_ceiling_runs(self):
        root = self.folder() / "campaign"
        result = subprocess.run(
            [sys.executable, str(SCRIPT), "plan", str(root), "--rates", "10,15,20"],
            capture_output=True,
            text=True,
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        manifest = json.loads((root / "manifest.json").read_text())
        ceiling = [run for run in manifest["runs"] if run["stage"] == "ceiling"]
        self.assertEqual([(run["rate"], run["dispatch"], run["pollers_per_replica"]) for run in ceiling],
                         [(10, "baseline", 8), (15, "baseline", 8), (20, "baseline", 8)])
        self.assertFalse(any(run["stage"] == "matched" for run in manifest["runs"]))
        second = subprocess.run(
            [sys.executable, str(SCRIPT), "plan", str(root), "--rates", "10,15,20"],
            capture_output=True,
            text=True,
        )
        self.assertEqual(second.returncode, 2)
        self.assertIn("already exists", second.stderr)

    def test_ceiling_requires_three_minutes_exact_arrivals_and_a_higher_failure(self):
        samples = [self.sample(rate=10), self.sample(rate=15), self.sample(rate=20, sustained=False)]
        report = self.campaign.analyze_ceiling(samples)
        self.assertEqual(report["highest_measured_sustained_rate"], 15)
        self.assertTrue(report["bracketed"])
        self.assertEqual(report["eighty_percent_rate"], 12)
        samples[1]["accepted_by_second"][40] -= 1
        samples[1]["accepted_by_second"][41] += 1
        samples[1]["chains_by_second"][40] -= 1
        samples[1]["chains_by_second"][41] += 1
        report = self.campaign.analyze_ceiling(samples)
        self.assertEqual(report["highest_measured_sustained_rate"], 10)
        self.assertFalse(report["bracketed"])
        self.assertTrue(report["generator_limited"])

    def test_a_manifest_cannot_redirect_output_or_overwrite_a_partial_result(self):
        root = self.folder() / "campaign"
        subprocess.run([sys.executable, str(SCRIPT), "plan", str(root), "--rates", "5,10"],
                       check=True, capture_output=True)
        runner = self.folder() / "runner.py"
        runner.write_text("print('unexpected execution')\n")
        command = [sys.executable, str(SCRIPT), "run", str(root), "--runner", str(runner)]
        file = root / "manifest.json"
        original = file.read_text()
        manifest = json.loads(original)
        first = manifest["runs"][0]
        partial = root / first["log"]
        partial.write_text("interrupted")
        result = subprocess.run(command, capture_output=True)
        self.assertEqual(result.returncode, 2)
        self.assertEqual(partial.read_text(), "interrupted")
        first["log"] = "../outside.log"
        file.write_text(json.dumps(manifest))
        result = subprocess.run(command, capture_output=True)
        self.assertEqual(result.returncode, 2)
        self.assertFalse((root.parent / "outside.log").exists())

    def test_unbracketed_ceiling_is_never_called_a_maximum(self):
        report = self.campaign.analyze_ceiling([self.sample(rate=10), self.sample(rate=15)])
        self.assertEqual(report["highest_measured_sustained_rate"], 15)
        self.assertFalse(report["bracketed"])
        self.assertIsNone(report["maximum_sustained_rate"])

    def test_inconsistent_dispatch_counters_are_refused(self):
        sample = self.sample()
        sample["dispatch"]["probed"] -= 1
        with self.assertRaisesRegex(ValueError, "probes per lease"):
            self.campaign.validate_sample(sample)

    def test_match_derives_the_target_only_after_a_bracketed_ceiling(self):
        root = self.folder() / "campaign"
        subprocess.run(
            [sys.executable, str(SCRIPT), "plan", str(root), "--rates", "10,15,20"],
            check=True,
        )
        manifest = json.loads((root / "manifest.json").read_text())
        for item in manifest["runs"]:
            data = self.sample(rate=item["rate"], sustained=item["rate"] < 20)
            (root / item["sample"]).write_text(json.dumps(data))
        matched = subprocess.run(
            [sys.executable, str(SCRIPT), "match", str(root)], capture_output=True, text=True
        )
        self.assertEqual(matched.returncode, 0, matched.stderr)
        manifest = json.loads((root / "manifest.json").read_text())
        self.assertEqual(manifest["target_rate"], 12)
        self.assertEqual(sum(run["stage"] == "matched" for run in manifest["runs"]), 30)

    def test_comparison_requires_five_valid_runs_and_does_not_hide_a_slow_candidate(self):
        baseline = [self.sample(dispatch="baseline", pollers=p, repetition=i)
                    for p in (2, 8) for i in range(1, 6)]
        bound = [self.sample(dispatch="bound", pollers=p, repetition=i)
                 for p in (2, 8) for i in range(1, 6)]
        spread = [self.sample(dispatch="spread", pollers=p, repetition=i)
                  for p in (2, 8) for i in range(1, 6)]
        for sample in bound:
            sample["transitions_per_second"] = 8.0
            sample["elapsed_us"] = sample["runs"] * 1_000_000 // 8
        report = self.campaign.analyze_matched(baseline + bound + spread, target_rate=10)
        by_name = {(row["pollers_per_replica"], row["dispatch"]): row for row in report["configurations"]}
        self.assertEqual(by_name[(8, "bound")]["probes_per_lease"]["maximum"], 3.0)
        decisions = {row["candidate"]: row for row in report["comparisons"]}
        self.assertFalse(decisions["bound"]["throughput_did_not_fall"])
        self.assertEqual(decisions["bound"]["throughput_status"], "lower")
        self.assertTrue(decisions["bound"]["probes_reduced_beyond_range"])
        self.assertFalse(decisions["bound"]["qualifies_for_retention"])
        with self.assertRaisesRegex(ValueError, "five repetitions"):
            self.campaign.analyze_matched((baseline + bound + spread)[:-1], target_rate=10)

    def test_runner_preserves_failure_and_never_replaces_output(self):
        root = self.folder() / "campaign"
        subprocess.run(
            [sys.executable, str(SCRIPT), "plan", str(root), "--rates", "10,15"],
            check=True,
        )
        fake = self.folder() / "runner.py"
        fake.write_text(
            "import json, os, pathlib\n"
            "path=pathlib.Path(os.environ['SAGAT_PERF_TRANSITION_JSON'])\n"
            "path.write_text(json.dumps({'mode':'open'}))\n"
        )
        command = [sys.executable, str(SCRIPT), "run", str(root), "--runner", str(fake), "--limit", "1"]
        first = subprocess.run(command, capture_output=True, text=True)
        self.assertEqual(first.returncode, 0, first.stderr)
        self.assertEqual(len(list((root / "samples").glob("*.json"))), 1)
        second = subprocess.run(command, capture_output=True, text=True)
        self.assertEqual(second.returncode, 0, second.stderr)
        self.assertEqual(len(list((root / "samples").glob("*.json"))), 2)

        failed_root = self.folder() / "failed-campaign"
        subprocess.run(
            [sys.executable, str(SCRIPT), "plan", str(failed_root), "--rates", "10,15"],
            check=True,
            capture_output=True,
        )
        failing = self.folder() / "failing.py"
        failing.write_text("raise SystemExit(7)\n")
        failed_command = [
            sys.executable,
            str(SCRIPT),
            "run",
            str(failed_root),
            "--runner",
            str(failing),
            "--limit",
            "1",
        ]
        failed = subprocess.run(failed_command, capture_output=True, text=True)
        self.assertEqual(failed.returncode, 1)
        record = next((failed_root / "failures").glob("*.json"))
        self.assertEqual(json.loads(record.read_text())["returncode"], 7)
        refused_retry = subprocess.run(failed_command, capture_output=True, text=True)
        self.assertEqual(refused_retry.returncode, 1)
        self.assertNotIn(record.stem, refused_retry.stdout)
        self.assertEqual(len(list((failed_root / "failures").glob("*.json"))), 2)


if __name__ == "__main__":
    unittest.main()
