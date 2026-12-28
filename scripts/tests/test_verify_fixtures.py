"""Prove verification prepares only the fixtures used by the selected process tests."""

from pathlib import Path
import subprocess
import tempfile
import unittest


VERIFY = Path(__file__).resolve().parents[1] / "verify.sh"


class VerificationFixtures(unittest.TestCase):
    def invoke(self, *flags, targets="", cached=False, fail_build=False):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            for program, body in {
                "git": "pwd",
                "df": "printf 'header\\nvolume 0 0 30000000\\n'",
                "python3": """if [ "$1" = scripts/select-test-targets.py ]; then
  printf 'full=false\\nscripts=false\\ncrates=\\ntargets=%s\\n' "$TARGETS"
fi""",
                "cargo": 'echo "cargo $*" >> calls',
                "docker": """echo "docker $*" >> calls
if [ "$1" = image ]; then exit "$MISSING"; fi
exit "$BUILD_RESULT" """,
            }.items():
                command = root / program
                command.write_text("#!/bin/sh\n" + body + "\n")
                command.chmod(0o700)
            (root / "calls").touch()
            result = subprocess.run(
                ["bash", str(VERIFY), *flags],
                cwd=root,
                env={
                    "PATH": f"{folder}:/usr/bin:/bin",
                    "CARGO_TARGET_DIR": str(root / "private"),
                    "TARGETS": targets,
                    "MISSING": str(int(not cached)),
                    "BUILD_RESULT": str(int(fail_build)),
                },
                capture_output=True,
                text=True,
                timeout=15,
            )
            self.assertEqual(result.returncode, int(fail_build), result.stdout + result.stderr)
            return (root / "calls").read_text().splitlines()

    def test_workspace_prepares_all_process_fixtures_before_tests(self):
        calls = self.invoke("--all")
        self.assertIn("cargo test --workspace --locked --no-fail-fast", calls[-1])
        setup = "\n".join(calls[:-1])
        for name in ("database-runner", "control-plane", "execution-engine"):
            self.assertIn(f"--bin {name}", setup)
        for kind in ("builder", "runtime"):
            self.assertIn(f"docker build -f runners/dotnet/Dockerfile.{kind}", setup)

    def test_scoped_verification_and_cached_images(self):
        for target in ("integration_database_runner", "e2e_database_connections"):
            calls = self.invoke(targets=target)
            self.assertIn("cargo build -p sagat-database-runner --bin database-runner --locked", calls)
            self.assertEqual(len(calls), 2)
        calls = self.invoke(targets="integration_schedules_bulk_operations")
        self.assertIn("--bin execution-engine", calls[0])
        self.assertIn("--bin control-plane", calls[0])
        for prefix in ("integration", "e2e", "fault"):
            calls = self.invoke(targets=f"{prefix}_inline_code_sandbox", cached=True)
            self.assertEqual(sum(c.startswith("docker image inspect ") for c in calls), 2)
            self.assertFalse(any("build" in c.split() for c in calls))

    def test_no_fixtures_for_unrelated_checks_or_no_tests(self):
        self.assertEqual(len(self.invoke(targets="contract_rest_inline_code_sandbox")), 1)
        calls = self.invoke("--all", "--no-tests")
        self.assertFalse(any(c.startswith(("cargo build", "docker ")) for c in calls))

    def test_image_failure_is_reported_even_if_other_checks_pass(self):
        self.invoke(targets="e2e_inline_code_sandbox", fail_build=True)
