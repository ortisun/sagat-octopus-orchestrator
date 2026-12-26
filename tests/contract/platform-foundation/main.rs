//! Contract tests of the authentication boundary (FR-001-007, NFR-001-SEC).
#![allow(clippy::expect_used, clippy::panic)]

#[path = "../../support/mod.rs"]
mod support;

mod auth;
mod fixtures;
mod step_log_ceiling;
mod tenant_issuers;
