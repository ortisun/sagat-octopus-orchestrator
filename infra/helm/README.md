# Install the runtime chart

This chart installs the Sagat control plane, Studio and execution engine. PostgreSQL, the identity provider,
ingress, certificates and Secrets remain operator-owned. The standard profile has two replicas of each platform
process and keeps NATS, Redis, KEDA, Prometheus custom resources and in-chart workers out of the installation.

Use release name `sagat` in namespace `sagat-system`. The labels in
[`examples/standard.yaml`](examples/standard.yaml) assume that name and namespace.

## Supply the referenced objects

Create the `sagat-system` namespace, then provision these Secrets in it through the cluster's secret manager before
either Helm release. Do not put their values in a values file or command line.

| Secret | Required keys | Database authority |
|---|---|---|
| `sagat-owner-db` | `DATABASE_URL` | Schema owner used only by the migration Job |
| `sagat-runtime-db` | `DATABASE_URL` | Least-privilege `sagat_app` used by the runtime |
| `sagat-handover` | `DATABASE_URL`, `SAGAT_HANDOVER_PASSWORD` | Separate `sagat_handover` role used only by schedule handover |
| `sagat-secret-ring` | `SAGAT_SECRETS_KEYS` | Shared encrypted-secret key ring |
| `sagat-api-tls` | `tls.crt`, `tls.key` | Control-plane server certificate |
| `sagat-api-client-ca` | `ca.crt` | Trust anchor for API client certificates |
| `sagat-api-healthcheck-ca` | `ca.crt` | Trust anchor used by the control-plane health check |
| `sagat-engine-tls` | `tls.crt`, `tls.key` | Execution-engine worker API certificate |

The API ingress needs a client certificate trusted by `sagat-api-client-ca` and must trust `sagat-api-tls`. SDK
workers need a client that trusts `sagat-engine-tls`. Update every NetworkPolicy selector in the standard profile
to match the actual DNS, PostgreSQL, identity, ingress, monitoring and worker pods before installation.

## Install schema first

The schema runs in a separate Helm release. Install it first and wait for its Job to complete. Its image registry,
control-plane repository and tag must be the same immutable image coordinates used by the runtime release. The
migration release receives the owner credential, while the runtime release never does. See
[`../helm-migrate/README.md`](../helm-migrate/README.md) for the migration chart's failure and recovery procedure.

```bash
helm install sagat-schema infra/helm-migrate \
  --namespace sagat-system \
  -f infra/helm-migrate/examples/standard.yaml \
  --set-string image.registry=registry.example.com/team/ \
  --set-string image.controlPlane=sagat-octopus-orchestrator/control-plane \
  --set-string image.tag=build-123 \
  --set-string database.existingSecret=sagat-owner-db \
  --set-string handover.passwordSecret=sagat-handover \
  --set handover.minLive=2 \
  --wait \
  --wait-for-jobs \
  --timeout 35m
```

Do not install or upgrade the runtime when this command fails. Inspect the `sagat-schema-migrate` Job and follow the
failure and recovery procedure in [`../helm-migrate/README.md`](../helm-migrate/README.md). Do not retry the Job
blindly: first determine whether it committed a migration and use the documented recovery path. The migration chart
is the only release that receives the schema-owner URL.

## Install the runtime

Keep the pinned registry and tag in `examples/standard.yaml` equal to the schema command, then install the runtime as
its own release.

```bash
helm upgrade --install sagat infra/helm \
  --namespace sagat-system \
  -f infra/helm/examples/standard.yaml \
  --wait
```

The release is ready when both Deployments are available, the control plane answers `/v1/ready`, the engine answers
`/readyz`, and the schedule handover Job completes. The Job uses `sagat-handover`, retires that role's login after the
audited handover, and cannot use the schema-owner or runtime credential.

If rendering fails, keep the refusal. Supply the missing explicit peer, certificate or Secret reference and render
again. Disabling NetworkPolicy, adding a global CIDR, embedding credentials in values, or enabling plaintext secret
transport changes the security boundary and is outside this profile.
