---
title: "Research: Nested collections and the capacity program (design 039)"
type: record
area: specs
date: 2026-11-26
---

# Research: Nested collections and the capacity program (design 039)

The registers of design 039 (`docs/specs/039-nested-collections/design.md`). Append-only. Feature 014's registers
(`docs/specs/014-workflow-primitives/research.md`: Decisions 701 to 715, Gaps 706 to 726, Owner questions 701 to 706) stay
there and are cited, not copied.

## Decisions

| Id | Decision | Date |
|---|---|---|
| Decision 039-001 | Accept Architecture decision 0078 as written; decide its open items in Architecture decision 0154. | 2026-11-26 |
| Decision 039-002 | The engine creates groups and members in the admitting transaction; a child joins after the parent-first creation locks, taking the group `FOR UPDATE NOWAIT`; `Busy` retries on the next tick with no attempt consumed. | 2026-11-26 |
| Decision 039-003 | The sweeper's five selections (final holder, final non-holder, quiescent holder to vacate, vacant group to acquire, vacant group with only final members); at most 256 candidates and 64 commands per tick per replica. | 2026-11-26 |
| Decision 039-004 | Fairness: a quantum of 1 second (100 milliseconds to 60 seconds) and oldest-ready-first `Acquire`; `held_since` on the header. | 2026-11-26 |
| Decision 039-005 | Scoped-path members get `VacatePath`, `AcquirePath` and `capacity_path_transfer_receipts`, quiescence over the iteration path. | 2026-11-26 |
| Decision 039-006 | Receipts: the latest 16 per group and those younger than 24 hours; purged in batches of 1,000. | 2026-11-26 |
| Decision 039-007 | The worker's lock sequence is `contracts/worker-lock-sequence.json`, checked by `scripts/check-capacity-activation.py`. | 2026-11-26 |
| Decision 039-008 | Nesting depth at most 4 collection or loop levels in 0.3.0. | 2026-11-26 |
| Decision 039-009 | Activation through the registry requirement `nested-collections-v1`; a dedicated full-stack nested run before activation, repeated by the release-candidate run. | 2026-11-26 |
| Decision 039-010 | The codec opening is listed shape by shape (design 039, Technical Plan 8) against the gates of `published_collection_definition` read on 2026-11-26. | 2026-11-26 |
| Decision 039-011 | After the architecture review (2026-11-26, round 1), under Owner decision 2026-11-24-4: a scoped guard keyed by (run, root node, iteration index) in both lease producers, amending Architecture decision 0075's fail-closed rule once the requirement is recorded; `FinishPath` for every terminal outcome and body shape; descendant admission through a membership context that skips the fresh-admission check; groups only for versions published with nesting; the tenant unit released when the group retires; a capability listed only when `SAGAT_NESTED_COLLECTIONS=on` runs the guard or the creator and sweeper, and a removal `verify` while groups are not retired; `RequestYield` so the quantum gates a busy holder's new leases; the partial unique index on ACTIVE scoped-path members; the chain first in the commands' lock order; grants and retention triggers listed; retired groups deleted with their root run; groups served by the replica of the root run's shard, with the throughput derived; no vacate of a single-member group; the cost requirement restated for the requirement off and on; the lock file extended to the creator and the commands, with a caller allow-list. | 2026-11-27 |

## Gaps

| Id | Gap | State |
|---|---|---|
| Gap 039-001 | A zombie worker or a blocking activity holds possession (feature 014's Gap 723). | Open; HELD-age alert |
| Gap 039-002 | The quantum's default is unmeasured. | Open; Task 039-15 |
| Gap 039-003 | Depth beyond 4 levels. | Open; follow-up |
| Gap 039-004 | `onError` at the entry of a nested collection (as Gap 042-008). | Open; follow-up |
| Gap 039-005 | Work leased before a join has no possession; asserted for every join other than a new child. | Open; Task 039-5 |
| Gap 039-006 | Triggers on a workflow with a `forEach` (taken over from Gap 042-003). | Open; follow-up |
| Gap 039-007 | An approval inside a body waits for scoped compensation of approvals (Decision 295 of feature 014). | Open; Task 039-10 checks it |

## Owner questions

The open item of the first draft ("whether the first full-stack run may be the release event itself") and the open items
of Architecture decision 0078 are decided under Owner decision 2026-11-24-4 (Owner decisions 2026-11-26-140 to 2026-11-26-150).
