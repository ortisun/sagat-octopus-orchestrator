"""What test-released-sdk-compat.sh would play, and that a release runs it. These cases read the release tags."""
from pathlib import Path
import os
import re
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]
SCRIPT = ROOT / "scripts" / "test-released-sdk-compat.sh"
SCENARIOS = "tests/contract/sdk-conformance/scenarios"


def run(*arguments, script=SCRIPT, **environment):
    kept = {key: value for key, value in os.environ.items() if not key.startswith(("SAGAT_", "CARGO_TARGET_DIR"))}
    return subprocess.run(["bash", str(script), *arguments], capture_output=True, text=True, env={**kept, **environment})


def git(*arguments, root=ROOT):
    return subprocess.run(["git", "-C", str(root), *arguments], check=True, capture_output=True, text=True).stdout


def repository(folder):
    """Two releases and a commit after them, with the script itself in place."""
    root = Path(folder)
    git("init", "-q", root=root)
    for key, value in (("user.name", "test"), ("user.email", "test@example.invalid"), ("commit.gpgsign", "false"),
                       ("tag.gpgsign", "false")):
        git("config", key, value, root=root)
    (root / "scripts").mkdir()
    copy = root / "scripts" / SCRIPT.name
    copy.write_text(SCRIPT.read_text())
    for tag, language in (("v0.1.0", "go"), ("v0.2.0", "python")):
        runner = root / "sdks" / language / "conformance" / "run.sh"
        runner.parent.mkdir(parents=True)
        runner.write_text("")
        scenario = root / SCENARIOS / f"{language}.json"
        scenario.parent.mkdir(parents=True, exist_ok=True)
        scenario.write_text("{}")
        git("add", "-A", root=root)
        git("commit", "-qm", tag, root=root)
        git("tag", tag, root=root)
    return root, copy


class Plan(unittest.TestCase):
    def test_every_scenario_the_release_had_is_played_by_every_sdk_it_had(self):
        result = run("--plan", "v0.2.0")
        self.assertEqual(result.returncode, 0, result.stderr)
        names = [name[:-5] for name in git("ls-tree", "--name-only", f"v0.2.0:{SCENARIOS}").split()]
        self.assertEqual(len(names), 60)
        self.assertIn("scenarios: " + ",".join(names) + "\n", result.stdout)
        self.assertIn("): typescript,go,python,dotnet,java\n", result.stdout)

    def test_the_last_release_is_the_default_and_a_tag_on_the_head_is_not_its_own_last_release(self):
        with tempfile.TemporaryDirectory() as folder:
            root, script = repository(folder)
            self.assertIn("SDKs of v0.1.0 ", run("--plan", script=script).stdout)
            git("commit", "-q", "--allow-empty", "-m", "after", root=root)
            result = run("--plan", script=script)
            self.assertIn("SDKs of v0.2.0 ", result.stdout)
            self.assertIn("): go,python\nscenarios: go,python\n", result.stdout)

    def test_a_pre_release_is_not_the_last_release(self):
        with tempfile.TemporaryDirectory() as folder:
            root, script = repository(folder)
            git("commit", "-q", "--allow-empty", "-m", "candidate", root=root)
            git("tag", "v0.3.0-rc.1", root=root)
            git("commit", "-q", "--allow-empty", "-m", "after", root=root)
            self.assertIn("SDKs of v0.2.0 ", run("--plan", script=script).stdout)

    def test_an_sdk_the_release_does_not_have_is_an_error_and_not_skipped(self):
        result = run("--plan", "v0.2.0", SAGAT_SDK_LANGS="go,rust")
        self.assertEqual(result.returncode, 2)
        self.assertIn("v0.2.0 has no rust SDK", result.stderr)

    def test_the_environment_narrows_what_is_played(self):
        result = run("--plan", "v0.2.0", SAGAT_SDK_SCENARIO="blobs", SAGAT_SDK_LANGS="go")
        self.assertIn("): go\nscenarios: blobs\n", result.stdout)

    def test_an_unknown_tag_and_a_missing_target_folder_are_errors(self):
        self.assertEqual(run("--plan", "v99.0.0").returncode, 2)
        result = run("v0.2.0")
        self.assertEqual(result.returncode, 2)
        self.assertIn("CARGO_TARGET_DIR", result.stderr)


class Conformance(unittest.TestCase):
    def test_the_script_names_the_conformance_test_that_exists(self):
        name = re.search(r"(?m)^readonly test_name=(\w+)$", SCRIPT.read_text()).group(1)
        suite = (ROOT / "tests" / "contract" / "sdk-conformance" / "main.rs").read_text()
        self.assertRegex(suite, rf"#\[ignore[^\n]*\]\nfn {name}\(\)")


class Workflow(unittest.TestCase):
    def test_a_release_runs_it_with_the_tags(self):
        workflow = (ROOT / ".github" / "workflows" / "ci.yml").read_text()
        job = re.search(r"(?ms)^  released-sdks:\n(.*?)(?=^  [a-z0-9-]+:\n)", workflow).group(1)
        self.assertIn("if: needs.changes.outputs.full == 'true'\n", job)
        self.assertIn("fetch-depth: 0", job)
        self.assertIn("run: bash scripts/test-released-sdk-compat.sh\n", job)
        self.assertNotIn("continue-on-error", job)

    def test_a_refused_download_of_maven_is_tried_again_before_the_sdks_are_built(self):
        workflow = (ROOT / ".github" / "workflows" / "ci.yml").read_text()
        for name, build in (("sdks", "./mvnw -q verify"), ("released-sdks", "test-released-sdk-compat.sh")):
            with self.subTest(job=name):
                job = re.search(rf"(?ms)^  {name}:\n(.*?)(?=^  [a-z0-9-]+:\n)", workflow).group(1)
                self.assertLess(0, job.find("if ./mvnw --version; then exit 0; fi"))
                self.assertLess(job.find("if ./mvnw --version; then exit 0; fi"), job.rfind(build))


if __name__ == "__main__":
    unittest.main()
