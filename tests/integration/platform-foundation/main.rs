//! Feature 001 integration suite against a real PostgreSQL (T001-006, T001-007, T001-028).
#![allow(clippy::expect_used)]

#[path = "../../support/mod.rs"]
mod support;

mod constraints;
// Part of it is read only by the tests of crates/infra-postgres, which include this file.
#[allow(dead_code)]
mod downs;
mod downs_with_data;
mod flows;
mod least_privilege;
mod migrations;
mod runtime_privileges;
mod runtime_role;
mod store;
mod test_database;

mod idempotency;
