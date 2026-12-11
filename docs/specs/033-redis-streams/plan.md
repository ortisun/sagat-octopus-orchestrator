---
title: "Tasks — Redis Streams, release 0.3.0"
type: plan
area: specs
date: 2026-10-27
summary: "The steps that build feature 033, tasks — Redis Streams, release 0.3.0, with the proof that closes each."
---

# Tasks — Redis Streams, release 0.3.0

- [x] Task 033-001 Record owner scope, Architecture decision 0069, contract/retention/security boundaries and dependency mapping.
  Verify: spec/plan/ADR agree with selected owner option; no existing feature/id is overwritten.
- [x] Task 033-002 Add failing internal Redis adapter/configuration cases; implement async XADD publisher
  and typed selectable engine transport. Verify real Redis output, bounds, redaction and NATS regressions.
- [x] Task 033-003 Add failing Redis callback destination/domain/API/store cases; implement BrokerKind,
  bounded settings, canonical contracts and additive guarded migration. Verify tenant/runtime-role lifecycle.
- [x] Task 033-004 Extend guarded outbound publishing with current namespace secret/TLS/egress handling.
  Verify real acknowledged delivery, exact metadata/body, denied/invalid/wrong-type failures and no secret logs.
- [x] Task 033-005 Prove ambiguous ACK duplicate identity, outage/restart, retry/DLQ/redrive, fencing and
  existing HTTP callback behavior using disposable fixtures and deterministic barriers.
- [x] Task 033-006 Add pinned Compose Redis/AOF/healthcheck, deployment selection and operator examples;
  regenerate/check Studio types and canonical REST/AsyncAPI contracts.
- [ ] Task 033-007 Run appropriate format/lint/static/contract/integration gates; update validation report,
  traceability, roadmap and release 0.3 dependency evidence. Tick only obtained acceptance.


Evidence for Task 033-001..006: [validation report](validation-report.md), actual gates dated 2026-10-27.
Task 033-002: 27 engine configuration cases, plus 28 Redis cases and 111 existing event regressions.
Task 033-003: public API/schema/tenant/runtime-role lifecycle and guarded migration cases.
Task 033-004: real TLS/ACL/rotation/DB/pinned-DNS/secret/boot cases in tls.rs/bootstrap.rs.
Task 033-005: actual lost wire ACK, crash/stale publisher, outage/DEAD/redrive and 111 legacy cases.
Task 033-006: actual Compose Healthy/AOF/loopback proof and teardown; 25 Helm contracts; Studio type drift,
typecheck/lint and canonical REST/AsyncAPI contracts.
Task 033-007: actual old callback writer/reader, login/session revocation, process join before Redis
activation and preserved old rows now pass; six source-bound released profiles, 139 messaging/
Redis regressions and five common scenarios in six SDKs pass on the combined tree. Evidence:
[released-callback-cutover.md](released-callback-cutover.md). The final release-tree gates remain
open; no acceptance is inferred from the default-off flag.
