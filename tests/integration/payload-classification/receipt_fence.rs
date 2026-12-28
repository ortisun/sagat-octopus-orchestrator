//! Architecture decision 0162's database write fence against a real PostgreSQL. The receipt
//! format changes only after both writer kinds are live and compatible; the registry epoch
//! serializes the cutover and its removal with every receipt insert.
#![allow(clippy::expect_used, clippy::panic)]

use sagat_domain::identity::TenantId;
use sqlx::PgConnection;
use uuid::Uuid;

use super::support::instances::{Registry, registry};

const CAPABILITY: &str = "caller-scoped-receipts-v1";
const CHECK_VIOLATION: &str = "23514";

fn assert_database_code<T>(result: Result<T, sqlx::Error>, expected: &str) {
    match result {
        Err(sqlx::Error::Database(error)) => {
            assert_eq!(error.code().as_deref(), Some(expected), "{error}");
        }
        Err(other) => panic!("expected SQLSTATE {expected}, got {other}"),
        Ok(_) => panic!("expected SQLSTATE {expected}, but the statement succeeded"),
    }
}

async fn register_writer(registry: &Registry, kind: &str, compatible: bool) -> Uuid {
    let instance = Uuid::new_v4();
    let capabilities: Vec<String> = compatible
        .then(|| CAPABILITY.to_owned())
        .into_iter()
        .collect();
    let outcome: String = sqlx::query_scalar(
        "SELECT out_outcome FROM instance_register($1, $2, $3, NULL, '0.3.0-test', $4)",
    )
    .bind(instance)
    .bind(instance.as_bytes().as_slice())
    .bind(kind)
    .bind(capabilities)
    .fetch_one(&registry.db.pool)
    .await
    .expect("register the writer");
    assert_eq!(outcome, "REGISTERED");
    instance
}

async fn compatible_fleet(registry: &Registry) {
    register_writer(registry, "CONTROL_PLANE", true).await;
    register_writer(registry, "EXECUTION_ENGINE", true).await;
}

#[tokio::test]
async fn a_returning_reader_cannot_compare_an_old_hash_or_inherit_a_pool_marker() {
    let registry = registry().await;
    compatible_fleet(&registry).await;
    let tenant = tenant(&registry).await;
    let pool = registry.db.runtime_pool_with(1).await;
    let scope = format!("run.signal:{}", Uuid::new_v4());
    let key = "legacy-reader-test";
    let mut conn = pool.acquire().await.expect("old connection");
    insert_legacy_receipt(&mut conn, tenant, &scope, key)
        .await
        .expect("mixed fleet");
    let lookup = || {
        sqlx::query_scalar::<_, Vec<u8>>(
            "SELECT request_hash FROM command_dedupe
        WHERE tenant_id=$1 AND scope=$2 AND idempotency_key=$3",
        )
        .bind(tenant.as_uuid())
        .bind(&scope)
        .bind(key)
    };
    assert_eq!(
        lookup()
            .fetch_one(&mut *conn)
            .await
            .expect("before cutover"),
        vec![7_u8; 32]
    );
    activate_committed(&registry).await;
    assert_database_code(lookup().fetch_one(&mut *conn).await, "42501");
    drop(conn);
    let mut tx = pool.begin().await.expect("upgraded transaction");
    sqlx::query(
        "SELECT public.caller_receipts_active(),set_config('sagat.caller_receipts','v1',true)",
    )
    .execute(&mut *tx)
    .await
    .expect("writer mode");
    assert_eq!(
        lookup().fetch_one(&mut *tx).await.expect("upgraded read"),
        vec![7_u8; 32]
    );
    tx.commit().await.expect("commit");
    assert_database_code(lookup().fetch_one(&pool).await, "42501");
}

async fn activate(connection: &mut PgConnection) -> Result<String, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT out_outcome FROM platform_requirement_activate(\
         'caller-scoped-receipts-v1', ARRAY['CONTROL_PLANE','EXECUTION_ENGINE'], 'operator')",
    )
    .fetch_one(connection)
    .await
}

async fn remove(connection: &mut PgConnection) -> Result<String, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT out_outcome FROM platform_requirement_remove(\
         'caller-scoped-receipts-v1', 'operator')",
    )
    .fetch_one(connection)
    .await
}

async fn activate_committed(registry: &Registry) {
    let mut connection = registry.db.pool.acquire().await.expect("a connection");
    assert_eq!(
        activate(&mut connection).await.expect("activate"),
        "RECORDED"
    );
}

async fn tenant(registry: &Registry) -> TenantId {
    let tenant = TenantId::generate();
    let slug = format!("fence-{}", tenant.as_uuid().simple());
    sqlx::query("INSERT INTO tenants (id, slug, created_at) VALUES ($1, $2, clock_timestamp())")
        .bind(tenant.as_uuid())
        .bind(slug)
        .execute(&registry.db.pool)
        .await
        .expect("tenant");
    tenant
}

async fn insert_legacy_receipt(
    connection: &mut PgConnection,
    tenant: TenantId,
    scope: &str,
    key: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO command_dedupe \
         (tenant_id, scope, idempotency_key, request_hash, resource_id) \
         VALUES ($1, $2, $3, $4, 'legacy-resource')",
    )
    .bind(tenant.as_uuid())
    .bind(scope)
    .bind(key)
    .bind(vec![7_u8; 32])
    .execute(connection)
    .await
    .map(|_| ())
}

async fn insert_scoped_receipt(
    connection: &mut PgConnection,
    tenant: TenantId,
    scope: &str,
    key: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO command_dedupe \
         (tenant_id, scope, idempotency_key, request_hash, resource_id, receipt_actor) \
         VALUES ($1, $2, $3, $4, 'scoped-resource', 'alice')",
    )
    .bind(tenant.as_uuid())
    .bind(scope)
    .bind(key)
    .bind(vec![8_u8; 32])
    .execute(connection)
    .await
    .map(|_| ())
}

async fn requirement_count(registry: &Registry) -> i64 {
    sqlx::query_scalar(
        "SELECT count(*) FROM platform_requirements WHERE capability = 'caller-scoped-receipts-v1'",
    )
    .fetch_one(&registry.db.pool)
    .await
    .expect("requirement count")
}

#[tokio::test]
async fn activation_requires_one_live_compatible_writer_of_each_kind() {
    let registry = registry().await;
    register_writer(&registry, "CONTROL_PLANE", true).await;

    let missing_kind = sqlx::query_scalar::<_, String>(
        "SELECT out_outcome FROM platform_requirement_activate(\
         'caller-scoped-receipts-v1', ARRAY['CONTROL_PLANE','EXECUTION_ENGINE'], 'operator')",
    )
    .fetch_one(&registry.db.pool)
    .await;
    assert_database_code(missing_kind, CHECK_VIOLATION);
    assert_eq!(requirement_count(&registry).await, 0);

    let incompatible = register_writer(&registry, "EXECUTION_ENGINE", false).await;
    let mut connection = registry.db.pool.acquire().await.expect("a connection");
    let outcome: (String, i32, Vec<Uuid>) = sqlx::query_as(
        "SELECT out_outcome, out_missing, out_examples FROM platform_requirement_activate(\
         'caller-scoped-receipts-v1', ARRAY['CONTROL_PLANE','EXECUTION_ENGINE'], 'operator')",
    )
    .fetch_one(&mut *connection)
    .await
    .expect("the registry reports the incompatible writer");
    assert_eq!(outcome.0, "INSTANCES_LACK_CAPABILITY");
    assert_eq!(outcome.1, 1);
    assert_eq!(outcome.2, vec![incompatible]);
    assert_eq!(requirement_count(&registry).await, 0);
}

#[tokio::test]
async fn an_in_flight_legacy_insert_finishes_before_activation() {
    let registry = registry().await;
    compatible_fleet(&registry).await;
    let tenant = tenant(&registry).await;
    let run = Uuid::new_v4();
    let scope = format!("run.signal:{run}");

    let mut old_writer = registry.db.pool.begin().await.expect("old writer");
    insert_legacy_receipt(&mut old_writer, tenant, &scope, "legacy-before-activation")
        .await
        .expect("the released format is allowed before cutover");

    let pool = registry.db.pool.clone();
    let activation = tokio::spawn(async move {
        let mut transaction = pool.begin().await.expect("activation transaction");
        let outcome = activate(&mut transaction).await?;
        transaction.commit().await?;
        Ok::<_, sqlx::Error>(outcome)
    });
    registry
        .wait_for_lock_waiters(1, "activation waits for the legacy writer's epoch lock")
        .await;
    old_writer
        .commit()
        .await
        .expect("old receipt commits first");
    assert_eq!(
        activation
            .await
            .expect("activation task")
            .expect("activation commits"),
        "RECORDED"
    );
    assert_eq!(requirement_count(&registry).await, 1);
    let receipts: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM command_dedupe WHERE tenant_id=$1 AND scope=$2 AND receipt_actor IS NULL",
    )
    .bind(tenant.as_uuid())
    .bind(scope)
    .fetch_one(&registry.db.pool)
    .await
    .expect("legacy receipt");
    assert_eq!(receipts, 1);
}

#[tokio::test]
async fn activation_fences_an_in_flight_old_writer_and_rolls_back_all_its_work() {
    let registry = registry().await;
    compatible_fleet(&registry).await;
    let tenant = tenant(&registry).await;
    let run = Uuid::new_v4();
    let scope = format!("run.signal:{run}");
    sqlx::query("CREATE TABLE receipt_fence_probe (kind text PRIMARY KEY)")
        .execute(&registry.db.pool)
        .await
        .expect("probe table");

    let mut activation = registry.db.pool.begin().await.expect("activation");
    assert_eq!(
        activate(&mut activation)
            .await
            .expect("activate under lock"),
        "RECORDED"
    );

    let pool = registry.db.pool.clone();
    let old_writer = tokio::spawn(async move {
        let mut transaction = pool.begin().await.expect("old writer transaction");
        sqlx::query(
            "INSERT INTO receipt_fence_probe(kind) VALUES ('transition'), ('work'), ('outbox')",
        )
        .execute(&mut *transaction)
        .await
        .expect("work before its receipt");
        let result =
            insert_legacy_receipt(&mut transaction, tenant, &scope, "legacy-after-activation")
                .await;
        transaction
            .rollback()
            .await
            .expect("the old transaction rolls back");
        result
    });
    registry
        .wait_for_lock_waiters(1, "old writer waits for the activation epoch lock")
        .await;
    activation.commit().await.expect("cutover commits first");
    assert_database_code(old_writer.await.expect("old writer task"), CHECK_VIOLATION);

    let probes: i64 = sqlx::query_scalar("SELECT count(*) FROM receipt_fence_probe")
        .fetch_one(&registry.db.pool)
        .await
        .expect("probe count");
    assert_eq!(
        probes, 0,
        "transition, work and outbox rolled back together"
    );
    let receipts: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM command_dedupe WHERE tenant_id=$1 AND idempotency_key='legacy-after-activation'",
    )
    .bind(tenant.as_uuid())
    .fetch_one(&registry.db.pool)
    .await
    .expect("receipt count");
    assert_eq!(receipts, 0);
}

#[tokio::test]
async fn a_scoped_receipt_that_holds_the_epoch_makes_removal_fail_closed() {
    let registry = registry().await;
    compatible_fleet(&registry).await;
    activate_committed(&registry).await;
    let tenant = tenant(&registry).await;
    let run = Uuid::new_v4();
    let scope = format!("run.signal:{run}:caller:alice");

    let mut writer = registry.db.pool.begin().await.expect("scoped writer");
    insert_scoped_receipt(&mut writer, tenant, &scope, "scoped-before-removal")
        .await
        .expect("scoped receipt under the active requirement");

    let pool = registry.db.pool.clone();
    let removal = tokio::spawn(async move {
        let mut transaction = pool.begin().await.expect("removal transaction");
        let result = remove(&mut transaction).await;
        transaction
            .rollback()
            .await
            .expect("failed removal rolls back");
        result
    });
    registry
        .wait_for_lock_waiters(1, "removal waits for the scoped writer's epoch lock")
        .await;
    writer
        .commit()
        .await
        .expect("the first scoped receipt commits");
    assert_database_code(removal.await.expect("removal task"), CHECK_VIOLATION);
    assert_eq!(requirement_count(&registry).await, 1);
}

#[tokio::test]
async fn removal_before_the_first_scoped_receipt_wins_and_fences_that_writer() {
    let registry = registry().await;
    compatible_fleet(&registry).await;
    activate_committed(&registry).await;
    let tenant = tenant(&registry).await;
    let run = Uuid::new_v4();
    let scope = format!("run.signal:{run}:caller:alice");

    let mut removal = registry.db.pool.begin().await.expect("removal");
    assert_eq!(
        remove(&mut removal).await.expect("remove under lock"),
        "REMOVED",
        "rollback is allowed while no scoped receipt exists"
    );

    let pool = registry.db.pool.clone();
    let scoped_writer = tokio::spawn(async move {
        let mut transaction = pool.begin().await.expect("scoped writer");
        let result =
            insert_scoped_receipt(&mut transaction, tenant, &scope, "scoped-after-removal").await;
        transaction
            .rollback()
            .await
            .expect("refused scoped write rolls back");
        result
    });
    registry
        .wait_for_lock_waiters(1, "scoped writer waits for the removal epoch lock")
        .await;
    removal.commit().await.expect("removal commits first");
    assert_database_code(
        scoped_writer.await.expect("scoped writer task"),
        CHECK_VIOLATION,
    );
    assert_eq!(requirement_count(&registry).await, 0);
    let receipts: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM command_dedupe WHERE tenant_id=$1 AND idempotency_key='scoped-after-removal'",
    )
    .bind(tenant.as_uuid())
    .fetch_one(&registry.db.pool)
    .await
    .expect("receipt count");
    assert_eq!(receipts, 0);
}
