"""The release-notes check reads the --help texts, the notes and the history as text: no build."""
import importlib.util
from pathlib import Path
import re
import unittest

ROOT = Path(__file__).resolve().parents[2]
SPEC = importlib.util.spec_from_file_location("release_notes", ROOT / "scripts" / "check-release-notes.py")
MODULE = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(MODULE)

ENGINE_BEFORE = """\
const HELP: &str = r#"
ENVIRONMENT (serve):
    SAGAT_ADMIN_ADDR                  admin listen address [127.0.0.1:9091]
    SAGAT_LAKE_ENABLED                let a run carry an Apache Iceberg write [false]
    SAGAT_SCHEDULER_FAIRNESS          share each pass between tenants by weight [true]
"#;
"""

ENGINE = """\
const HELP: &str = r#"
ENVIRONMENT (serve):
    SAGAT_ADMIN_ADDR                  admin listen address [127.0.0.1:9091]
    SAGAT_LAKE_ENABLED                let a run carry an Apache Iceberg write [false]
    SAGAT_SCHEDULER_FAIRNESS          share each pass between tenants by weight [true]
    SAGAT_SCHEDULES_ENABLED           fire schedules from this replica [true]
    SAGAT_SCHEDULES_AUTO_HANDOVER     the deployment runs the job of the automatic handover; exported only, as
                                      trigger_schedule_auto_handover_expected [true]
    SAGAT_EVENT_TRANSPORT             nats, redis or none
"#;

fn read(get: Lookup<'_>) {
    let lake = flag(get, "SAGAT_LAKE_ENABLED")?;
    let schedules = flag_or(get, "SAGAT_SCHEDULES_ENABLED", true)?;
    let fair = match get("SAGAT_SCHEDULER_FAIRNESS") {
        None => true,
        Some(_) => flag(get, "SAGAT_SCHEDULER_FAIRNESS")?,
    };
}
"""

CONTROL_PLANE = """\
const HELP: &str = r#"
    SAGAT_ADMIN_ADDR                  admin listen address [127.0.0.1:9090]
    SAGAT_SCHEDULES_ENABLED           serve the schedule routes [true]
"#;
"""

NOTES = """\
# Changes since 0.2.0

| Schedules | on | `SAGAT_SCHEDULES_ENABLED=true` |
| Automatic handover | on | `SAGAT_SCHEDULES_AUTO_HANDOVER=true` |
"""

RELEASES = {"docs/releases/0.2.0.md": "---\ntitle: x\n---\n\n# 0.2.0\n", "docs/releases/0.1.0.md": "# Sagat 0.1.0\n"}


def head(engine=ENGINE, control_plane=CONTROL_PLANE):
    return {"apps/execution-engine/src/cli.rs": engine, "apps/control-plane/src/cli.rs": control_plane}


def run(engine=ENGINE, control_plane=CONTROL_PLANE, notes=NOTES, releases=None, before=ENGINE_BEFORE):
    return MODULE.check(
        head(engine, control_plane),
        {"apps/execution-engine/src/cli.rs": before},
        "docs/releases/unreleased.md",
        notes,
        RELEASES if releases is None else releases,
        "0.2.0",
        "v0.2.0",
    )


class Check(unittest.TestCase):
    def test_complete_notes_pass(self):
        self.assertEqual(run(), [])

    def test_a_new_switch_on_by_default_must_be_named(self):
        errors = run(notes=NOTES.replace("SAGAT_SCHEDULES_AUTO_HANDOVER", "the handover"))
        self.assertEqual(len(errors), 1, errors)
        self.assertIn("does not name SAGAT_SCHEDULES_AUTO_HANDOVER", errors[0])
        self.assertIn("absent at v0.2.0", errors[0])

    def test_the_default_of_a_wrapped_entry_is_read_from_its_last_line(self):
        entries = MODULE.help_entries(ENGINE)
        self.assertEqual(entries["SAGAT_SCHEDULES_AUTO_HANDOVER"], ["true"])
        self.assertEqual(entries["SAGAT_EVENT_TRANSPORT"], [None])

    def test_a_switch_turned_from_off_to_on_must_be_named(self):
        engine = ENGINE.replace("Iceberg write [false]", "Iceberg write [true]").replace(
            'flag(get, "SAGAT_LAKE_ENABLED")', 'flag_or(get, "SAGAT_LAKE_ENABLED", true)'
        )
        errors = run(engine=engine)
        self.assertEqual(len(errors), 1, errors)
        self.assertIn("does not name SAGAT_LAKE_ENABLED", errors[0])
        self.assertIn("not on ([false])", errors[0])

    def test_a_switch_already_on_at_the_tag_needs_no_note(self):
        self.assertFalse(any("SAGAT_SCHEDULER_FAIRNESS" in error for error in run()))

    def test_a_name_inside_a_longer_name_does_not_count(self):
        notes = NOTES.replace("SAGAT_SCHEDULES_ENABLED=", "SAGAT_SCHEDULES_ENABLED_LATER=")
        self.assertTrue(any("does not name SAGAT_SCHEDULES_ENABLED:" in error for error in run(notes=notes)))

    def test_the_help_must_state_the_default_the_code_reads(self):
        engine = ENGINE.replace('flag_or(get, "SAGAT_SCHEDULES_ENABLED", true)', 'flag(get, "SAGAT_SCHEDULES_ENABLED")')
        errors = run(engine=engine)
        self.assertTrue(
            any("SAGAT_SCHEDULES_ENABLED is false unless set; the help says [true]" in error for error in errors), errors
        )

    def test_a_variable_the_code_also_reads_another_way_is_not_compared(self):
        """SAGAT_SCHEDULER_FAIRNESS is read through `flag` only when it is set; unset it is on, as the help says."""
        self.assertFalse(any("SAGAT_SCHEDULER_FAIRNESS" in error for error in run()))

    def test_a_switch_must_not_be_on_in_one_binary_and_off_in_another(self):
        errors = run(control_plane=CONTROL_PLANE.replace("schedule routes [true]", "schedule routes [false]"))
        self.assertTrue(any("SAGAT_SCHEDULES_ENABLED is on in one binary and off in another" in e for e in errors))

    def test_other_defaults_may_differ_between_binaries(self):
        self.assertFalse(any("SAGAT_ADMIN_ADDR" in error for error in run()))

    def test_missing_notes_for_a_raised_version_are_an_error(self):
        errors = MODULE.check(head(), {}, "docs/releases/0.3.0.md", None, RELEASES, "0.3.0", "v0.2.0")
        self.assertEqual(errors, ["docs/releases/0.3.0.md is missing: the workspace is at 0.3.0 and the last tag is v0.2.0"])

    def test_the_notes_of_a_version_name_it_in_their_first_heading(self):
        releases = dict(RELEASES, **{"docs/releases/0.3.0.md": "# 0.3.1\n\nThe notes of 0.3.0.\n"})
        errors = run(releases=releases)
        self.assertEqual(errors, ["docs/releases/0.3.0.md: its first heading does not name 0.3.0 ('0.3.1')"])

    def test_a_longer_version_in_the_heading_does_not_name_a_shorter_one(self):
        releases = {"docs/releases/0.3.0.md": "# 10.3.0\n"}
        self.assertEqual(len(run(releases=releases)), 1)


class Repository(unittest.TestCase):
    def test_the_repository_passes(self):
        self.assertEqual(MODULE.main([]), 0)


class Workflow(unittest.TestCase):
    def test_every_pull_request_and_every_release_push_runs_the_check_with_the_tags(self):
        workflow = (ROOT / ".github" / "workflows" / "ci.yml").read_text()
        block = re.search(r"(?ms)^  release-notes:\n(.*?)(?=^  [a-z0-9-]+:\n|\Z)", workflow)
        self.assertIsNotNone(block, "ci.yml has a job release-notes")
        body = block.group(1)
        self.assertNotRegex(body, r"(?m)^    (if|needs):")
        self.assertIn("fetch-depth: 0", body)
        self.assertIn("python3 scripts/check-release-notes.py", body)


if __name__ == "__main__":
    unittest.main()
