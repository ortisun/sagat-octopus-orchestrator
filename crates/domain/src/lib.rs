//! Pure domain model of Sagat Octopus Orchestrator.
//!
//! This crate must stay free of web, database, broker and serialization-format
//! dependencies (see `AGENTS.md` rule 5). The rule is enforced in CI by
//! `scripts/check-architecture.py`.

#[macro_use]
mod macros;

pub mod audit;
pub mod batch;
pub mod binding;
pub mod business_ids;
pub mod classification;
pub mod connectors;
pub mod database;
pub mod definition;
pub mod egress;
pub mod events;
pub mod execution;
pub mod identity;
pub mod managed_catalog;
pub mod operations;
pub mod operators;
pub mod outbound;
pub mod quota;
pub mod resources;
pub mod saga;
pub mod schedules;
pub mod scripts;
pub mod secrets;
pub mod sharding;
pub mod step_logs;
pub mod triggers;
pub mod variables;
pub mod versioning;
pub mod workflow;

pub mod blobs;
