"""The migration order check reads file names and blob ids only: no database, no build."""
import importlib.util
import hashlib
import json
from unittest.mock import patch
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


class DatabaseInventory(unittest.TestCase):
    def setUp(self):
        self.head = parsed((20261008000000, "identity"), (20261009000000, "definitions"))
        self.rows = [[v, True, hashlib.sha384(b"SELECT 1;\r\n").hexdigest()] for v in self.head]

    def check_rows(self, rows, total=None, hotfixes=None):
        value = json.dumps({"total": len(rows) if total is None else total, "rows": rows})
        with patch.object(MODULE, "text_at", return_value="SELECT 1;\r\n"):
            return MODULE.check_inventory(value, MODULE.WORKTREE, self.head, hotfixes)

    def test_current_and_upgradeable_are_accepted(self):
        self.assertEqual(self.check_rows(self.rows), [])
        self.assertEqual(self.check_rows(self.rows[:1]), [])

    def test_a_proved_hotfix_can_fill_a_gap(self):
        self.assertTrue(self.check_rows(self.rows[1:]))
        self.assertEqual(self.check_rows(self.rows[1:], hotfixes={self.rows[0][0]: {self.rows[0][0]}}), [])

    def test_invalid_inventories_are_refused_without_printing_the_input(self):
        first, second = self.rows
        for rows in [[], [first, first], [second, first], [[first[0], False, first[2]]],
                     [[first[0], True, "0" * 96]], [[first[0], 1, first[2]]],
                     [[20261220000000, True, first[2]]], [["private-value"]], [None]]:
            with self.subTest(rows=rows):
                errors = self.check_rows(rows)
                self.assertTrue(errors)
                self.assertNotIn("private-value", str(errors))
        self.assertTrue(self.check_rows(self.rows, total=3))
        self.assertTrue(MODULE.check_inventory("{", MODULE.WORKTREE, self.head, {}))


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
        # proved by tag v0.3.1, whose migrations stop at 20270207000100: develop's newest is not part of it
        release = {20261008000000, 20270207000100}
        self.assertEqual(MODULE.compare(reference, head, "origin/develop", {20270207000100: release}), [])
        errors = MODULE.compare(
            reference, head, "origin/develop", {20270207000100: "its files are not identical to the ones at v0.3.1"}
        )
        self.assertEqual(len(errors), 1)
        self.assertIn("hotfix header that is not proved: its files are not identical to the ones at v0.3.1", errors[0])

    def test_the_hotfix_header_is_the_first_line_or_the_second_after_no_transaction(self):
        release = MODULE.hotfix_release
        self.assertEqual(release("-- hotfix: 0.3.1\nALTER TABLE t ADD c int;"), "0.3.1")
        self.assertEqual(release("-- no-transaction\n-- hotfix: 0.3.1\nCREATE INDEX CONCURRENTLY i ON t (c);"), "0.3.1")
        self.assertEqual(release("-- no-transaction\r\n-- hotfix: 0.3.1\r\n"), "0.3.1")
        self.assertIsNone(release("-- a comment\n-- hotfix: 0.3.1\n"))
        self.assertIsNone(release("ALTER TABLE t ADD c int; -- hotfix: 0.3.1"))

    def test_a_header_that_names_no_release_is_still_a_header(self):
        # migrate exempts anything that starts with the prefix, so the check must see the same files
        for text in ("-- hotfix: 0.3\n", "-- hotfix: v0.3.1\n", "-- hotfix: 0.3.1 (index)\n", "-- hotfix: \n"):
            self.assertEqual(MODULE.hotfix_release(text), "", text)

    def test_the_hotfix_being_made_still_sorts_above_the_release_it_patches(self):
        # hotfix/0.2.1 proves its header by --hotfix-release, but v0.2.0's newest is part of its release
        reference = parsed((20261008000000, "identity"), (20261220000000, "reveal"))
        head = parsed((20261008000000, "identity"), (20261215000000, "fix"), (20261220000000, "reveal"))
        errors = MODULE.compare(reference, head, "v0.2.0", {20261215000000: set(head)})
        self.assertEqual(len(errors), 1)
        self.assertIn("20261215000000_fix: sorts below 20261220000000", errors[0])

    def test_an_unproved_header_above_the_newest_is_refused_too(self):
        reference = parsed((20261008000000, "identity"))
        head = parsed((20261008000000, "identity"), (20270301000000, "next"))
        errors = MODULE.compare(reference, head, "origin/develop", {20270301000000: "its header names 9.9.9"})
        self.assertEqual(len(errors), 1)
        self.assertIn("20270301000000_next: new since origin/develop with a hotfix header that is not proved", errors[0])

    def test_a_proved_header_on_a_migration_the_reference_holds_is_not_judged_again(self):
        reference = parsed((20261008000000, "identity"))
        self.assertEqual(MODULE.compare(reference, reference, "v0.3.1", {20261008000000: "anything"}), [])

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
        # a head whose workspace version names an untagged release proves nothing by itself
        (self.root / "Cargo.toml").write_text('[workspace.package]\nversion = "0.3.2"\n')
        settings = ["-c", "user.name=t", "-c", "user.email=t@example.invalid", "-c", "commit.gpgsign=false",
                    "-c", "tag.gpgSign=false"]
        run = lambda *a: subprocess.run(["git", "-C", str(self.root), *settings, *a], check=True, capture_output=True)
        self.git = run
        run("init", "-q")
        run("add", ".")
        run("commit", "-q", "-m", "hotfix")
        run("tag", "v0.3.1")

    def tearDown(self):
        MODULE.ROOT = self.saved
        self.directory.cleanup()

    def status(self, unreleased=None):
        head, errors = MODULE.parse(MODULE.files_at(MODULE.WORKTREE))
        self.assertEqual(errors, [])
        status, unreadable = MODULE.hotfix_status(MODULE.WORKTREE, head, unreleased)
        self.assertEqual(unreadable, [])
        return status

    def test_a_file_identical_to_the_one_at_its_tag_is_proved_by_its_release(self):
        self.assertEqual(self.status(), {20270207000100: {20270207000100}})

    def test_a_changed_down_file_is_not_proved(self):
        self.down.write_text("ALTER TABLE t DROP COLUMN c CASCADE;\n")
        self.assertIn("not identical to the ones at v0.3.1", self.status()[20270207000100])

    def test_a_header_naming_a_release_without_a_tag_is_not_proved(self):
        self.up.write_text("-- hotfix: 0.3.9\nALTER TABLE t ADD COLUMN c int;\n")
        self.assertIn("has no tag v0.3.9 and is not the hotfix being made", self.status()[20270207000100])

    def test_the_workspace_version_of_the_head_proves_nothing(self):
        self.up.write_text("-- hotfix: 0.3.2\nALTER TABLE t ADD COLUMN c int;\n")
        self.assertIn("is not the hotfix being made", self.status()[20270207000100])

    def test_the_hotfix_being_made_is_proved_only_by_the_release_ci_names(self):
        self.up.write_text("-- hotfix: 0.3.2\nALTER TABLE t ADD COLUMN c int;\n")
        self.assertEqual(self.status(unreleased="0.3.2"), {20270207000100: {20270207000100}})
        self.assertIsInstance(self.status(unreleased="0.3.3")[20270207000100], str)

    def test_a_release_the_head_holds_in_full_is_a_reference_even_when_describe_does_not_reach_it(self):
        # v0.3.2 adds a migration the working tree does not hold: only v0.3.1 is held in full
        extra_up = self.migrations / "20270301000000_extra.up.sql"
        extra_down = self.migrations / "20270301000000_extra.down.sql"
        extra_up.write_text("SELECT 1;\n")
        extra_down.write_text("SELECT 1;\n")
        self.git("add", ".")
        self.git("commit", "-q", "-m", "0.3.2")
        self.git("tag", "v0.3.2")
        extra_up.unlink()
        extra_down.unlink()
        head = MODULE.parse(MODULE.files_at(MODULE.WORKTREE))[0]
        self.assertEqual(MODULE.merged_releases(head), ["v0.3.1"])
        # describe reaches v0.3.2; v0.3.1 is added as held in full, and the base comes last
        self.assertEqual(MODULE.references_for(head, MODULE.WORKTREE, None, "origin/develop"),
                         ["v0.3.2", "v0.3.1", "origin/develop"])
        self.assertEqual(MODULE.references_for(head, MODULE.WORKTREE, "v0.3.2", None), ["v0.3.2"])

    def test_a_file_with_lone_carriage_returns_has_no_header_as_for_migrate(self):
        self.up.write_bytes(b"-- no-transaction\r-- hotfix: 0.3.1\rCREATE INDEX CONCURRENTLY i ON t (c);\r")
        self.assertEqual(self.status(), {})

    def test_a_header_that_names_no_release_is_not_proved(self):
        self.up.write_text("-- hotfix: 0.3.1 (index)\nALTER TABLE t ADD COLUMN c int;\n")
        self.assertIn("nothing else on its line", self.status()[20270207000100])

    def test_an_up_file_that_is_not_utf8_is_reported_by_name(self):
        self.up.write_bytes(b"-- hotfix: 0.3.1\n\xff\xfe\n")
        head, _ = MODULE.parse(MODULE.files_at(MODULE.WORKTREE))
        status, unreadable = MODULE.hotfix_status(MODULE.WORKTREE, head)
        self.assertEqual(unreadable, ["20270207000100_fix.up.sql: not UTF-8 text"])

    def test_a_migration_without_the_header_is_not_a_hotfix(self):
        self.up.write_text("ALTER TABLE t ADD COLUMN c int;\n")
        self.assertEqual(self.status(), {})


class Workflow(unittest.TestCase):
    def test_ci_reads_the_hotfix_release_from_the_event(self):
        workflow = (ROOT / ".github" / "workflows" / "ci.yml").read_text()
        block = re.search(r"(?ms)^  migration-order:\n(.*?)(?=^  [a-z0-9-]+:\n|\Z)", workflow).group(1)
        self.assertIn("arguments=(--head HEAD --hotfix-release-from-ci)", block)
        self.assertNotRegex(block, r"--hotfix-release(?!-from-ci)")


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
        self.assertIn("arguments=(--head HEAD --hotfix-release-from-ci)", body)
        self.assertIn('if [ "$GITHUB_EVENT_NAME" = pull_request ]; then\n            arguments+=(--base "$(git rev-parse HEAD^1)")', body)
        self.assertIn('python3 scripts/check-migration-order.py "${arguments[@]}"', body)



class HotfixReleaseForCi(unittest.TestCase):
    """The hotfix release being made, read from the CI event: only from a hotfix branch into main, and on main."""

    def release(self, event, ref=None, head_ref=None, base_ref=None):
        return MODULE.hotfix_release_for_ci(event, ref, head_ref, base_ref, lambda: "0.3.0")

    def test_events(self):
        cases = [
            (("pull_request", None, "hotfix/0.3.1", "main"), "0.3.1"),
            (("pull_request", None, "hotfix/0.3.1", "develop"), None),
            (("pull_request", None, "hotfix/0.3.1", "release/0.4.0"), None),
            (("pull_request", None, "feature/hotfix/0.3.1", "main"), None),
            (("pull_request", None, "hotfix/0.3.1-x", "main"), None),
            (("pull_request", None, "release/0.3.0", "main"), None),
            (("push", "refs/heads/hotfix/0.3.2"), "0.3.2"),
            (("push", "refs/heads/main"), "0.3.0"),
            (("push", "refs/heads/release/0.3.0"), None),
            (("push", "refs/heads/develop"), None),
            (("push", "refs/tags/v0.3.1"), None),
            (("workflow_dispatch", "refs/heads/main"), None),
        ]
        for arguments, expected in cases:
            self.assertEqual(self.release(*arguments), expected, arguments)

    def test_the_workspace_version_is_read_only_on_main(self):
        def fail():
            raise AssertionError("read the workspace version")

        self.assertIsNone(MODULE.hotfix_release_for_ci("pull_request", None, "feature/x", "develop", fail))
        self.assertIsNone(MODULE.hotfix_release_for_ci("push", "refs/heads/hotfix/x", None, None, fail))


if __name__ == "__main__":
    unittest.main()
