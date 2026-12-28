"""Exercise the delivery plan against the comparison and candidate evidence."""
import json
import runpy
import subprocess
import sys
import tempfile
import unittest
from collections import Counter
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[1] / "check-parity-program.py"
program = runpy.run_path(str(SCRIPT))
assign = program["assign"]
catalogue = program["catalogue"]
evidence = program["evidence"]

ROW = '<tr id="T04" data-product="Temporal" data-state="Parcial" data-group="03 · Eventos">'
TASK = "- **03.1** Test the deadline. · `T04`"
SHA = "a" * 40


class ParityProgram(unittest.TestCase):
    def test_real_plan(self):
        cases = catalogue(program["MATRIX"].read_text(encoding="utf-8"))
        packages = assign(cases, program["WORK"].read_text(encoding="utf-8"))
        self.assertEqual(Counter(key[0] for key in cases), {"T": 74, "W": 74, "D": 77})
        self.assertEqual(sum(value.startswith("00.") for value in packages.values()), 50)
        self.assertEqual({value[:2] for value in packages.values()}, {f"{i:02}" for i in range(16)})

    def test_malformed_or_duplicate_source(self):
        for html in ("", ROW + ROW, ROW.replace("T04", "W04"), ROW.replace("Parcial", "Disponível"),
                     ROW.replace("Parcial", "Unknown"), ROW.replace("03 ·", "16 ·")):
            with self.subTest(html=html), self.assertRaises(ValueError):
                catalogue(html)

    def test_each_case_has_one_package_in_its_own_group(self):
        self.assertEqual(assign(catalogue(ROW), TASK), {"T04": "03.1"})
        for work in ("", TASK + "\n" + TASK, TASK.replace("03.", "02."), TASK.replace("T04", "T04 D20"),
                     TASK.replace("T04", "T04 T04"), TASK + "\n" + TASK.replace("03.1", "03.2")):
            with self.subTest(work=work), self.assertRaises(ValueError):
                assign(catalogue(ROW), work)

    def test_evidence_only_counts_for_the_candidate(self):
        record = dict(case="T04", candidate=SHA, edition="OSS", reference="1.2.3", spec="045",
                      self_hosted=True, command="run scenario", recovery="late result discarded",
                      report="artifacts/timeout.log", result="pass")
        cases = catalogue(ROW)
        self.assertEqual(evidence(cases, SHA, []), set())
        self.assertEqual(evidence(cases, SHA, [record]), {"T04"})
        for override in (dict(case="W01"), dict(candidate="b" * 40), dict(self_hosted="true"),
                         dict(result="skip"), dict(reference=" "), dict(recovery=None), dict(report="")):
            with self.subTest(override=override), self.assertRaises(ValueError):
                evidence(cases, SHA, [dict(record, **override)])
        for invalid in (None, {}, [None], [record, record]):
            with self.assertRaises(ValueError):
                evidence(cases, SHA, invalid)

    def test_duplicate_package_with_different_cases(self):
        cases = catalogue(ROW + ROW.replace("T04", "T05"))
        with self.assertRaises(ValueError):
            assign(cases, TASK + "\n" + TASK.replace("T04", "T05"))

    def test_candidate_mode_requires_evidence_for_the_whole_catalogue(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "evidence.json"
            command = [sys.executable, str(SCRIPT), "--candidate", SHA, "--evidence", str(path)]
            cases = catalogue(program["MATRIX"].read_text(encoding="utf-8"))
            records = [dict(case=case, candidate=SHA, edition="test", reference="fixture", spec="example",
                            self_hosted=True, command="fixture", recovery="fixture",
                            report="fixture", result="pass") for case in cases]
            for items, expected in (([], 1), (records[:-1], 1), (records, 0), (records + records, 2)):
                path.write_text(json.dumps(items), encoding="utf-8")
                result = subprocess.run(command, capture_output=True, text=True)
                self.assertEqual(result.returncode, expected, result.stdout + result.stderr)
            for args in (command[:-2], command[:2] + command[4:], [*command, "--candidate", "1234"]):
                self.assertEqual(subprocess.run(args, capture_output=True).returncode, 2)
