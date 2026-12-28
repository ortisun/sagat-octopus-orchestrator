# Canonical design contracts

- `openapi.yaml`: REST endpoints of the control plane and runs.
- `worker.proto`: gRPC for worker registration, leases, heartbeat, complete/fail.
- `model-turn.schema.json` describes the planned version 1 model result. The agent node and worker resolvers are contract definitions only. See [feature 025](../docs/specs/025-ai-agents-mcp/contracts/README.md) for the activation sequence.
- `events.asyncapi.yaml`: NATS event envelopes and integrations.
- `workflow.schema.json`: declarative IR validated by JSON Schema 2020-12.
- `schema.sql`: **illustrative SQL model** to guide reviewed migrations; do not use as a production migration without reviewing composite foreign keys/tenant isolation, indexes, partitioning and policies.

## Rules

1. These contracts are design proposals; they do not present themselves as working endpoints.
2. If the contracts change, update all SDKs, conformance tests and `docs/project/traceability.md`.
3. `workflow.schema.json` validates the basic format; extra semantic validation checks node uniqueness, references, cycles, branches, Saga scopes and fanout limit.
4. `worker.proto` requires mTLS authentication/worker session scoped via interceptor in addition to payload fields.
5. `openapi.yaml` does not allow an arbitrarily supplied tenant_id in the request; authorization resolves the tenant.
6. `worker.proto` stays wire compatible with the one of the last release tag: a field, message, enum value or method is never removed, renamed, renumbered or retyped without being reserved. `python3 scripts/check-protocol-against-release.py` checks it with `buf breaking`; CI runs it in the contracts job of a release. `worker.baseline.json` is regenerated with the protocol, so it does not replace this check.
