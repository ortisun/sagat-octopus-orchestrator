---
title: "Runbook: scripts and the sandbox runner (feature 005)"
type: runbook
area: runbooks
date: 2026-10-09
summary: "Operational notes for the part of the platform that runs code its tenants wrote."
---

# Runbook: scripts and the sandbox runner (feature 005)

Operational notes for the part of the platform that runs code its tenants wrote. Read `control-plane.md` and `execution-engine.md` first. Architecture and the reasons: `docs/adr/ADR-0013-…`; what is not built: the gaps of `docs/specs/005-inline-code-sandbox/research.md`, listed at the end so nobody assumes them.

## 1. What runs where

| Process | Holds | Never holds |
|---|---|---|
| **Control plane** (`control-plane serve`) | The scripts, versions, artifacts, build and test queues and execution records (PostgreSQL); the **signing key** (`SAGAT_SCRIPT_SIGNING_KEY`) | The container engine. It never starts a container or runs a script |
| **Execution engine** (`execution-engine serve`) | The worker protocol, the scheduler, the leases of script steps | Anything specific to scripts: a script step is an activity named `script.sha256-<hex>` |
| **Sandbox runner** (`sandbox-runner serve`) | The **container engine** (its socket), one tenant's `runner` token | A database connection, the signing key (only its public half, if given), the secrets of the tenant except the ones a step is leased |
| **The container** (one per build and per run) | The code, its input, its scratch area | A network, the host, the engine's socket, any secret it was not given, any file of the platform |

Without `SAGAT_SCRIPT_SIGNING_KEY` the control plane does not serve the script routes at all (`404`): an artifact is only trusted if the platform signed it.

## 2. Setting it up

1. **The signing key.** `control-plane script-key` prints a new Ed25519 key (PKCS#8, base64) to standard output and nothing else; keep it in the secret store of the control plane and set `SAGAT_SCRIPT_SIGNING_KEY`. Several control-plane replicas must share it. The key id (first 8 bytes of the SHA-256 of the public key) is on every artifact. **Rotation** is not built (Gap 101): replacing the key makes every existing artifact unverifiable by a runner that was given the old public key and re-signs nothing. Until it is, treat the key like the database password.
2. **The ceiling.** `SAGAT_SCRIPT_CEILING` is the most any script may be given (`v1;memory=<bytes>;cpu=<millis>;wall=<secs>;pids=<n>;output=<bytes>;scratch=<bytes>;egress=none|namespace`); the default is 256 MiB, one core, 30 s, 64 processes, 64 KiB of log, 32 MiB of scratch and **no network**. A script may ask for less and is refused (`ABOVE_CEILING`) for more. Each runner has a ceiling of its own (`SAGAT_RUNNER_CEILING`); a script runs under the smaller of the two. Letting scripts use the network (`egress=namespace`) is a decision about the namespace's egress policy too: a script can reach only what that policy allows, never loopback, link-local, private or metadata space (`security-governance.md`).
3. **The runner's identity.** A membership with the role `runner` in the tenant (`INSERT INTO memberships` as the owner role, like a worker's), a token from your identity provider with that subject and the tenant claim, and a **worker binding** for the script activities of every namespace it serves:
   `PUT /v1/namespaces/{ns}/worker-bindings/{runner}` with `{"activities": ["script.*"]}`. The role holds `worker:execute`, `script:build` and `script:execute` and nothing else: it cannot read, write or publish a script through the author's API, read a secret, or touch another tenant. A runner serves **one tenant** (its token's); a pool shared by several tenants is not built (G99).
4. **The runner process.** Environment: `SAGAT_RUNNER_API_URL`, `SAGAT_RUNNER_GRPC_URL` (https outside `SAGAT_ENV=dev`), `SAGAT_RUNNER_TOKEN_FILE` (read at every call: rotate the token by rewriting the file), `SAGAT_RUNNER_CA_FILE` for a private authority, `SAGAT_RUNNER_NAMESPACES=slug=id,…` for the namespaces whose script steps it serves (a runner with none builds and runs test runs only), `SAGAT_RUNNER_MAX_CONCURRENT` containers at once, and `SAGAT_RUNNER_TRUSTED_KEYS` — the public keys of the control plane, base64, so the runner does not have to ask it for its key (without them it asks once and keeps that key: trust on first use, Gap 102; a key that shows up later is not believed, so after a rotation restart the runner or configure the keys). `sandbox-runner help` lists the rest.
5. **Images.** `SAGAT_RUNNER_IMAGE_TYPESCRIPT` (default `node:24-alpine`), `SAGAT_RUNNER_IMAGE_PYTHON` (default `python:3.13-alpine`), `SAGAT_RUNNER_IMAGE_CSHARP_BUILD` (default `sagat/dotnet-builder:10.0.401`) and `SAGAT_RUNNER_IMAGE_CSHARP_RUNTIME` (default `sagat/dotnet-runtime:10.0.12`). Build the C# images with `runners/dotnet/Dockerfile.builder` and `.runtime` before starting a runner. C# source is compiled by Roslyn only in the build container; the separate runtime container receives signed managed assemblies and has neither an SDK nor a package catalog. The toolchain identity contains both C# image ids, or the language image id and shim hash for TypeScript/Python, so changing any image rebuilds the artifact. Name images by digest in production; a tag moves.

## 3. The runner is a high-value host

Whoever can reach the container engine's socket can start a privileged container that mounts the host, so **whoever controls the runner controls its machine**. The sandbox is as strong as the engine's runtime under it (`runc` here); a kernel or runtime bug is an escape. Therefore:

- Run the runner on machines that hold nothing else of value, in their own network segment with no route to the database, the control plane's admin port or the cloud metadata service (the containers have none, but the runner itself does). Block `169.254.169.254` for the host.
- Prefer a rootless engine or a sandboxed runtime (gVisor, Kata) on shared deployments: it is a setting of the engine (`--runtime`), not of the code (G98). The code asks for nothing the default runtime lacks.
- The runner's token is worth exactly one tenant's script sources and artifacts. Keep it out of the environment (`SAGAT_RUNNER_TOKEN_FILE`) and rotate it.
- Containers are labelled `sagat.sandbox=1`; the runner sweeps the ones older than `SAGAT_RUNNER_SWEEP_AFTER_SECS` (default an hour) every five minutes, which is what a runner that was killed mid-run leaves behind. `docker ps --filter label=sagat.sandbox=1` shows what is running.
- A container is created with: no network (`none`), read-only root, a `/tmp` of the policy's scratch size mounted `noexec,nosuid,nodev`, all capabilities dropped, `no-new-privileges`, the engine's default seccomp profile, user `65534`, memory with swap off, a CPU quota and a CPU-time limit, a process limit, a file-size limit, 256 open files, no core dumps, no log driver and nothing mounted. If an operator changes any of these in the engine's configuration, the guarantees change with it.

## 4. Operating

**Queues.** Builds and test runs are leased for 60 s, heartbeat every 20 s, and taken again by another runner when the lease runs out (three tries for a build, three for a test run). A test run nobody takes within two minutes fails as `SCRIPT_SANDBOX_UNAVAILABLE`. Script **steps** are the engine's: the runner polls (`SAGAT_RUNNER_POLL_MS`), asks the control plane which script activities have a step ready, advertises them in **one worker session per namespace** (named `<runner name>/<namespace slug>`; at most 256 activities; registered again with the new activities *and* the ones it had when something new becomes ready, and every 30 minutes) and runs what it is leased up to `SAGAT_RUNNER_MAX_CONCURRENT` (the room is taken when a step is leased, so a runner never holds a lease it has no room to run). A build that failed because the sandbox was unavailable waits 15 s times the attempts made before it is offered again; the completion or failure of a step is told to the engine up to three times (same idempotency key) if the engine does not answer.

**Quotas** (per namespace, `PUT /v1/namespaces/{ns}/quotas/{resource}`): `scripts` (500) and `script_jobs` (8 builds and test runs in progress). A `429 QUOTA_EXCEEDED` on publish or on a test run means the namespace has 8 in progress: a runner is down or slow. Fixed bounds that are not quotas: **500 versions per script** (they are never deleted, so a script that has them all needs a new name), **100 finished test runs kept per script** (the oldest go as new ones come, whatever the retention), and **100 different refusals audited per script** (`script.violation`). Tenant content/log byte quotas and namespace script retention ceilings are defined in [the governance runbook](security-governance.md#durable-byte-rate-and-retention-quotas-adr-0027). Full log capacity truncates diagnostics with an explicit flag; full content capacity turns new artifact/result completion into `STORAGE_QUOTA_EXCEEDED`. The original job fence still controls completion.

**Retention.** Execution records and test runs are kept for the script's `retentionDays` (1–365, default 14) after they finish and purged by the scheduler's housekeeping. Artifacts and versions are kept for as long as the script exists (a script with a version cannot be deleted).

**Metrics.** On the runner's admin listener (`SAGAT_ADMIN_ADDR`, `/metrics`): `script_builds_total{outcome}`, `script_build_seconds{language}`, `script_start_seconds{language,temperature}` (cold is the first run of a language since the process began, warm the rest), `script_run_seconds{language}`, `script_memory_peak_bytes{language}`, `script_runs_total{language,outcome}` (`outcome` is `succeeded` or the `SCRIPT_*` code), `script_denied_total{kind}` (`fetch`, `secret` or `limit`: asked for more than a hundred things in one run), `script_records_lost_total` (an execution record that could not be kept after three tries; a script that tries to forge what is recorded gets its entries cut to 200 characters and 32 per run, so this should be zero). On the control plane: `script_builds_total{outcome=cached|completed}`, `script_executions_total{status}`, `script_bundles_refused_total` (a runner reported a build that does not describe its version: investigate the runner), plus the existing request and quota metrics. Nothing carries a tenant, a script name, a digest or a secret as a label.

**Audit** (`audit_records`): `script.created`, `script.changed`, `script.deleted`, `script.published`, `script.built` (the runner is the actor), `script.tested`, and **`script.violation`**: what a script asked for and was refused (`fetch <scheme>://<host>` or `secret <name>`; never a path, a query or a value), once per actor, resource and reason however often it asks. A rise in violations from one script is a script that is probing; the execution record (`GET /v1/namespaces/{ns}/script-executions?digest=…`) has the log.

## 5. Failure codes

| `failure` | Meaning | Retried by the engine? |
|---|---|---|
| `SCRIPT_ERROR` | The script raised an error or exited non-zero. The detail is in its execution record, not in the step's message | yes (the node's policy) |
| `SCRIPT_TIMEOUT` | Still running when the policy's time ran out; the container was killed | yes |
| `SCRIPT_OUT_OF_MEMORY` | The kernel killed it at the memory limit | no |
| `SCRIPT_OUTPUT_LIMIT` | A result over 240 KiB, or a flood of output | no |
| `SCRIPT_DENIED` | It did not catch a refusal (a request or a secret it may not have) | no |
| `SCRIPT_SCHEMA_VIOLATION` | The input or the result does not match the schema; the message names the rule and the path, never the value | no |
| `SCRIPT_NO_RESULT` | It ended without a result | no |
| `SCRIPT_SANDBOX_UNAVAILABLE` | The platform could not run it (engine down, image missing, artifact could not be fetched, no runner took a test run) | yes |
| `SCRIPT_UNTRUSTED_ARTIFACT` | The artifact does not match its digest or its signature does not verify; **nothing ran**. Treat as a security event | no |
| `SCRIPT_BUILD_REJECTED` | (Test runs) the source does not build | — |

## 6. Troubleshooting

| Symptom | Likely cause | What to do |
|---|---|---|
| Script routes answer `404` | The control plane has no `SAGAT_SCRIPT_SIGNING_KEY` | Make one with `control-plane script-key` and restart |
| Versions stay `BUILDING`; test runs `QUEUED` then `SCRIPT_SANDBOX_UNAVAILABLE` | No runner for the tenant, or none has the language's image (`no toolchain here` in its log) | Start a runner with a token of that tenant; `docker pull` the images |
| Runner log `no language can be built here` at start | The container engine is not reachable (`DOCKER_HOST`, socket permissions) | Fix access; the process exits rather than serve nothing |
| `SCRIPT_UNTRUSTED_ARTIFACT` on a step | The row changed after it was signed, or the runner trusts another key than the one that signed | Compare `keyId` with `SAGAT_RUNNER_TRUSTED_KEYS`; if rows were edited by hand, find out who |
| Steps of `script.*` activities never leave READY | The runner is not bound to `script.*` in that namespace (`worker.denied` in the audit), or the namespace is missing from `SAGAT_RUNNER_NAMESPACES` | Bind it; add `slug=id` |
| `PUT` of a script: `422 ABOVE_CEILING` | The request asks for more than `SAGAT_SCRIPT_CEILING` | Ask for less, or raise the ceiling on purpose |
| `422 UNKNOWN_SCRIPT` publishing a workflow | The digest is not a ready artifact of this tenant (typo, build failed, another tenant's) | Read the version: `status`, `failure`, `artifactDigest` |
| C# version `FAILED` with `lockfile:` | The standard `packages.lock.json` is floating, incomplete, has another target, or names anything outside the immutable catalog | Generate an exact `net10.0` lock; the current catalog admits only Newtonsoft.Json 13.0.4 with its recorded content hash |
| TypeScript/Python version `FAILED` with `lockfile:` | The lockfile pins a package; these images remain framework-only | Remove the dependencies or provide them through a separately reviewed future image catalog |
| The runner's log shows `429` (rate limited) from the control plane | The runner is one identity and its calls (claims, heartbeats, artifacts, records: about four per script step, a handful per second when idle) count against the per-subject budget of the API (`SAGAT_SUBJECT_RATE_LIMIT_RPS`, 20 by default) | Raise `SAGAT_SUBJECT_RATE_LIMIT_RPS` and `_BURST` on the control plane (the worker protocol has its own, larger, budget); a runner is not a person |
| Container count grows on the runner | A runner died mid-run | The sweeper removes labelled containers after an hour; `docker rm -f` earlier if you must |
| A sandbox container shows `Up` and `docker kill` / `docker rm -f` on it hang | The container engine itself is stuck on that container (seen on Docker Desktop after a supervisor that stopped reading a container's output; the runner no longer does that). Every call the runner makes to the engine is given up after 20 s, so a run costs at most that, but the container stays | Restart the engine; the processes of the container are already gone (Gap 119) |
| `422 BUNDLE_MISMATCH` on `…/builds/{id}/complete` (runner log: `a runner reported a bundle the version does not describe`) | The runner built under another policy than it was handed (the platform's ceiling changed between the claim and the report) or is an incompatible release | The build is claimed again after its lease; if it repeats, compare the runner's release with the control plane's |
| Steps fail `SCRIPT_SANDBOX_UNAVAILABLE` for a while | The runner could not reach the control plane (artifact, egress policy, secrets) or its own token was refused: such a step is tried again by the engine, not failed for good | Look at the runner's log (`an artifact could not be fetched`, `the egress policy could not be read`); fix the token or the network |

## 7. Not covered (read before relying on this)

- **Go and Java** use isolated native builders and signed artifact v3 (Architecture decision 0024). Build `runners/{go,java}/Dockerfile.{builder,runtime}` before starting the runner. Go requires `SAGAT_RUNNER_GO_TARGET=linux-arm64` or `linux-amd64`; omit the variable to disable Go. Every runner eligible for the same tenant/namespace Go queue must use the same target: claims are still language-only. A signed target mismatch is refused. `SAGAT_RUNNER_GO_REQUIRED=true` makes a failed native compile-and-execute startup probe fatal; otherwise Go is omitted and other available languages continue. Never enable a target before its native CI proof. Java requires Java 17 class artifacts, with no JAR or dependency installation.
- **Native CI:** `.github/workflows/ci.yml` builds and probes on `ubuntu-24.04` and `ubuntu-24.04-arm`, independently, without emulation. These are native [GitHub-hosted runner labels](https://docs.github.com/en/actions/reference/runners/github-hosted-runners). Local ARM64 evidence does not substitute for the AMD64 job.
- **Go/Java images:** override `SAGAT_RUNNER_IMAGE_GO_BUILD`, `SAGAT_RUNNER_IMAGE_GO_RUNTIME`, `SAGAT_RUNNER_IMAGE_JAVA_BUILD` and `SAGAT_RUNNER_IMAGE_JAVA_RUNTIME`. Defaults are `sagat/go-builder:1.25.3`, `sagat/go-runtime:1.25.3`, `sagat/java-builder:17.0.16` and `sagat/java-runtime:17.0.16`. Pin exact image digests in deployment.
- **Dependencies.** C# has a closed managed catalog, currently Newtonsoft.Json 13.0.4 only. Its immutable image verifies the package archive and DLL, runs NuGet audit when the image is built and customer builds make no registry request. Adding a package requires a reviewed image change; future vulnerability disclosures still require rebuilding the catalog. TypeScript and Python remain framework-only (G97, Architecture decision 0021).
- **A stolen runner token** can get arbitrary code signed *for its own tenant*: the control plane checks that a reported build says what its version says (language, policy, schemas) but cannot compare the built code with the source, whose types were stripped (Gap 118).
- **Logs.** The redacted log and error of a production run are readable with `script:read` (Viewer, Operator, Developer) for as long as the script's retention: an operator needs them to find out why a run failed, and the engine's step message does not repeat them. A secret is searched for in them by value if it was handed to the run (six characters or more), and credentials by shape; a script that encodes what it knows is not caught (Decision 111).
- **A hardened runtime** is the deployment's job (G98). **Multi-tenant runners**, **client-credentials auth for the runner**, **key rotation**, **namespace discovery** and **object storage for artifacts** are open (G99–Gap 102, Gap 109).
- **Studio** (the Monaco editor, the test panel) is feature 007; this delivers the API it will use.
- **Exactly-once.** A script step runs at least once; a lease lost mid-run runs it again elsewhere. A script that makes an external effect must put `octopus.idempotencyKey` (Python: `octopus.idempotency_key`) in the request: it is the same on every attempt of the step.
