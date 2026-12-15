"""The offered-minor check reads the Rust sources and sdks/SPEC.md as text: no build."""
import importlib.util
from pathlib import Path
import re
import unittest

ROOT = Path(__file__).resolve().parents[2]
SPEC = importlib.util.spec_from_file_location("offered_minor", ROOT / "scripts" / "check-offered-minor.py")
MODULE = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(MODULE)

WORKER = """\
/// The newest minor version of worker protocol 1 this build offers.
pub const PROTOCOL_MINOR: u32 = 6;
pub const ROOT_PROTOCOL_MINOR: u32 = 4;
pub const DATABASE_PROTOCOL_MINOR: u32 = 6;
pub const STEP_LOG_PROTOCOL_MINOR: u32 = 7;

const _: () = assert!(
    PROTOCOL_MINOR < STEP_LOG_PROTOCOL_MINOR,
    "read the carry before this build offers worker protocol 1.7"
);
"""

WITHDRAWAL = """\
pub(crate) const HAND_BACK_PROTOCOL_MINOR: u32 = 8;
const _: () = assert!(
    super::PROTOCOL_MINOR < HAND_BACK_PROTOCOL_MINOR,
    "hand-back first"
);
"""

DOCUMENT = """\
Against `1.1` it does not call `ResolveSecrets`. This build offers at most `1.6` until it reads the carry.

  | Minor | What it adds | Feature or source |
  |---|---|---|
  | 1.4 | Bounded task streams | ADR-0029 |
  | 1.6 | Managed database capabilities | feature 017 |
  | 1.7 | Step logs | feature 041; until then the server offers 1.6 at most |
  | 1.8 | Delivery acknowledgement | feature 006 |
  | 1.10 to 1.12 | Deployment identity | draft 019 |

  **The minor this server offers is `1.6`** (`PROTOCOL_MINOR` in `crates/application/src/worker.rs`).
"""


def sources(worker=WORKER, withdrawal=WITHDRAWAL):
    return {"crates/application/src/worker.rs": worker, "crates/application/src/worker/withdrawal.rs": withdrawal}


class Check(unittest.TestCase):
    def test_a_consistent_tree_passes(self):
        self.assertEqual(MODULE.check(sources(), DOCUMENT), [])

    def test_the_offered_constant_must_match_the_document(self):
        raised = WORKER.replace("PROTOCOL_MINOR: u32 = 6;\npub const ROOT", "PROTOCOL_MINOR: u32 = 5;\npub const ROOT")
        errors = MODULE.check(sources(worker=raised), DOCUMENT)
        self.assertTrue(any("offers 1.5" in error and "says 1.6" in error for error in errors), errors)

    def test_the_document_must_state_the_offered_minor_once(self):
        for document in (DOCUMENT.replace("**The minor this server offers is `1.6`**", "1.6"), DOCUMENT + DOCUMENT):
            with self.subTest(times=document.count("**The minor")):
                errors = MODULE.check(sources(), document)
                self.assertTrue(any("once" in error for error in errors), errors)

    def test_the_offered_constant_is_defined_once(self):
        twice = sources()
        twice["crates/other/src/lib.rs"] = "pub const PROTOCOL_MINOR: u32 = 6;\n"
        errors = MODULE.check(twice, DOCUMENT)
        self.assertTrue(any("defined 2 times" in error for error in errors), errors)
        errors = MODULE.check({"crates/a.rs": "pub const STREAM_PROTOCOL_MINOR: u32 = 4;\n"}, DOCUMENT)
        self.assertTrue(any("defined 0 times" in error for error in errors), errors)

    def test_every_constant_has_a_row_in_the_register(self):
        unregistered = sources(worker=WORKER + "pub const BLOB_PROTOCOL_MINOR: u32 = 3;\n")
        errors = MODULE.check(unregistered, DOCUMENT)
        self.assertTrue(any("BLOB_PROTOCOL_MINOR" in error and "1.3" in error for error in errors), errors)

    def test_a_range_row_registers_each_minor_in_it(self):
        ranged = sources(worker=WORKER + "pub const CHECKPOINT_PROTOCOL_MINOR: u32 = 11;\n"
                         "const _: () = assert!(PROTOCOL_MINOR < CHECKPOINT_PROTOCOL_MINOR, \"later\");\n")
        self.assertEqual(MODULE.check(ranged, DOCUMENT), [])

    def test_a_constant_above_the_offered_minor_needs_its_compile_time_assertion(self):
        unguarded = sources(withdrawal="pub const HAND_BACK_PROTOCOL_MINOR: u32 = 8;\n")
        errors = MODULE.check(unguarded, DOCUMENT)
        self.assertTrue(any("HAND_BACK_PROTOCOL_MINOR" in error and "assert" in error for error in errors), errors)

    def test_the_document_may_not_say_the_server_offers_another_minor(self):
        for claim in ("Since the server offers 1.7 (step logs)", "The server offers `1.7` to an ordinary worker",
                      "this build offers at most\n  `1.5`"):
            with self.subTest(claim=claim):
                errors = MODULE.check(sources(), DOCUMENT + claim + "\n")
                self.assertTrue(any("1.6" in error and "elsewhere" in error for error in errors), errors)

    def test_a_server_that_offers_a_later_minor_is_not_a_claim_about_this_one(self):
        conditional = "A server that offers `1.7` offers it to an ordinary worker; a runner is served at most `1.6`.\n"
        self.assertEqual(MODULE.check(sources(), DOCUMENT + conditional), [])


class Repository(unittest.TestCase):
    def test_the_repository_passes(self):
        errors = MODULE.check(MODULE.read_sources(ROOT), (ROOT / MODULE.DOCUMENT).read_text())
        self.assertEqual(errors, [])


class Workflow(unittest.TestCase):
    def test_every_pull_request_and_every_release_push_runs_the_check(self):
        """The job waits for no selection and has no gate: a pull request that changes only a constant, or only the
        document, is checked as one that changes both."""
        workflow = (ROOT / ".github" / "workflows" / "ci.yml").read_text()
        block = re.search(r"(?ms)^  offered-minor:\n(.*?)(?=^  [a-z0-9-]+:\n|\Z)", workflow)
        self.assertIsNotNone(block, "ci.yml has a job offered-minor")
        body = block.group(1)
        self.assertNotRegex(body, r"(?m)^    (if|needs):")
        self.assertIn("python3 scripts/check-offered-minor.py", body)


if __name__ == "__main__":
    unittest.main()
