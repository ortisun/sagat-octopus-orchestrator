---
title: "Architecture decision 0158: The operator may trust an issuer for exactly one tenant; its tokens name a subject and never a tenant"
type: decision
area: architecture
number: 0158
status: accepted
date: 2026-12-23
---

# Architecture decision 0158: The operator may trust an issuer for exactly one tenant; its tokens name a subject and never a tenant

Decided by: owner (Owner decisions 2026-12-23-2 and 2026-12-23-3). Drafted by an agent after Owner decision 2026-12-23-1, which asked for the capability.
Supersedes: nothing. It narrows two rules of [Architecture decision 0140](ADR-0140-the-control-plane-brokers-federated-sign-in-and-issues-short-lived-platform-tokens-the-tenant-comes-from-the-connection.md): rule 4, which refuses every issuer but the deployment's and the platform's, and rule 10, by which the engine verifies the deployment issuer only.
Enforced by: `tests/contract/platform-foundation/tenant_issuers.rs`, `tests/e2e/platform-foundation/tenant_issuers.rs`, and `tenant_issuers_are_off_unless_every_one_is_well_formed` in `apps/control-plane/tests/config.rs`.

## Context

The API and the engine trust one issuer, and read the tenant from a claim of its tokens. Hodor, an identity provider with
many tenants, gives each tenant an issuer of its own (`{base}/t/{slug}`) and writes no claim that names the tenant. Its
claim mappers do not apply to the tokens of programs. A program that Hodor identifies can therefore not start a run or
serve as a worker here, whatever the operator configures.

Architecture decision 0140 answers another question: how a tenant's administrator connects the company's provider so that
**people** sign in. It rejected accepting each provider's tokens directly, because SAML has no such token, a
provider's claims would choose the subject, revocation would follow each provider's token lifetime, and the Studio would
need a content security policy per provider. It is not built. Programs do not use SAML or the Studio.

## Decision

1. The operator MAY list issuers in the deployment's configuration, each bound to one tenant. No API, tenant administrator
   or token MAY add or change one.
2. The tenant of a token of such an issuer MUST be the one the list names. A claim that names a tenant MUST be ignored.
3. The unverified `iss` MAY only choose which issuer's verifier checks a token. That verifier MUST use the keys of its own
   issuer alone and MUST require the same `iss` in the signed claims.
4. The audience, algorithm, lifetime and clock rules of the deployment issuer MUST apply, and the JOSE `typ` MUST be
   `at+jwt`.
5. A token with `act` or `cnf` MUST be refused until this API can record the actor or check the proof.
6. The role MUST still come from the membership, read on every request.
7. The request budget of a subject MUST be counted inside its tenant for these tokens.
8. Issuers that hang MUST NOT take the request slots of other tenants: at most 16 requests wait for the keys of one, and
   at most a quarter of the slots of the process for those of all of them. The rest get `503` at once.
   A batch of step logs, which has few places of its own, never waits for them.
9. An issuer whose tokens name too many subjects that are no member MUST be refused before the database is asked. The
   budget is the default budget of a tenant.
10. With no issuer listed, behaviour MUST NOT change.
11. This is for programs. People keep signing in as Architecture decision 0140 says. Nothing in a token tells the two apart
   for every provider, so the rule is the operator's to keep and no test enforces it.

## Options considered

1.  **Issuers bound to one tenant, in the deployment's configuration.** Chosen. It keeps the principle of Architecture
    decision 0140, that the tenant comes from the connection and never from a claim, and needs no table, route or key.
2.  **A tenant claim in Hodor's program tokens.** It lost because the API would still trust a single issuer, so it serves
    installations of one tenant only.
3.  **The broker of Architecture decision 0140, extended to programs.** It lost for now: it is a large feature that is not
    built, and it would add a token exchange to every program.
4.  **An exchange service in the project One.** It lost because that service would hold a key able to sign in to every
    tenant.

## Consequences

- A program of any provider with one issuer per tenant works without a change to that provider.
- An issuer can act as any member of its tenant, since it chooses the `sub`. The operator trusts it with that tenant and
  nothing else.
- The audit trail names the subject and not the issuer. An action of `alice` signed in by the tenant's issuer looks like
  one of `alice` signed in by the deployment issuer.
- A caller without a valid token can find out whether an issuer is listed, at any time: by how long a forged token takes
  to be refused, or by a `503` instead of a `401` when that issuer's keys cannot be read or too many requests wait for
  keys.
- Programs without a membership can spend the budget of rule 9. Until it refills, the members that sign in through the
  same issuer are refused too, workers' heartbeats included. Other tenants, and the deployment issuer, are not affected.
- A withdrawn issuer works until every process restarts with the new list. An issued token keeps working until it expires,
  at most one hour, as for the deployment issuer.
- Each issuer costs a key cache and an HTTP client in every process, hence the limit of 64. An installation with more
  tenants of this kind needs the list in the database, which is another decision.
- An API and an engine with different lists disagree about who is signed in. Nothing detects this.
- The way back is to remove the setting. No stored data depends on it.
- When Architecture decision 0140 is built, its platform issuer must also be refused as an entry of this list, and the
  tokens of a listed issuer must be refused a subject that starts with `federated:`, as rule 3 there asks of the
  deployment issuer.

## Evidence

The tests named above cover both directions of a cross-tenant attempt, a key identifier shared by two issuers, an ID token,
another audience, delegated and key-bound tokens, an issuer that is down, one that hangs, one that invents subjects, and a
worker that registers with the engine. The behaviour of Hodor was read in its
documentation at commit `250f9e1c`. No Hodor server took part in these tests.
