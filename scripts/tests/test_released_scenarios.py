"""A change to what the conformance suite asked of the last release is declared (check-released-scenarios.py)."""
import importlib.util
import json
from pathlib import Path
import re
import subprocess
import unittest

ROOT = Path(__file__).resolve().parents[2]
SPEC = importlib.util.spec_from_file_location("released_scenarios", ROOT / "scripts" / "check-released-scenarios.py")
MODULE = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(MODULE)

GOLDEN = "expected/pay.json"
SCENARIO = "scenarios/pay.json"


def golden(reason="REVISION_CONFLICT", **result):
    return json.dumps({"observations": [{"id": "get", "reason": reason, "result": {"status": "FAILED", **result}}],
                       "serverState": [{"status": "FAILED"}]}).encode()


def run(then, now, **declared):
    return MODULE.check(then, now, declared, "v0.2.0")


def changed(files, reason="Breaking, in the release notes."):
    return [{"reason": reason, "files": files}]


FIELD = [{"field": "failureCode", "scenarios": ["pay"], "reason": "added"}]


class Changes(unittest.TestCase):
    def test_a_golden_file_that_changed_with_the_server_is_an_error_until_it_is_declared(self):
        then, now = {GOLDEN: golden()}, {GOLDEN: golden("STALE_REVISION")}
        errors = run(then, now)
        self.assertEqual(len(errors), 1)
        self.assertIn(f"{GOLDEN} is not what v0.2.0 had", errors[0])
        self.assertIn(MODULE.blob_id(now[GOLDEN]), errors[0])
        self.assertEqual(run(then, now, changedFiles=changed({GOLDEN: MODULE.blob_id(now[GOLDEN])})), [])

    def test_a_declared_file_that_changes_again_is_declared_again(self):
        then, now = {GOLDEN: golden()}, {GOLDEN: golden("ANOTHER")}
        errors = run(then, now, changedFiles=changed({GOLDEN: MODULE.blob_id(golden("STALE_REVISION"))}))
        self.assertEqual(len(errors), 1)
        self.assertIn("changed again", errors[0])

    def test_a_scenario_that_lost_a_step_or_is_gone_is_an_error(self):
        then = {SCENARIO: b'{"steps": [1, 2]}'}
        self.assertEqual(len(run(then, {SCENARIO: b'{"steps": [1]}'})), 1)
        errors = run(then, {})
        self.assertEqual(len(errors), 1)
        self.assertIn("with null", errors[0])
        self.assertEqual(run(then, {}, changedFiles=changed({SCENARIO: None})), [])

    def test_what_did_not_change_and_what_is_new_need_nothing(self):
        self.assertEqual(run({GOLDEN: golden()}, {GOLDEN: golden(), "expected/new.json": b"{}"}), [])


class Fields(unittest.TestCase):
    def test_a_golden_file_that_gained_only_a_declared_field_needs_no_entry(self):
        then, now = {GOLDEN: golden()}, {GOLDEN: golden(failureCode="NO_STOCK")}
        self.assertEqual(run(then, now, absentFields=FIELD), [])
        self.assertEqual(len(run(then, now)), 1)

    def test_a_declared_field_hides_no_other_change(self):
        then, now = {GOLDEN: golden()}, {GOLDEN: golden("STALE_REVISION", failureCode="NO_STOCK")}
        self.assertEqual(len(run(then, now, absentFields=FIELD)), 1)

    def test_a_value_that_changed_its_type_is_a_change(self):
        for before, after in ((False, 0), (1, 1.0)):
            with self.subTest(before=before, after=after):
                then = {GOLDEN: golden(paused=before)}
                now = {GOLDEN: golden(paused=after, failureCode="NO_STOCK")}
                self.assertEqual(len(run(then, now, absentFields=FIELD)), 1)

    def test_a_declared_field_that_changed_its_value_is_a_change(self):
        then, now = {GOLDEN: golden(failureCode="NO_STOCK")}, {GOLDEN: golden(failureCode="SOLD_OUT")}
        self.assertEqual(len(run(then, now, absentFields=FIELD)), 1)

    def test_the_field_is_declared_for_its_scenarios_and_the_observations_only(self):
        other = [dict(FIELD[0], scenarios=["refund"])]
        self.assertEqual(len(run({GOLDEN: golden()}, {GOLDEN: golden(failureCode="X")}, absentFields=other)), 1)
        server = json.loads(golden())
        server["serverState"][0]["failureCode"] = "X"
        self.assertEqual(len(run({GOLDEN: golden()}, {GOLDEN: json.dumps(server).encode()}, absentFields=FIELD)), 1)


class Entries(unittest.TestCase):
    def test_an_entry_that_is_not_needed_is_an_error(self):
        same = {GOLDEN: golden()}
        entry = changed({GOLDEN: MODULE.blob_id(golden())})
        self.assertIn("needs no entry", run(same, same, changedFiles=entry)[0])
        self.assertIn("needs no entry", run({}, same, changedFiles=entry)[0])

    def test_an_entry_has_a_reason_and_a_file_one_entry(self):
        then, now = {GOLDEN: golden()}, {GOLDEN: golden("STALE_REVISION")}
        files = {GOLDEN: MODULE.blob_id(now[GOLDEN])}
        self.assertEqual(len(run(then, now, changedFiles=changed(files, " "))), 1)
        self.assertEqual(len(run(then, now, changedFiles=changed(files) + changed(files))), 1)


class Repository(unittest.TestCase):
    def test_the_repository_passes(self):
        self.assertEqual(MODULE.main([]), 0)

    def test_a_blob_id_is_the_one_git_gives(self):
        path = ROOT / MODULE.SUITE / "README.md"
        found = subprocess.run(["git", "-C", str(ROOT), "hash-object", "--no-filters", str(path)], check=True,
                               capture_output=True, text=True).stdout.strip()
        self.assertEqual(MODULE.blob_id(path.read_bytes()), found)

    def test_every_pull_request_and_every_release_push_runs_the_check_with_the_tags(self):
        workflow = (ROOT / ".github" / "workflows" / "ci.yml").read_text()
        job = re.search(r"(?ms)^  released-scenarios:\n(.*?)(?=^  [a-z0-9-]+:\n)", workflow).group(1)
        self.assertIn("fetch-depth: 0", job)
        self.assertIn("run: python3 scripts/check-released-scenarios.py\n", job)
        self.assertNotRegex(job, r"(?m)^    (if|needs):|continue-on-error")


if __name__ == "__main__":
    unittest.main()
