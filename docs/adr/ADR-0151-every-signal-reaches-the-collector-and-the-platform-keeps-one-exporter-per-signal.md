---
title: "Architecture decision 0151: Every signal reaches an OpenTelemetry Collector, and each process keeps one exporter per signal that never blocks the work"
type: decision
area: architecture
number: 0151
status: accepted
date: 2026-11-27
---

# Architecture decision 0151: Every signal reaches an OpenTelemetry Collector, and each process keeps one exporter per signal that never blocks the work

**Status:** Accepted (2026-11-27, delegate, Owner decision 2026-11-27-169, with design 015's approval); proposed 2026-11-26
**Decided by:** agent proposal with design 015, accepted by the agent preparing design 015 for build under the owner's
delegation (Owner decision 2026-11-24-4); recorded as Owner decision 2026-11-26-118. The owner may overrule it.
**Refines / supersedes:** refines Architecture decision 0017 decisions 4 (the exporter speaks OTLP/HTTP with JSON, configured by the
standard variables) and 5 (redaction on the way out) by adding logs and the Collector's scrape of metrics; supersedes none.
**Enforced by:** the unit tests of `crates/telemetry` for the log queue (drop, scrub, correlation) and the configuration
refusals (Tasks 015-2, 015-3); the resource-attribute test (Task 015-4); `otelcol-contrib validate` on both Collector
configurations in the step `OpenTelemetry Collector validate` of `.github/workflows/ci.yml`, and the attribute-filter
drift and behaviour tests (Tasks 015-5, 015-6); the measurement of Non-functional requirement
015-001 (Task 015-9). Until they exist: review only.

## Context

Spans reach the Collector over OTLP/HTTP with JSON; metrics are a Prometheus page; logs are JSON lines on standard
output, unlinked to spans in a backend (design 015, The Problem). Operators run OTLP-native backends and expect one
pipeline.

## Decision

1. Traces and logs MUST be exported by each process over OTLP/HTTP with JSON, each through a bounded queue whose submit
   never waits: a full queue drops and counts. A log record MUST carry the trace id and span id of the span it was
   written in and MUST be scrubbed as standard output is. Standard output keeps its JSON lines.
2. Metrics MUST reach the Collector by its Prometheus receiver scraping each process's admin port. No process gains a
   second metrics pipeline; names, units and closed labels are unchanged.
3. A process MUST read the Collector's authentication header from a file when one is configured
   (`OTEL_EXPORTER_OTLP_HEADERS_FILE`, in the format of `OTEL_EXPORTER_OTLP_HEADERS`, overriding the variables' header
   of the same name, re-read when its content changes and after a `401`).
4. No resource attribute or metric label MAY carry a tenant, namespace, run or sink id.
5. The repository MUST ship a production Collector configuration with TLS, bearer authentication, a memory limiter and
   an attribute filter generated from the platform's sensitive-name rule, which replaces string values and keeps other
   types as the process does. Each metrics store receives the series by one path only (in development the Collector is
   the only scraper), so that no series arrives twice.

## Considered options

1. **OTLP for traces and logs, a scrape for metrics** — one implementation per signal; the process knows each line's
   span.
2. **OTLP for all three in the process** — a second metrics pipeline with its own cardinality and failure modes.
3. **A file shipper for logs** — loses the span of each line unless parsed back; depends on the container runtime.

## Consequences

A log line can now leave the process twice (standard output and OTLP); both are scrubbed the same way. A Collector that
is down costs dropped telemetry, counted, never latency. Protobuf and gRPC encodings stay a follow-up (Gap 015-001).

## Evidence

Design 015 (`docs/specs/015-opentelemetry-and-openbao/design.md`), `crates/telemetry/src/otlp.rs` (the span queue this
decision copies for logs), `infra/observability/otel-collector.yaml`.
