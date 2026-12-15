-- Feature 016, D2500 (gap G2500). The trigger of 20261220000000 removes a subject's reveal grants
-- when its role changes, but only the grants that the role change's own snapshot can see. The grant
-- path used to lock the grantee's membership FOR SHARE: a lock is no conflict for a role change at
-- REPEATABLE READ or SERIALIZABLE, so a change whose snapshot predated the grant proceeded and kept
-- the grant. The grant path now writes the grantee's row, which makes such a change fail with
-- SQLSTATE 40001; its retry sees the grant and removes it.
--
-- One statement locks the actor's and the grantee's rows in subject order, so two administrators
-- granting each other wait instead of deadlocking. The update writes a column that no trigger and
-- no key names (created_at, to its own value), so it fires neither the role-change trigger nor a
-- foreign-key check. SECURITY DEFINER because the runtime role has no UPDATE on memberships; the
-- function changes no value, pins its search path and is executable by the runtime role only.

CREATE FUNCTION public.sagat_write_grant_memberships(p_tenant uuid, p_subjects text[], p_grantee text)
RETURNS TABLE(subject text, role text)
LANGUAGE sql VOLATILE SECURITY DEFINER SET search_path = pg_catalog, pg_temp AS $$
    WITH locked AS (
        SELECT m.tenant_id, m.subject, m.role FROM public.memberships m
         WHERE m.tenant_id = p_tenant AND m.subject = ANY(p_subjects)
         ORDER BY m.subject
           FOR NO KEY UPDATE OF m
    ), written AS (
        UPDATE public.memberships m SET created_at = m.created_at
          FROM locked l
         WHERE m.tenant_id = l.tenant_id AND m.subject = l.subject AND m.subject = p_grantee
        RETURNING m.subject
    )
    -- PostgreSQL runs a data-modifying WITH query to completion whether or not it is read.
    SELECT l.subject, l.role FROM locked l ORDER BY l.subject
$$;

REVOKE ALL ON FUNCTION public.sagat_write_grant_memberships(uuid, text[], text) FROM PUBLIC;
DO $grants$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'sagat_app') THEN
        GRANT EXECUTE ON FUNCTION public.sagat_write_grant_memberships(uuid, text[], text) TO sagat_app;
    END IF;
END
$grants$;
