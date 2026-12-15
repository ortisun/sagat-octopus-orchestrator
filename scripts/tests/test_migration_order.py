"""The migration order check reads file names and blob ids only: no database, no build."""
import importlib.util
from pathlib import Path
import re
import unittest

ROOT = Path(__file__).resolve().parents[2]
SPEC = importlib.util.spec_from_file_location("migration_order", ROOT / "scripts" / "check-migration-order.py")
MODULE = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(MODULE)


def tree(*migrations, readme=True):
    """Files of a migrations directory: each migration as (version, name) or (version, name, up blob)."""
    files = {"README.md": "r"} if readme else {}
    for migration in migrations:
        version, name, up = (*migration, None)[:3]
        files[f"{version}_{name}.up.sql"] = up or f"up-{version}"
        files[f"{version}_{name}.down.sql"] = f"down-{version}"
    return files


def parsed(*migrations):
    migrations, errors = MODULE.parse(tree(*migrations))
    assert errors == [], errors
    return migrations


class Tree(unittest.TestCase):
    def test_a_tree_of_pairs_parses_with_no_error(self):
        migrations, errors = MODULE.parse(tree((20261008000000, "identity"), (20261009000000, "definitions")))
        self.assertEqual(errors, [])
        self.assertEqual(sorted(migrations), [20261008000000, 20261009000000])

    def test_a_migration_without_its_down_or_its_up_is_refused(self):
        for missing in ("down", "up"):
            with self.subTest(missing=missing):
                files = tree((20261008000000, "identity"))
                del files[f"20261008000000_identity.{missing}.sql"]
                _, errors = MODULE.parse(files)
                self.assertEqual(len(errors), 1)
                self.assertIn(f"the {missing} migration is missing", errors[0])

    def test_two_migrations_with_one_version_are_reported_once(self):
        files = {**tree((20270219000000, "platform_security_audit")), **tree((20270219000000, "step_log_carry"))}
        _, errors = MODULE.parse(files)
        self.assertEqual(len(errors), 1)
        self.assertIn("version 20270219000000 is used by two migrations", errors[0])

    def test_a_file_that_is_not_a_migration_is_refused(self):
        for name in ("20261008000000_identity.sql", "2026100800000_short.up.sql", "20261008000000_Upper.up.sql",
                     "notes.txt"):
            with self.subTest(name=name):
                _, errors = MODULE.parse({**tree(), name: "x"})
                self.assertEqual(len(errors), 1)
                self.assertIn("not a migration file", errors[0])


class Order(unittest.TestCase):
    def test_a_migration_above_the_newest_of_the_reference_passes(self):
        reference = parsed((20261008000000, "identity"), (20261220000000, "reveal"))
        head = parsed((20261008000000, "identity"), (20261220000000, "reveal"), (20270101000000, "next"))
        self.assertEqual(MODULE.compare(reference, head, "v0.2.0"), [])

    def test_a_migration_below_the_newest_of_the_reference_is_refused(self):
        reference = parsed((20261008000000, "identity"), (20270211000300, "heartbeat"))
        head = parsed((20261008000000, "identity"), (20270207000100, "rate_key"), (20270211000300, "heartbeat"))
        errors = MODULE.compare(reference, head, "origin/develop")
        self.assertEqual(len(errors), 1)
        self.assertIn("20270207000100_rate_key: sorts below 20270211000300", errors[0])
        self.assertIn("origin/develop", errors[0])

    def test_a_migration_of_the_reference_that_is_gone_or_renamed_is_refused(self):
        reference = parsed((20261008000000, "identity"), (20261009000000, "definitions"))
        gone = parsed((20261008000000, "identity"))
        renamed = parsed((20261008000000, "identity"), (20261009000000, "workflow_definitions"))
        self.assertIn("missing here", MODULE.compare(reference, gone, "v0.2.0")[0])
        self.assertIn("a migration is never renamed", MODULE.compare(reference, renamed, "v0.2.0")[0])

    def test_an_up_migration_changed_since_the_reference_is_refused_and_a_down_is_not(self):
        reference = parsed((20261008000000, "identity", "old"))
        changed = parsed((20261008000000, "identity", "new"))
        errors = MODULE.compare(reference, changed, "v0.2.0")
        self.assertEqual(len(errors), 1)
        self.assertIn("changed since v0.2.0", errors[0])
        down_changed = tree((20261008000000, "identity", "old"))
        down_changed["20261008000000_identity.down.sql"] = "another down"
        self.assertEqual(MODULE.compare(reference, MODULE.parse(down_changed)[0], "v0.2.0"), [])

    def test_a_hotfix_merged_forward_may_sort_below_the_newest_when_it_is_proved(self):
        reference = parsed((20261008000000, "identity"), (20270211000300, "heartbeat"))
        head = parsed((20261008000000, "identity"), (20270207000100, "fix"), (20270211000300, "heartbeat"))
        self.assertEqual(MODULE.compare(reference, head, "origin/develop", {20270207000100: None}), [])
        errors = MODULE.compare(
            reference, head, "origin/develop", {20270207000100: "its files are not identical to the ones at v0.3.1"}
        )
        self.assertEqual(len(errors), 1)
        self.assertIn("hotfix header is not proved: its files are not identical to the ones at v0.3.1", errors[0])

    def test_the_hotfix_header_is_the_first_line_and_names_a_release(self):
        self.assertEqual(MODULE.HOTFIX.match("-- hotfix: 0.3.1\nALTER TABLE t ADD c int;")[1], "0.3.1")
        self.assertIsNone(MODULE.HOTFIX.match("-- a comment\n-- hotfix: 0.3.1\n"))
        self.assertIsNone(MODULE.HOTFIX.match("-- hotfix: 0.3\n"))
        self.assertIsNone(MODULE.HOTFIX.match("-- hotfix: 0.3.1 and more\n"))

    def test_an_empty_reference_accepts_anything(self):
        self.assertEqual(MODULE.compare({}, parsed((20261008000000, "identity")), "v0.0.0"), [])


class Hotfix(unittest.TestCase):
    """`hotfix_status` against a repository of its own: a tag v0.3.1 holding a hotfix migration."""

    def setUp(self):
        import subprocess
        import tempfile

        self.directory = tempfile.TemporaryDirectory()
        self.root = Path(self.directory.name)
        self.saved = MODULE.ROOT
        MODULE.ROOT = self.root
        self.migrations = self.root / MODULE.DIRECTORY
        self.migrations.mkdir(parents=True)
        self.up = self.migrations / "20270207000100_fix.up.sql"
        self.down = self.migrations / "20270207000100_fix.down.sql"
        self.up.write_text("-- hotfix: 0.3.1\nALTER TABLE t ADD COLUMN c int;\n")
        self.down.write_text("ALTER TABLE t DROP COLUMN c;\n")
        run = lambda *a: subprocess.run(["git", "-C", str(self.root), *a], check=True, capture_output=True)
        run("init", "-q")
        run("-c", "user.name=t", "-c", "user.email=t@example.invalid", "add", ".")
        run("-c", "user.name=t", "-c", "user.email=t@example.invalid", "commit", "-q", "-m", "hotfix")
        run("tag", "v0.3.1")

    def tearDown(self):
        MODULE.ROOT = self.saved
        self.directory.cleanup()

    def status(self):
        head, errors = MODULE.parse(MODULE.files_at(MODULE.WORKTREE))
        self.assertEqual(errors, [])
        return MODULE.hotfix_status(MODULE.WORKTREE, head)

    def test_a_file_identical_to_the_one_at_its_tag_is_proved(self):
        self.assertEqual(self.status(), {20270207000100: None})

    def test_a_changed_down_file_is_not_proved(self):
        self.down.write_text("ALTER TABLE t DROP COLUMN c CASCADE;\n")
        self.assertIn("not identical to the ones at v0.3.1", self.status()[20270207000100])

    def test_a_header_naming_a_release_without_a_tag_is_not_proved(self):
        self.up.write_text("-- hotfix: 0.3.2\nALTER TABLE t ADD COLUMN c int;\n")
        self.assertIn("there is no tag v0.3.2", self.status()[20270207000100])

    def test_a_migration_without_the_header_is_not_a_hotfix(self):
        self.up.write_text("ALTER TABLE t ADD COLUMN c int;\n")
        self.assertEqual(self.status(), {})


class Workflow(unittest.TestCase):
    def test_every_pull_request_and_every_release_push_runs_the_check(self):
        """The job waits for no selection and has no gate: a migration added on any pull request is checked against
        the tip of the base branch (HEAD^1 of the merge commit) and the last release tag; a push of main, a release
        branch, a hotfix or a tag against the last release tag."""
        workflow = (ROOT / ".github" / "workflows" / "ci.yml").read_text()
        block = re.search(r"(?ms)^  migration-order:\n(.*?)(?=^  [a-z0-9-]+:\n|\Z)", workflow)
        self.assertIsNotNone(block, "ci.yml has a job migration-order")
        body = block.group(1)
        self.assertNotRegex(body, r"(?m)^    (if|needs):")
        self.assertIn("fetch-depth: 0", body)
        self.assertIn('scripts/check-migration-order.py --head HEAD --base "$(git rev-parse HEAD^1)"', body)
        self.assertIn("scripts/check-migration-order.py --head HEAD\n", body)


if __name__ == "__main__":
    unittest.main()
