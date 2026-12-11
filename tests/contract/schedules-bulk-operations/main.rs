//! Schedules and bulk run operations (feature 018): the REST and AsyncAPI contracts stay additive and
//! the reasons are documented.
//!
//! The modules land with the tasks that need them (see `docs/specs/018-schedules-bulk-operations/plan.md`).
#![allow(clippy::expect_used, clippy::panic)]

#[path = "../../support/mod.rs"]
mod support;

mod batch;
mod business_ids;
mod errors;
mod resets;
mod rest;
mod run_provenance;
mod unchanged;
