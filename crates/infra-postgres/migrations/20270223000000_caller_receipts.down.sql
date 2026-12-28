SET LOCAL lock_timeout = '2s';
SET LOCAL statement_timeout = '2s';

-- Older binaries cannot address independent receipts. Rollback must not discard their evidence.
LOCK TABLE platform_requirement_epoch, platform_requirements, platform_requirement_history, serving_instances,
    command_dedupe, operation_update_receipts IN ACCESS EXCLUSIVE MODE;
DO $guard$
BEGIN
    IF EXISTS (SELECT 1 FROM command_dedupe WHERE receipt_actor IS NOT NULL)
        OR EXISTS (SELECT 1 FROM operation_update_receipts WHERE address_scope NOT IN ('RUN', 'CHAIN'))
        OR EXISTS (SELECT 1 FROM platform_requirements WHERE capability = 'caller-scoped-receipts-v1')
        OR EXISTS (SELECT 1 FROM platform_requirement_history WHERE capability = 'caller-scoped-receipts-v1')
        OR EXISTS (SELECT 1 FROM serving_instances WHERE 'caller-scoped-receipts-v1' = ANY(capabilities)) THEN
        RAISE EXCEPTION 'caller receipt evidence or capability is still present' USING ERRCODE = 'object_not_in_prerequisite_state';
    END IF;
END $guard$;

DROP TRIGGER caller_receipt_requirement_guard ON platform_requirements;
DROP TRIGGER command_receipt_fence ON command_dedupe;
DROP TRIGGER update_receipt_fence ON operation_update_receipts;
DROP FUNCTION caller_receipt_requirement_guard();
DROP FUNCTION caller_receipt_write_guard();
DROP POLICY command_compatible_read ON command_dedupe;
DROP POLICY command_insert ON command_dedupe;
DROP POLICY command_delete ON command_dedupe;
DROP POLICY update_compatible_read ON operation_update_receipts;
DROP POLICY update_insert ON operation_update_receipts;
ALTER TABLE command_dedupe DISABLE ROW LEVEL SECURITY;
ALTER TABLE operation_update_receipts DISABLE ROW LEVEL SECURITY;
DROP FUNCTION caller_receipt_reader();
DROP FUNCTION caller_receipts_active();
ALTER TABLE operation_update_receipts
    DROP CONSTRAINT operation_update_receipts_scope,
    DROP CONSTRAINT operation_update_receipts_run_target,
    ADD CONSTRAINT operation_update_receipts_scope CHECK (address_scope IN ('RUN', 'CHAIN')),
    ADD CONSTRAINT operation_update_receipts_run_target CHECK (
        address_scope <> 'RUN' OR target_id = resolved_run_id);
ALTER TABLE command_dedupe DROP COLUMN receipt_actor;

ALTER TABLE serving_instances
    DROP CONSTRAINT serving_instances_capabilities_known,
    ADD CONSTRAINT serving_instances_capabilities_known CHECK (
        capabilities <@ ARRAY['schedules-v1', 'access-narrowing-v1', 'payload-encoding-v1', 'run-input-validation-v1',
                              'lease-withdrawal-v1', 'lease-withdrawal-v2']::text[]
        AND cardinality(capabilities) <= 32);

ALTER TABLE platform_requirements
    DROP CONSTRAINT platform_requirements_capability_known,
    ADD CONSTRAINT platform_requirements_capability_known CHECK (
        capability IN ('schedules-v1', 'access-narrowing-v1', 'payload-encoding-v1', 'run-input-validation-v1',
                       'lease-withdrawal-v1', 'lease-withdrawal-v2'));

ALTER TABLE platform_requirement_history
    DROP CONSTRAINT platform_requirement_history_capability_known,
    ADD CONSTRAINT platform_requirement_history_capability_known CHECK (
        capability IN ('schedules-v1', 'access-narrowing-v1', 'payload-encoding-v1', 'run-input-validation-v1',
                       'lease-withdrawal-v1', 'lease-withdrawal-v2'));
