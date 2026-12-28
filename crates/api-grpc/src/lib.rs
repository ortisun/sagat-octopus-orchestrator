//! gRPC adapter of the worker protocol (`contracts/worker.proto`).
//!
//! The stubs are generated at build time from the contract that every SDK also uses, so the Rust
//! server and the SDKs cannot drift apart. The adapter authenticates with the same bearer-token
//! pipeline as the REST API ([`sagat_api_http::authenticate_bearer`]), maps errors with the same
//! classification, and delegates every rule to `sagat_application::worker::WorkerService`.

mod blobs;
/// The wire answer to a managed database or lake step (`response`).
pub mod database;
pub mod lake_connection;
mod limits;
mod request;
mod server;
mod service;
mod status;
mod step_logs;
mod undelivered;

/// Generated messages, server and client of `sagat_octopus_orchestrator.v1`.
#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    missing_docs,
    unreachable_pub
)]
pub mod pb {
    tonic::include_proto!("sagat_octopus_orchestrator.v1");
}

impl std::fmt::Debug for pb::ResolvedSecret {
    /// The value of a secret never prints.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ResolvedSecret")
            .field("name", &self.name)
            .field("version", &self.version)
            .field("value", &"<redacted>")
            .finish()
    }
}

pub use blobs::{BLOB_CHUNK_BYTES, BlobTransfer};
pub use server::{AdmissionProvider, GrpcConfig, TlsConfig, serve, worker_service};
pub use service::WorkerGrpc;
pub use status::{ERROR_METADATA, RETRY_AFTER_METADATA, to_status};
pub use step_logs::{DEFAULT_STEP_LOG_TENANT_CALLS, StepLogAppender, StepLogBudgets};
pub use undelivered::{
    Abandonment, DEFAULT_WITHDRAWAL_CONCURRENCY, DeliveryProbe, Withdrawals, withdrawal_concurrency,
};

impl std::fmt::Debug for pb::ResolvedDatabase {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ResolvedDatabase { <redacted> }")
    }
}
/// A lake connection prints the names of its credentials and never their values.
fn debug_connection(
    f: &mut std::fmt::Formatter<'_>,
    name: &str,
    credentials: &std::collections::HashMap<String, Vec<u8>>,
) -> std::fmt::Result {
    let mut names: Vec<&String> = credentials.keys().collect();
    names.sort();
    let redacted: Vec<String> = names
        .into_iter()
        .map(|key| format!("{key}: <redacted>"))
        .collect();
    f.debug_struct(name)
        .field("credentials", &redacted)
        .finish_non_exhaustive()
}
impl std::fmt::Debug for pb::IcebergConnection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        debug_connection(f, "IcebergConnection", &self.credentials)
    }
}
impl std::fmt::Debug for pb::ObjectStorageConnection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        debug_connection(f, "ObjectStorageConnection", &self.credentials)
    }
}
impl std::fmt::Debug for pb::ClickHouseConnection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        debug_connection(f, "ClickHouseConnection", &self.credentials)
    }
}
impl std::fmt::Debug for pb::DatabaseValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("DatabaseValue { <redacted> }")
    }
}
impl std::fmt::Debug for pb::database_value::Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("DatabaseValue::Value(<redacted>)")
    }
}

// Model input, tool arguments, endpoint details and credentials stay out of diagnostics.
impl std::fmt::Debug for pb::ResolvedModelCall {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ResolvedModelCall { <redacted> }")
    }
}
impl std::fmt::Debug for pb::ResolvedMcpCall {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ResolvedMcpCall { <redacted> }")
    }
}
impl std::fmt::Debug for pb::AiEndpoint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("AiEndpoint { <redacted> }")
    }
}
impl std::fmt::Debug for pb::McpEndpoint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("McpEndpoint { <redacted> }")
    }
}

// A step-log batch (feature 041): only counts print, never a message, an exception, a field, a token
// or the identity of the attempt (FR-041-007 (d)).
impl std::fmt::Debug for pb::AppendStepLogsRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AppendStepLogsRequest")
            .field("records", &self.records.len())
            .finish_non_exhaustive()
    }
}
// The last records of an attempt on its report (design 041 section 2a): its counts only.
impl std::fmt::Debug for pb::StepLogCarry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StepLogCarry")
            .field("records", &self.records.len())
            .field("highest_sequence", &self.highest_sequence)
            .finish()
    }
}
impl std::fmt::Debug for pb::StepLogRecord {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StepLogRecord")
            .field("sequence", &self.sequence)
            .field("fields", &self.fields.len())
            .finish_non_exhaustive()
    }
}
impl std::fmt::Debug for pb::StepLogField {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("StepLogField { <redacted> }")
    }
}
impl std::fmt::Debug for pb::step_log_field::Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("StepLogField::Value(<redacted>)")
    }
}
