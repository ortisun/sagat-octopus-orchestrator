-- Historical test runs have no provable revision.
ALTER TABLE script_test_runs ADD COLUMN draft_revision bigint CHECK (draft_revision > 0);
