# Install the runtime chart

This chart installs the Sagat control plane, Studio and execution engine. PostgreSQL, the identity provider,
ingress, certificates and Secrets remain operator-owned. The standard profile has two replicas of each platform
process and keeps NATS, Redis, KEDA, Prometheus custom resources and in-chart workers out of the installation.

Use release name `sagat` in namespace `sagat-system`. The labels in
[`examples/standard.yaml`](examples/standard.yaml) assume that name and namespace.

## Supply the referenced objects

Create the `sagat-system` namespace, then provision these Secrets in it through the cluster's secret manager before
either Helm release. Do not put their values in a values file or command line.

| Secret | Required keys | Use |
|---|---|---|
| `sagat-owner-db` | `DATABASE_URL` | Schema owner used only by the migration Job |
| `sagat-runtime-db` | `DATABASE_URL` | Least-privilege `sagat_app` used by the runtime |
| `sagat-postgres-ca` | `ca.crt` | Public certificate of the PostgreSQL trust anchor |
| `sagat-handover` | `DATABASE_URL`, `SAGAT_HANDOVER_PASSWORD` | Separate `sagat_handover` role used only by schedule handover |
| `sagat-secret-ring` | `SAGAT_SECRETS_KEYS` | Shared encrypted-secret key ring |
| `sagat-api-tls` | `tls.crt`, `tls.key` | Control-plane server certificate |
| `sagat-api-client-ca` | `ca.crt` | Trust anchor for API client certificates |
| `sagat-api-healthcheck-ca` | `ca.crt` | Trust anchor used by the control-plane health check |
| `sagat-engine-tls` | `tls.crt`, `tls.key` | Execution-engine worker API certificate |

The API ingress needs a client certificate trusted by `sagat-api-client-ca` and must trust `sagat-api-tls`. SDK
workers need a client that trusts `sagat-engine-tls`. Update every NetworkPolicy selector in the standard profile
to match DNS, PostgreSQL, ingress, monitoring and worker pods before installation. Replace the
documentation IP in `networkPolicy.egress.oidc.to` with the approved addresses of the identity provider.
Set `oidc.issuer`, `oidc.audience` and `oidc.jwksUri` to the real provider. The JWKS endpoint
needs an HTTPS certificate trusted by the application image. This profile assumes a publicly trusted
issuer. It does not add a private OIDC root.

Use `sslmode=verify-full&sslrootcert=/etc/sagat/postgres-ca/ca.crt` in the owner, runtime and
handover database URLs. Both charts mount only the public `ca.crt` key from `database.caSecret`.
Use the database hostname on the server certificate.

## Install schema first

The schema runs in a separate Helm release. Install it first and wait for its Job to complete. Its image registry,
control-plane repository and SHA-256 digest must match the runtime release. The
migration release receives the owner credential, while the runtime release never does. See
[`../helm-migrate/README.md`](../helm-migrate/README.md) for the migration chart's failure and recovery procedure.

Copy both examples to private files and adapt the values first. The sample digests are placeholders.
Use the same verified control-plane digest in both commands. Supply the matching execution-engine
digest from the same build. The standard profile rejects missing or malformed digests.

```bash
helm install sagat-schema infra/helm-migrate \
  --namespace sagat-system \
  -f /secure/path/schema.yaml \
  --set-string image.controlPlaneDigest="${CONTROL_PLANE_DIGEST:?}" \
  --wait \
  --wait-for-jobs \
  --timeout 35m
```

Do not install or upgrade the runtime when this command fails. Inspect the `sagat-schema-migrate` Job and follow the
failure and recovery procedure in [`../helm-migrate/README.md`](../helm-migrate/README.md). Do not retry the Job
blindly: first determine whether it committed a migration and use the documented recovery path. The migration chart
is the only release that receives the schema-owner URL.

## Install the runtime

Install the runtime after the migration succeeds.

```bash
helm upgrade --install sagat infra/helm \
  --namespace sagat-system \
  -f /secure/path/sagat-values.yaml \
  --set-string image.controlPlaneDigest="${CONTROL_PLANE_DIGEST:?}" \
  --set-string image.executionEngineDigest="${ENGINE_DIGEST:?}" \
  --wait
```

Helm's `--wait` returns when the Deployments are ready. It does not wait for the ordinary handover Job.
Run `helm get notes sagat -n sagat-system` and use the printed `kubectl wait` command for this revision.
The default handover can take two hours. On failure, inspect the Job logs and follow the
[schedule runbook](../../docs/runbooks/schedules.md) before permitting new schedule operations.

The release is ready when both Deployments are available, the control plane answers `/v1/ready`, the engine answers
`/readyz`, and the schedule handover Job completes. The Job uses `sagat-handover`, retires that role's login after the
audited handover, and cannot use the schema-owner or runtime credential.

If rendering fails, keep the refusal. Supply the missing explicit peer, certificate or Secret reference and render
again. Disabling NetworkPolicy, adding a global CIDR, embedding credentials in values, or enabling plaintext secret
transport changes the security boundary and is outside this profile.
