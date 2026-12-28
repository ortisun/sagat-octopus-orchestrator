-- Keep the released command key until the registry requires both writer kinds.
-- A new writer records who sent the request even while an old writer can still read its key.
ALTER TABLE command_dedupe ADD COLUMN receipt_actor text
    CHECK (char_length(receipt_actor) BETWEEN 1 AND 255 AND receipt_actor !~ '[[:cntrl:]]');

-- Old binaries select exactly RUN or CHAIN. The separate addresses keep new receipts invisible
-- to a stale reader, and the partial key retains the old writer's uniqueness rule.
ALTER TABLE operation_update_receipts
    DROP CONSTRAINT operation_update_receipts_scope,
    DROP CONSTRAINT operation_update_receipts_run_target,
    DROP CONSTRAINT operation_update_receipts_pkey,
    ADD CONSTRAINT operation_update_receipts_scope CHECK (
        address_scope IN ('RUN', 'CHAIN', 'RUN_CALLER', 'CHAIN_CALLER')),
    ADD CONSTRAINT operation_update_receipts_run_target CHECK (
        address_scope NOT IN ('RUN', 'RUN_CALLER') OR target_id = resolved_run_id),
    ADD PRIMARY KEY (tenant_id, namespace_id, address_scope, target_id, update_key, actor);
CREATE UNIQUE INDEX operation_update_receipts_legacy_key ON operation_update_receipts
    (tenant_id, namespace_id, address_scope, target_id, update_key)
    WHERE address_scope IN ('RUN', 'CHAIN');

-- A writer must see the registry snapshot taken after the epoch lock is acquired. Keep the lock
-- through commit. Activation and removal already own this row exclusively before changing a rule.
CREATE FUNCTION caller_receipts_active() RETURNS boolean
LANGUAGE plpgsql VOLATILE SECURITY DEFINER SET search_path = pg_catalog, pg_temp AS $$
BEGIN
    IF current_setting('transaction_isolation') <> 'read committed' THEN
        RAISE EXCEPTION 'receipt writes require read committed' USING ERRCODE = '23514';
    END IF;
    PERFORM 1 FROM public.platform_requirement_epoch FOR SHARE;
    IF NOT FOUND THEN
        RAISE EXCEPTION 'missing registry epoch' USING ERRCODE = '23514';
    END IF;
    RETURN EXISTS (SELECT 1 FROM public.platform_requirements
        WHERE capability = 'caller-scoped-receipts-v1'
          AND kinds @> ARRAY['CONTROL_PLANE', 'EXECUTION_ENGINE']::text[]);
END;
$$;
REVOKE ALL ON FUNCTION caller_receipts_active() FROM PUBLIC;
DO $grants$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'sagat_app') THEN
        GRANT EXECUTE ON FUNCTION caller_receipts_active() TO sagat_app;
    END IF;
END $grants$;

CREATE FUNCTION caller_receipt_write_guard() RETURNS trigger
LANGUAGE plpgsql SECURITY DEFINER SET search_path = pg_catalog, pg_temp AS $$
DECLARE
    scoped boolean;
BEGIN
    IF TG_TABLE_NAME = 'command_dedupe' THEN
        IF split_part(NEW.scope, ':', 1) NOT IN ('run.start', 'run.reset', 'run.signal', 'chain.signal') THEN
            RETURN NEW;
        END IF;
        scoped := strpos(NEW.scope, ':caller:') > 0;
        IF scoped AND (NEW.receipt_actor IS NULL OR
                substr(NEW.scope, strpos(NEW.scope, ':caller:') + length(':caller:')) <> NEW.receipt_actor) THEN
            RAISE EXCEPTION 'invalid scoped receipt' USING ERRCODE = '23514';
        END IF;
    ELSE
        scoped := NEW.address_scope IN ('RUN_CALLER', 'CHAIN_CALLER');
    END IF;
    IF scoped <> public.caller_receipts_active() THEN
        RAISE EXCEPTION 'receipt writer incompatible with registry' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
REVOKE ALL ON FUNCTION caller_receipt_write_guard() FROM PUBLIC;
CREATE TRIGGER command_receipt_fence BEFORE INSERT ON command_dedupe
    FOR EACH ROW EXECUTE FUNCTION caller_receipt_write_guard();
ALTER TABLE command_dedupe ENABLE ALWAYS TRIGGER command_receipt_fence;
CREATE TRIGGER update_receipt_fence BEFORE INSERT ON operation_update_receipts
    FOR EACH ROW EXECUTE FUNCTION caller_receipt_write_guard();
ALTER TABLE operation_update_receipts ENABLE ALWAYS TRIGGER update_receipt_fence;

CREATE INDEX command_dedupe_caller_floor ON command_dedupe (tenant_id)
    WHERE strpos(scope, ':caller:') > 0 AND receipt_actor IS NOT NULL;
CREATE INDEX update_receipt_caller_floor ON operation_update_receipts (tenant_id)
    WHERE address_scope IN ('RUN_CALLER', 'CHAIN_CALLER');

CREATE FUNCTION caller_receipt_requirement_guard() RETURNS trigger
LANGUAGE plpgsql SECURITY DEFINER SET search_path = pg_catalog, pg_temp AS $$
DECLARE
    writer text;
BEGIN
    IF TG_OP = 'DELETE' THEN
        IF OLD.capability = 'caller-scoped-receipts-v1' AND (
            current_setting('transaction_isolation') <> 'read committed'
            OR EXISTS (SELECT 1 FROM public.command_dedupe
                WHERE strpos(scope, ':caller:') > 0 AND receipt_actor IS NOT NULL)
            OR EXISTS (SELECT 1 FROM public.operation_update_receipts
                WHERE address_scope IN ('RUN_CALLER', 'CHAIN_CALLER'))
        ) THEN
            RAISE EXCEPTION 'caller-scoped-receipts-v1 is required while scoped receipts survive'
                USING ERRCODE = '23514';
        END IF;
        RETURN OLD;
    END IF;
    IF NEW.capability = 'caller-scoped-receipts-v1' THEN
        FOREACH writer IN ARRAY ARRAY['CONTROL_PLANE', 'EXECUTION_ENGINE'] LOOP
            IF current_setting('transaction_isolation') <> 'read committed'
                OR NOT (writer = ANY(NEW.kinds))
                OR NOT EXISTS (SELECT 1 FROM public.platform_capability_census(NEW.capability, ARRAY[writer])
                    WHERE out_live > 0 AND out_lacking = 0) THEN
                RAISE EXCEPTION 'both live writer kinds must support caller-scoped-receipts-v1'
                    USING ERRCODE = '23514';
            END IF;
        END LOOP;
    END IF;
    RETURN NEW;
END;
$$;
REVOKE ALL ON FUNCTION caller_receipt_requirement_guard() FROM PUBLIC;
CREATE TRIGGER caller_receipt_requirement_guard BEFORE INSERT OR DELETE ON platform_requirements
    FOR EACH ROW EXECUTE FUNCTION caller_receipt_requirement_guard();
ALTER TABLE platform_requirements ENABLE ALWAYS TRIGGER caller_receipt_requirement_guard;

ALTER TABLE serving_instances
    DROP CONSTRAINT serving_instances_capabilities_known,
    ADD CONSTRAINT serving_instances_capabilities_known CHECK (
        capabilities <@ ARRAY['schedules-v1', 'access-narrowing-v1', 'payload-encoding-v1', 'run-input-validation-v1',
                              'lease-withdrawal-v1', 'lease-withdrawal-v2', 'caller-scoped-receipts-v1']::text[]
        AND cardinality(capabilities) <= 32);

ALTER TABLE platform_requirements
    DROP CONSTRAINT platform_requirements_capability_known,
    ADD CONSTRAINT platform_requirements_capability_known CHECK (
        capability IN ('schedules-v1', 'access-narrowing-v1', 'payload-encoding-v1', 'run-input-validation-v1',
                       'lease-withdrawal-v1', 'lease-withdrawal-v2', 'caller-scoped-receipts-v1'));

ALTER TABLE platform_requirement_history
    DROP CONSTRAINT platform_requirement_history_capability_known,
    ADD CONSTRAINT platform_requirement_history_capability_known CHECK (
        capability IN ('schedules-v1', 'access-narrowing-v1', 'payload-encoding-v1', 'run-input-validation-v1',
                       'lease-withdrawal-v1', 'lease-withdrawal-v2', 'caller-scoped-receipts-v1'));
