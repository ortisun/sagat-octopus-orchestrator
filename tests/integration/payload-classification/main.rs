//! Integration target reserved by T016-003. Its real PostgreSQL cases are introduced by the
//! implementation tasks that own each behavior; this registration makes those cases first-class.

mod canary;
mod compat;
mod dead_letters;
mod disclosure;
mod events;
mod grants;
mod journal;
mod journal_reference;
mod pinning;
mod pinning_routes;
mod receipt_fence;
mod rest;
mod result;
mod rolling_receipts;
mod run_input_sentinel;
mod run_input_sentinel_rows;
mod security;
mod step_outputs;
#[path = "../../support/mod.rs"]
mod support;
mod update_callers;
mod write_oracles;

async fn activate_caller_receipts(pool: &sqlx::PgPool) {
    sqlx::query(
        "INSERT INTO serving_instances(instance_id,kind,binary_version,capabilities,started_at,last_seen,token_hash) \
         SELECT gen_random_uuid(),kind,'test',ARRAY['caller-scoped-receipts-v1'],now(),now(), \
                decode(repeat('00',32),'hex') FROM unnest(ARRAY['CONTROL_PLANE','EXECUTION_ENGINE']) AS kind",
    )
    .execute(pool)
    .await
    .expect("both writers support scoped receipts");
    let outcome: String = sqlx::query_scalar(
        "SELECT out_outcome FROM platform_requirement_activate('caller-scoped-receipts-v1', \
         ARRAY['CONTROL_PLANE','EXECUTION_ENGINE'],'operator')",
    )
    .fetch_one(pool)
    .await
    .expect("activate the receipt fence");
    assert_eq!(outcome, "RECORDED");
}
