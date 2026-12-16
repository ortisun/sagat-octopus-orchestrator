"""Tests of .claude/hooks/guard-bash.py: what it refuses, and that it judges the checkout a
command acts on, not the one the session started in."""

import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

HOOK = Path(__file__).resolve().parents[2] / ".claude" / "hooks" / "guard-bash.py"
TRAILER = "Co-Authored" + "-By: someone <a@b>"


def decision(command: str, cwd: Path) -> str:
    done = subprocess.run(
        [sys.executable, str(HOOK)],
        input=json.dumps({"tool_input": {"command": command}, "cwd": str(cwd)}),
        capture_output=True,
        text=True,
        check=True,
    )
    if not done.stdout.strip():
        return "allow"
    return json.loads(done.stdout)["hookSpecificOutput"]["permissionDecision"]


class GuardBash(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls._dir = tempfile.TemporaryDirectory()
        base = Path(cls._dir.name)
        cls.protected = base / "main-checkout"
        cls.feature = base / "worktree"
        for path, branch in ((cls.protected, "develop"), (cls.feature, "feature/001-example")):
            path.mkdir()
            subprocess.run(["git", "init", "-q", "-b", branch, str(path)], check=True)

    @classmethod
    def tearDownClass(cls) -> None:
        cls._dir.cleanup()

    def test_a_commit_on_develop_is_refused(self) -> None:
        self.assertEqual(decision("git commit -m x", self.protected), "deny")
        self.assertEqual(decision("git merge feature/001-example", self.protected), "deny")

    def test_a_commit_on_a_feature_branch_is_allowed(self) -> None:
        self.assertEqual(decision("git commit -m x", self.feature), "allow")

    def test_the_branch_judged_is_the_one_the_command_acts_on(self) -> None:
        # A session whose own checkout is on develop commits into a worktree on a feature branch.
        self.assertEqual(decision(f"cd {self.feature} && git add -A && git commit -m x", self.protected), "allow")
        self.assertEqual(decision(f"git -C {self.feature} commit -m x", self.protected), "allow")
        # And the other way round: `-C` and `cd` do not get a commit onto develop.
        self.assertEqual(decision(f"git -C {self.protected} commit -m x", self.feature), "deny")
        self.assertEqual(decision(f"cd {self.protected} && git commit -m x", self.feature), "deny")
        self.assertEqual(decision(f"git -C {self.protected} -c user.name=a merge x", self.feature), "deny")

    def test_a_push_to_a_protected_branch_is_refused(self) -> None:
        self.assertEqual(decision("git push origin develop", self.feature), "deny")
        self.assertEqual(decision("git push origin HEAD:refs/heads/main", self.feature), "deny")
        self.assertEqual(decision(f"git -C {self.protected} push", self.feature), "deny")
        self.assertEqual(decision("git push -u origin feature/001-example", self.feature), "allow")

    def test_a_force_push_asks(self) -> None:
        self.assertEqual(decision("git push --force-with-lease origin feature/001-example", self.feature), "ask")

    def test_the_trailer_and_skipped_hooks_are_refused(self) -> None:
        self.assertEqual(decision(f"git commit -m 'x\n\n{TRAILER}'", self.feature), "deny")
        self.assertEqual(decision("git commit --no-verify -m x", self.feature), "deny")

    def test_the_shared_machine_is_guarded(self) -> None:
        self.assertEqual(decision("cargo clean", self.feature), "deny")
        self.assertEqual(decision("CARGO_TARGET_DIR=/tmp/t cargo clean", self.feature), "allow")
        self.assertEqual(decision("docker system prune -f", self.feature), "deny")
        self.assertEqual(decision("rm -rf ~", self.feature), "deny")

    def test_an_ordinary_command_is_allowed(self) -> None:
        self.assertEqual(decision("cargo test -p sagat-domain leases", self.feature), "allow")
        self.assertEqual(decision("git status", self.protected), "allow")


if __name__ == "__main__":
    unittest.main()
