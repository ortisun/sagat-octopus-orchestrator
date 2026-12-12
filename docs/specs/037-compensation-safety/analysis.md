---
title: "Planning analysis — feature 037"
type: record
area: specs
date: 2026-11-01
---

# Planning analysis — feature 037

Status: approved delivery-1 implementation is locally validated, with all 32 delivery tasks evidenced.
No release, merge or formal Constitution/ADR adoption is claimed. User story 037-04 evidence/design tasks remain
open and do not substitute for later implementation/acceptance tasks after approval.

## Requirement coverage

| Requirement | Tasks | Named evidence purpose (task supplies path/verification) | Boundary |
|---|---|---|---|
| Requirement 037-001 | Task 037-001, Task 037-011, Task 037-012, Task 037-014 | Default review across explicit/collection/loop; stop and restart | D1 |
| Requirement 037-002 | Task 037-002, Task 037-015, Task 037-016, Task 037-026 | Explicit immutable fail only, no inferred scope policy | D1 |
| Requirement 037-003 | Task 037-004, Task 037-015, Task 037-016, Task 037-017 | Known failure vs unknown; truthful terminal retained evidence | D1 |
| Requirement 037-004 | Task 037-011, Task 037-012, Task 037-014 | Before/after cancel/deadline, no terminal reopen | D1 |
| Requirement 037-005 | Task 037-015, Task 037-016, Task 037-017 | Independent/dependent order and terminal quiescence | D1 |
| Requirement 037-006 | Task 037-003, Task 037-004, Task 037-009, Task 037-010 | False/absent highRisk and all report sources | D1 |
| Requirement 037-007 | Task 037-011, Task 037-012, Task 037-013, Task 037-014 | Lookup/review persists across stop and continuation | D1 |
| Requirement 037-008 | Task 037-003, Task 037-004, Task 037-010, Task 037-032, Task 037-033 | Every negative reviews now; authoritative final-absence automation later | Partial: final-absence contract gate |
| Requirement 037-009 | Task 037-003, Task 037-004, Task 037-007, Task 037-008, Task 037-010 | No direct original retry from unknown, even privileged; outcome-bearing resolution required | D1 |
| Requirement 037-010 | Task 037-005, Task 037-006, Task 037-026, Task 037-032, Task 037-033 | No defensive action now; pinned qualified positive path later | Partial: qualified path open |
| Requirement 037-011 | Task 037-032, Task 037-033 | Real provider applied/absent/late/repeat/finality matrix | User story 037-04 open |
| Requirement 037-012 | Task 037-032, Task 037-033 | Authoritative provider evidence, adapter release and approver | User story 037-04 open |
| Requirement 037-013 | Task 037-032, Task 037-033 | Publication/use current authority, integrity and scoped identity | User story 037-04 open |
| Requirement 037-014 | Task 037-005, Task 037-006, Task 037-008, Task 037-026, Task 037-032, Task 037-033 | No exception now; qualified-reference rejection and revocation later | Partial: runtime qualification open |
| Requirement 037-015 | Task 037-002, Task 037-014, Task 037-018, Task 037-019, Task 037-020, Task 037-021, Task 037-022, Task 037-023, Task 037-024, Task 037-025, Task 037-030 | Final-result contract, pending-as-unknown, human provenance | D1 contract; actual provider truth not proven |
| Requirement 037-016 | Task 037-003, Task 037-004, Task 037-007, Task 037-008, Task 037-032, Task 037-033 | Unknown compensation reviews now; qualified safe-repeat later | Partial: qualified repeat open |
| Requirement 037-017 | Task 037-018, Task 037-019, Task 037-020, Task 037-021, Task 037-022, Task 037-023, Task 037-024, Task 037-026, Task 037-032, Task 037-033 | Language/plugin gives no exception now; qualified identity parity later | Partial: qualification open |
| Requirement 037-018 | Task 037-014, Task 037-027, Task 037-032, Task 037-033 | One durable lookup/manual winner; qualified action races later | Partial: qualified action open |
| Requirement 037-019 | Task 037-014, Task 037-017, Task 037-025, Task 037-030, Task 037-031 | Existing views, failed/skipped distinctions and human provenance | D1 |
| Requirement 037-020 | Task 037-030, Task 037-031 | Evidence location, retention controls or their absence and operator follow-up | D1 docs |
| Requirement 037-021 | Task 037-002, Task 037-003, Task 037-004, Task 037-026, Task 037-028 | Every leased Activity external-capable; internal controls and child lifecycle unchanged | D1 |
| Non-functional requirement 037-001 | Task 037-009, Task 037-014, Task 037-027, Task 037-032, Task 037-033 | Atomic state/audit/outbox; qualification-use transaction later | Partial: qualification open |
| Non-functional requirement 037-002 | Task 037-008, Task 037-014, Task 037-026, Task 037-028, Task 037-032, Task 037-033 | Current manual authority, isolation and secret-free audit; qualification later | Partial: qualification open |
| Non-functional requirement 037-003 | Task 037-008, Task 037-025, Task 037-029, Task 037-030 | Typed code/refusal, bounded metrics/traces, authorized queries | D1 |
| Non-functional requirement 037-004 | Task 037-005, Task 037-010, Task 037-013, Task 037-014, Task 037-027, Task 037-032, Task 037-033 | Replay/identity/restart; pinned qualification replay later | Partial: qualification open |
| Non-functional requirement 037-005 | Task 037-009, Task 037-017, Task 037-029 | Recovery retained under quota, no busy waiting/lease holding | D1 |
| Non-functional requirement 037-006 | Task 037-001, Task 037-002, Task 037-030, Task 037-031 | Fresh coordinated installation, no live-version reinterpretation/unsafe rollback | D1 |
| Success criterion 037-001 | Task 037-011, Task 037-012, Task 037-013, Task 037-014 | Full stop/deadline and restart matrix | D1 |
| Success criterion 037-002 | Task 037-015, Task 037-016, Task 037-017 | No active/runnable/waiting terminal compensation | D1 |
| Success criterion 037-003 | Task 037-003, Task 037-004, Task 037-005, Task 037-006, Task 037-009, Task 037-010, Task 037-026, Task 037-028 | Every tested unqualified unknown holds | D1 |
| Success criterion 037-004 | Task 037-032, Task 037-033 | Provider-specific qualification matrix, later implementation required | User story 037-04 open |
| Success criterion 037-005 | Task 037-014, Task 037-027, Task 037-032, Task 037-033 | Current races/isolation; qualified-exception races later | Partial: qualification open |
| Success criterion 037-006 | Task 037-018, Task 037-019, Task 037-020, Task 037-021, Task 037-022, Task 037-023, Task 037-024, Task 037-025, Task 037-030, Task 037-031, Task 037-034 | Six SDKs plus operator demo distinguish outcomes | D1 |
| Success criterion 037-007 | Task 037-031, Task 037-032, Task 037-033 | All requirements have acceptance evidence before full completion | Open until User story 037-04 also implemented/tested |

## Open gates and limitations

- The owner approved delivery-1 implementation (Task 037-001..031 and Task 037-034) on 2026-11-01.
  Delivery-1 implementation and local validation are complete; formal Constitution/ADR adoption through PR remains pending.
- Delivery 1 can satisfy conservative defaults without a provider registry. It cannot close
  positive qualification, actual-use revocation, provider-finality evidence or Success criterion 037-004.
- A contractually final CompleteStep is still a worker assertion. Unit tests and simulated
  conformance cannot prove the provider or worker truth. No financial readiness is claimed.
- Arbitrary SDK-handler purity is deliberately not certified. Engine controls retain their own
  semantics; external-capable activities follow the conservative default.
- Existing feature-014 activation gaps and unrelated reset work remain open. This plan does not
  claim their completion or imply approval to change their scope.
- Real runtime, SDK and browser checks have run; exact passing and failed checkpoints are in
  [validation-report.md](validation-report.md). Final composed gates remain open until recorded.

## Review evidence

Two read-only research agents inspected recovery paths and qualification authority separately.
Their proposals informed the design; that is research, not independent acceptance. A separate
fresh-context design critic reviews the assembled plan against the installed Heilmeier standard.
The completed R1/R2 findings and resolutions are retained in [planning review](evidence/planning-review.md).
R2 found no remaining blocker for human design approval at that planning checkpoint.
Subsequent implementation evidence is recorded separately in the validation report.
A selected design-critique stage is not all five stages of a design review or a full drift-report rerun.


### Delivery-1 correction checkpoint (2026-11-01)

The minimatch audit blocker is closed by a reviewed local import bridge to pinned upstream
11.0.1, consumer-scoped resolution, actual-tool regressions and verified Node 22 filtered Docker
installation. No matcher fork or advisory exclusion. Two independent runtime review findings
(scoped Retry after stop/ancestor drain and successful-output refusal losing recovery) have
RED/GREEN evidence and fixes; see [correction summary](evidence/d1-review-correction-summary.md).
The 1/100/1,000 review measurement passed with query plans and host/budget context. Full composed
workspace discovery completed with retained REDs and separately verified corrections. Compose and
browser gates passed. The broader SDK CI corrections, executable examples, native-sandbox checks
and final static gates passed through the recorded correction retests. User story 037-04 remains open.


The owner explicitly retained feature-009 final secret-output failure for this delivery;
ordinary `SECRET_IN_OUTPUT` is a documented compatibility limit, not an unresolved approval.
Storage-refusal preservation must not be generalized to every rejected report.


Task 037-031 closed with the final composed ledger in [validation-report.md](validation-report.md):
original workspace/SDK REDs are retained, all affected cases were corrected and retested, and
unchanged cases retain their broad-run evidence. This is not a claim that the original broad
commands exited zero. All six SDKs are represented. The owner-confirmed 009 boundary, fresh-install
restriction, retention gaps and absence of real-provider qualification remain explicit.
