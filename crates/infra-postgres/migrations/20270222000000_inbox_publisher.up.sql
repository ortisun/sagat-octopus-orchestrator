-- The existing table grants cover reads and inserts. Older writers omit the subject.
ALTER TABLE inbox_events ADD COLUMN publisher text;
