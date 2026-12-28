-- Validate after releasing the expansion locks. These scans allow concurrent reads and writes.
SET LOCAL lock_timeout = '2s';
ALTER TABLE command_dedupe VALIDATE CONSTRAINT command_dedupe_receipt_actor;
ALTER TABLE operation_update_receipts VALIDATE CONSTRAINT operation_update_receipts_scope,
    VALIDATE CONSTRAINT operation_update_receipts_run_target;
ALTER TABLE serving_instances VALIDATE CONSTRAINT serving_instances_capabilities_known;
ALTER TABLE platform_requirements VALIDATE CONSTRAINT platform_requirements_capability_known;
ALTER TABLE platform_requirement_history VALIDATE CONSTRAINT platform_requirement_history_capability_known;
