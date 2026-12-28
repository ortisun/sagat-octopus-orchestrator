DO $guard$
BEGIN
    IF EXISTS (SELECT 1 FROM inbox_events WHERE publisher IS NOT NULL) THEN
        RAISE EXCEPTION 'Retain publisher identities until the inbox rows expire'
            USING ERRCODE = 'object_not_in_prerequisite_state';
    END IF;
END
$guard$;
ALTER TABLE inbox_events DROP COLUMN publisher;
