"""Tests of scripts/check-docs.py: what it reports, what fails a strict run, what it writes."""

import importlib.util
import io
import tempfile
import unittest
from contextlib import redirect_stdout
from pathlib import Path

_SPEC = importlib.util.spec_from_file_location(
    "check_docs", Path(__file__).resolve().parents[1] / "check-docs.py"
)
assert _SPEC and _SPEC.loader
check_docs = importlib.util.module_from_spec(_SPEC)
_SPEC.loader.exec_module(check_docs)


def page(kind: str, title: str, body: str = "", **fields: str) -> str:
    front = {"title": f'"{title}"', "type": kind, "area": "guide", "date": "2026-12-11"}
    if kind not in check_docs.NO_SUMMARY:
        front["summary"] = '"What the reader finds."'
    front.update(fields)
    block = "\n".join(f"{name}: {value}" for name, value in front.items())
    return f"---\n{block}\n---\n\n# {title}\n\n{body}\n"


class Tree:
    """A temporary repository with a docs/ folder that satisfies the report."""

    def __init__(self) -> None:
        self._dir = tempfile.TemporaryDirectory()
        self.root = Path(self._dir.name)
        self.write("README.md", page("index", "Home", "[guides](guides/README.md)\n[specs](specs/README.md)\n"
                                     "[project](project/README.md)\n[contributing](contributing/README.md)"))
        self.write("guides/README.md", page("index", "Guides", "[runs](runs.md)"))
        self.write("guides/runs.md", page("guide", "Runs", "A run is one execution of a version."))
        self.write("contributing/README.md", page("index", "Contributing", "[standard](specification-standard.md)"))
        self.write("contributing/specification-standard.md", page("standard", "The specification standard"))
        self.write("project/README.md", page("index", "Project", "[timeline](timeline.md)"))
        check_docs.write_generated(self.root)

    def write(self, path: str, text: str) -> None:
        file = self.root / "docs" / path
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text(text, encoding="utf-8")

    def messages(self, errors_only: bool = False) -> list[str]:
        return [
            f"{finding.path}: {finding.message}"
            for finding in check_docs.findings(self.root)
            if finding.error or not errors_only
        ]

    def close(self) -> None:
        self._dir.cleanup()


class CheckDocs(unittest.TestCase):
    def setUp(self) -> None:
        self.tree = Tree()
        self.addCleanup(self.tree.close)

    def test_a_tree_that_follows_the_standard_has_no_finding(self) -> None:
        self.assertEqual(self.tree.messages(), [])

    def test_a_link_that_leads_nowhere_is_an_error(self) -> None:
        self.tree.write("guides/runs.md", page("guide", "Runs", "See [steps](steps.md)."))
        self.assertEqual(
            self.tree.messages(errors_only=True), ["guides/runs.md: link to `steps.md` leads nowhere"]
        )

    def test_a_link_inside_code_is_not_followed(self) -> None:
        self.tree.write("guides/runs.md", page("guide", "Runs", "Write `[steps](steps.md)`."))
        self.assertEqual(self.tree.messages(), [])

    def test_a_page_its_index_does_not_list_is_an_error(self) -> None:
        self.tree.write("guides/steps.md", page("guide", "Steps"))
        self.assertEqual(
            self.tree.messages(errors_only=True),
            ["guides/steps.md: `guides/README.md` does not list this page"],
        )

    def test_a_folder_without_an_index_is_an_error(self) -> None:
        self.tree.write("operations/release.md", page("runbook", "Release"))
        self.assertEqual(
            self.tree.messages(errors_only=True),
            ["operations/release.md: its folder has no `README.md` to list it"],
        )

    def test_a_page_without_front_matter_is_a_note(self) -> None:
        self.tree.write("guides/runs.md", "# Runs\n")
        self.assertEqual(self.tree.messages(errors_only=True), [])
        self.assertEqual(self.tree.messages(), ["guides/runs.md: has no front matter"])

    def test_the_title_is_the_first_heading(self) -> None:
        text = page("guide", "Runs").replace("# Runs", "# Executions")
        self.tree.write("guides/runs.md", text)
        self.assertEqual(
            self.tree.messages(), ["guides/runs.md: title differs from the first heading (`Executions`)"]
        )

    def test_a_record_is_named_with_its_day_and_lives_in_verification(self) -> None:
        self.tree.write("guides/README.md", page("index", "Guides", "[runs](runs.md)\n[note](a-measurement.md)"))
        self.tree.write("guides/a-measurement.md", page("record", "A measurement"))
        check_docs.write_generated(self.tree.root)
        self.assertEqual(
            self.tree.messages(),
            [
                "guides/a-measurement.md: a record belongs in `verification/`",
                "guides/a-measurement.md: the name of a record starts with its day, as `2026-12-11-...`",
            ],
        )

    def test_an_identifier_built_from_a_letter_and_a_number_is_a_note(self) -> None:
        body = "Task T041-18 follows FR-022-035 and ADR-0097. HTTP/2, UTF-8 and S3 are names.\n\n`T041-19` is code."
        self.tree.write("guides/runs.md", page("guide", "Runs", body))
        self.assertEqual(
            self.tree.messages(),
            [
                "guides/runs.md: identifiers built from a letter and a number, write the words in "
                "full: ADR-0097, FR-022-035, T041-18"
            ],
        )

    def test_a_specification_over_its_budget_is_a_note(self) -> None:
        self.tree.write("specs/060-long/spec.md", page(
            "specification", "Long", "word " * 1501, number="60", status="draft", area="specs"))
        check_docs.write_generated(self.tree.root)
        self.assertEqual(
            self.tree.messages(),
            ["specs/060-long/spec.md: has 1,503 words, more than the 1,500 of a specification"],
        )

    def test_a_specification_written_before_the_standard_has_no_budget(self) -> None:
        self.tree.write("specs/045-old/spec.md", page(
            "specification", "Old", "word " * 9000, number="45", status="built", area="specs",
            date="2026-11-26"))
        check_docs.write_generated(self.tree.root)
        self.assertEqual(self.tree.messages(), [])

    def test_a_plan_over_thirty_steps_is_a_note(self) -> None:
        self.tree.write("specs/060-long/spec.md", page(
            "specification", "Long", number="60", status="draft", area="specs"))
        steps = "\n".join(f"{n}.  [ ] Do thing {n}.\n    Done when it passes." for n in range(1, 32))
        self.tree.write("specs/060-long/plan.md", page("plan", "Plan: long", steps, area="specs"))
        check_docs.write_generated(self.tree.root)
        self.assertEqual(
            self.tree.messages(),
            ["specs/060-long/plan.md: has 31 steps, more than 30: split the feature"],
        )

    def test_the_specs_index_is_written_from_the_front_matter(self) -> None:
        self.tree.write("specs/060-queues/spec.md", page(
            "specification", "Named queues", number="60", status="approved", area="specs",
            release="0.4.0"))
        self.tree.write("specs/060-queues/design.md", page(
            "design", "Design: named queues", number="60", area="specs"))
        self.assertEqual(
            self.tree.messages(errors_only=True),
            ["project/timeline.md: is out of date: run `python3 scripts/check-docs.py --write`",
             "specs/README.md: is out of date: run `python3 scripts/check-docs.py --write`"],
        )
        check_docs.write_generated(self.tree.root)
        self.assertEqual(self.tree.messages(), [])
        index = (self.tree.root / "docs/specs/README.md").read_text(encoding="utf-8")
        self.assertIn(
            "| 060 | Named queues | approved | 0.4.0 | [specification](060-queues/spec.md), "
            "[design](060-queues/design.md) |",
            index,
        )
        timeline = (self.tree.root / "docs/project/timeline.md").read_text(encoding="utf-8")
        self.assertIn("*   **Specified.** [Named queues](../specs/060-queues/spec.md)", timeline)

    def test_the_design_carries_the_state_of_a_feature_without_a_specification(self) -> None:
        self.tree.write("specs/045-timeouts/design.md", page(
            "design", "Activity timeouts", number="045", area="specs", status="building"))
        self.tree.write("specs/045-timeouts/research.md", page("record", "Research", area="specs"))
        check_docs.write_generated(self.tree.root)
        self.assertEqual(self.tree.messages(), [])
        index = (self.tree.root / "docs/specs/README.md").read_text(encoding="utf-8")
        self.assertIn(
            "| 045 | Activity timeouts | building |  | [design](045-timeouts/design.md), "
            "[1 notes](045-timeouts/) |", index)

    def test_contracts_of_a_feature_are_not_pages(self) -> None:
        self.tree.write("specs/060-queues/spec.md", page(
            "specification", "Named queues", number="60", status="draft", area="specs"))
        self.tree.write("specs/060-queues/contracts/errors.md", "| code | meaning |\n")
        check_docs.write_generated(self.tree.root)
        self.assertEqual(self.tree.messages(), [])

    def test_strict_fails_on_an_error_and_not_on_a_note(self) -> None:
        self.tree.write("guides/runs.md", "# Runs\n")
        with redirect_stdout(io.StringIO()):
            self.assertEqual(check_docs.main(["--root", str(self.tree.root), "--strict"]), 0)
        self.tree.write("guides/runs.md", page("guide", "Runs", "[gone](gone.md)"))
        out = io.StringIO()
        with redirect_stdout(out):
            self.assertEqual(check_docs.main(["--root", str(self.tree.root), "--strict"]), 1)
            self.assertEqual(check_docs.main(["--root", str(self.tree.root)]), 0)
        self.assertIn("docs/guides/runs.md: error: link to `gone.md` leads nowhere", out.getvalue())

    def test_a_path_limits_the_report(self) -> None:
        self.tree.write("guides/runs.md", "# Runs\n")
        out = io.StringIO()
        with redirect_stdout(out):
            check_docs.main(["--root", str(self.tree.root), "docs/project"])
        self.assertNotIn("guides/runs.md", out.getvalue())
        self.assertIn("0 errors and 0 notes", out.getvalue())


if __name__ == "__main__":
    unittest.main()
