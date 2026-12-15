DO $guard$
BEGIN
    IF EXISTS (SELECT 1 FROM script_test_runs WHERE draft_revision IS NOT NULL) THEN
        RAISE EXCEPTION 'Retain the draft revision until the test runs expire';
    END IF;
END
$guard$;
ALTER TABLE script_test_runs DROP COLUMN draft_revision;
