-- A point-in-time restore must bring back the journal and both audit trails.
-- Hash complete rows, preserving field boundaries and the distinction between
-- null and empty strings. Aggregate fixed-width hashes in primary key order.
-- The replay check in dr_verify covers the projections separately.
SELECT 'runs=' || count(*) FROM runs;
SELECT 'journal_events=' || count(*) FROM run_events;
SELECT 'audit_records=' || count(*) FROM audit_records;
SELECT 'security_audit_records=' || count(*) FROM security_audit_records;
SELECT 'journal_sha256=' || coalesce(encode(sha256(string_agg(
           sha256(convert_to(to_jsonb(e)::text, 'UTF8')), ''::bytea
           ORDER BY tenant_id, run_id, seq)), 'hex'), 'empty')
  FROM run_events AS e;
SELECT 'audit_sha256=' || coalesce(encode(sha256(string_agg(
           sha256(convert_to(to_jsonb(a)::text, 'UTF8')), ''::bytea
           ORDER BY id)), 'hex'), 'empty')
  FROM audit_records AS a;
SELECT 'security_audit_sha256=' || coalesce(encode(sha256(string_agg(
           sha256(convert_to(to_jsonb(a)::text, 'UTF8')), ''::bytea
           ORDER BY id)), 'hex'), 'empty')
  FROM security_audit_records AS a;
