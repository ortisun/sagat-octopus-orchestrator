"""The protocol is compared with the last release's; these cases need neither buf nor the history."""
import importlib.util
from pathlib import Path
import re
import unittest

ROOT = Path(__file__).resolve().parents[2]
SPEC = importlib.util.spec_from_file_location(
    "protocol_against_release", ROOT / "scripts" / "check-protocol-against-release.py")
MODULE = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(MODULE)


class Paths(unittest.TestCase):
    def test_the_protocol_is_found_outside_the_sdk_copies_wherever_the_contracts_folder_is(self):
        for folder in ("specs/001-platform-foundation/contracts", "contracts"):
            with self.subTest(folder=folder):
                paths = [f"{folder}/worker.proto", f"{folder}/openapi.yaml", "sdks/python/proto/worker.proto",
                         "sdks/go/proto/sagat_octopus_orchestrator/v1/worker.proto", "docs/worker.proto.md"]
                self.assertEqual(MODULE.protocol_paths(paths), [f"{folder}/worker.proto"])

    def test_two_protocols_outside_the_sdks_are_both_returned_so_the_check_refuses_them(self):
        paths = ["contracts/worker.proto", "specs/001-platform-foundation/contracts/worker.proto"]
        self.assertEqual(len(MODULE.protocol_paths(paths)), 2)


class Workflow(unittest.TestCase):
    def test_the_contracts_job_runs_the_check_with_a_pinned_buf_and_the_whole_history(self):
        workflow = (ROOT / ".github" / "workflows" / "ci.yml").read_text()
        block = re.search(r"(?ms)^  contracts:\n(.*?)(?=^  [a-z0-9-]+:\n|\Z)", workflow)
        self.assertIsNotNone(block, "ci.yml has a job contracts")
        body = block.group(1)
        self.assertIn("fetch-depth: 0", body)
        self.assertRegex(body, r"BUF_SHA256: [0-9a-f]{64}\n")
        self.assertIn('sha256sum -c -', body)
        self.assertIn('scripts/check-protocol-against-release.py --buf "$RUNNER_TEMP/buf"', body)


if __name__ == "__main__":
    unittest.main()
