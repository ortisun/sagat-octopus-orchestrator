## What and why

<!-- One coherent change. Name the feature (docs/specs/<number>-<name>/) and the steps of its plan this builds.
     If the pull request needs something from the owner, say so in the first line. -->

Refs: <!-- feature 045, steps 14 to 16 -->

## How it was verified

<!-- The commands and what they printed: counts of passed, failed and ignored. Say what was not run and why.
     `scripts/verify.sh` runs what CI will run for this branch. -->

- [ ] `scripts/verify.sh` on this branch; its last lines are pasted above
- [ ] The tests of what changed also pass as the runtime role (`--runtime-role`), when a table, a grant or a query changed
- [ ] A new test was seen failing before the change that makes it pass
- [ ] Generated files (the reference pages, the Studio's types, golden files) were regenerated after reading their diff

## What changes for a user or an operator

- [ ] The page that describes the behaviour changed in this pull request: the guide, the reference, the runbook or the contract
- [ ] Tenant boundary, typed errors, audit records and telemetry are covered; no sensitive data in a log
- [ ] The failures are tested: a crash, a duplicate, a race, a lost delivery, a restart

## Decisions

- [ ] A decision that is hard to reverse has a record in `docs/adr/` (`/adr`); an owner decision is in `docs/project/owner-decisions.md`
- [ ] A migration follows `/migration`; nothing edits a migration that `develop` already has

## Risk and rollback

<!-- Compatibility with runs in flight and with older readers; how to roll back. -->
