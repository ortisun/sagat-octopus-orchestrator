//! Verify data whose use after recovery also depends on state outside PostgreSQL.

use std::path::Path;

use sagat_application::{
    blobs::{BlobAccess, BlobService, WriteRequest, byte_stream},
    clock::SystemClock,
    secrets::{SecretReader, SecretService, SecretStore},
};
use sagat_domain::{
    blobs::{BlobId, ContentType},
    identity::NamespaceId,
};
use sagat_infra_blobstore::{BlobStoreConfig, build_backend};
use sagat_infra_postgres::PgBlobCatalog;
use sagat_infra_secrets::SecretsConfig;
use uuid::Uuid;

use super::*;

const NAME: &str = "recovery-probe";
const VALUE: &[u8] = b"test decryption after restore";
const OBJECT: &[u8] = br#"{"i":0}"#;

fn blobs(pool: &sqlx::PgPool, root: PathBuf) -> BlobService {
    BlobService::new(
        Arc::new(PgBlobCatalog::new(pool.clone())),
        build_backend(&BlobStoreConfig::Fs { root }, Default::default()).expect("local blob store"),
        Default::default(),
    )
}

pub(super) async fn seed(
    w: &World,
    wf: sagat_domain::definition::WorkflowId,
    dir: &Path,
    key: &str,
) {
    let config = SecretsConfig::parse(&format!("dr:{key}")).expect("test key");
    let access = BlobAccess {
        tenant_id: w.admin.tenant_id(),
        namespace_id: w.namespace.id(),
    };
    SecretService::new(w.store.clone(), SystemClock, config.cipher())
        .put(&w.admin, access.namespace_id, NAME, VALUE.to_vec(), &ctx())
        .await
        .expect("seal test value");
    let live = blobs(&w.db.pool, dir.join("objects"));
    let meta = live
        .write_input(
            access,
            w.admin.subject().as_str(),
            WriteRequest {
                content_type: ContentType::parse("application/json").expect("type"),
                expected_size: None,
                expected_digest: None,
            },
            byte_stream(vec![Ok(bytes::Bytes::from_static(OBJECT))]),
        )
        .await
        .expect("write test object");
    sagat_application::runs::RunService::new(
        w.store.clone(),
        SystemClock,
        Engine::new(JsonEvaluator),
        DefinitionCache::new(Arc::new(JsonIrCodec), 16),
    )
    .with_run_inputs(Arc::clone(w.runs.run_inputs()))
    .with_input_blobs(live)
    .start_with_blob(
        &w.admin,
        &StartRun {
            namespace: "payments",
            workflow: wf,
            version: None,
            input: &[],
            correlation_id: None,
            deadline: None,
            key: "dr-a-00000000",
        },
        meta.id(),
        &ctx(),
    )
    .await
    .expect("commit the object as the first run input");
    let ids = (
        access.tenant_id.as_uuid(),
        access.namespace_id.as_uuid(),
        meta.id().as_uuid(),
    );
    std::fs::write(
        dir.join("probe.json"),
        serde_json::to_vec(&ids).expect("ids"),
    )
    .expect("write ids");
}

pub(super) async fn check(
    store: &PgRunStore,
    pool: &sqlx::PgPool,
    dir: &Path,
    key: &str,
) -> Result<(), &'static str> {
    let ids = std::fs::read(dir.join("probe.json")).map_err(|_| "missing ids")?;
    let (tenant, namespace, blob): (Uuid, Uuid, Uuid) =
        serde_json::from_slice(&ids).map_err(|_| "invalid ids")?;
    let access = BlobAccess {
        tenant_id: TenantId::new(tenant),
        namespace_id: NamespaceId::new(namespace),
    };
    // This disposable database contains exactly one secret version. Check its
    // identity before attempting to open it with the separately held key.
    let rows = store
        .versions_not_sealed_under("unused", None, 2)
        .await
        .map_err(|_| "secret catalog")?;
    let [row] = rows.as_slice() else {
        return Err("secret count");
    };
    if row.meta.tenant_id != access.tenant_id
        || row.meta.namespace_id != access.namespace_id
        || row.meta.name.as_str() != NAME
    {
        return Err("secret identity");
    }
    let config = SecretsConfig::parse(&format!("dr:{key}")).map_err(|_| "invalid key")?;
    let value = SecretReader::local(config.cipher())
        .resolve(row)
        .await
        .map_err(|_| "decryption")?;
    if value.expose() != VALUE {
        return Err("secret contents");
    }
    let (_, mut body) = blobs(pool, dir.join("recovered-objects"))
        .read(access, BlobId::new(blob))
        .await
        .map_err(|_| "object read")?;
    let mut data = Vec::new();
    while let Some(chunk) = body.next().await {
        data.extend_from_slice(&chunk.map_err(|_| "object read")?);
    }
    if data != OBJECT {
        return Err("object contents");
    }
    Ok(())
}

#[tokio::test]
async fn recovery_requires_both_the_key_and_the_object() {
    let w = world().await;
    let root = tempfile::tempdir().expect("isolated storage");
    let dir = root.path();
    let key = sagat_infra_secrets::generate_key().expect("test key");
    let wrong = sagat_infra_secrets::generate_key().expect("wrong key");
    seed(&w, sleeper(&w, "probe").await, dir, &key).await;
    assert_eq!(
        check(&w.store, &w.db.pool, dir, &wrong).await,
        Err("decryption")
    );
    assert_eq!(
        check(&w.store, &w.db.pool, dir, &key).await,
        Err("object read")
    );
    std::fs::rename(dir.join("objects"), dir.join("recovered-objects")).expect("restore object");
    assert_eq!(check(&w.store, &w.db.pool, dir, &key).await, Ok(()));
}
