# Migrate PostgreSQL before installing Sagat

Install this chart as a separate release in a maintenance window. It creates one Job running
`control-plane migrate`, a dedicated ServiceAccount without an API token and a NetworkPolicy.
It runs pending migrations against the PostgreSQL database you supply. The
[application chart](../helm/README.md) deploys the API, Studio and execution engines after this step.

## Prepare the installation

Use Kubernetes 1.27 or later with a CNI that enforces NetworkPolicy. Limit permission to create
workloads in the namespace to trusted operators. A principal able to create pods can mount Secrets.
Check other policies selecting this Job because Kubernetes adds their allowed traffic together.

1. For an upgrade, follow the [maintenance procedure](../../docs/runbooks/scaling.md#upgrade).
   Verify a backup and stop admissions and writers before changing the schema.
2. Create the database and runtime role `sagat_app` before the first migration so grants apply.
   In the chosen namespace, provision a Secret named `sagat-owner-db` with the schema owner's
   `DATABASE_URL`. Require TLS with `sslmode=verify-full` and a trusted server certificate.
   Keep credentials out of values files, command lines and Helm history.
3. For automatic handover, provide the separate `sagat-handover` Secret described in the
   [schedule runbook](../../docs/runbooks/schedules.md). The migration Job reads only its
   `SAGAT_HANDOVER_PASSWORD`. The later handover Job uses that key and the password-free URL
   of the handover role. Set `handover.minLive` to the intended engine floor. For manual handover,
   omit both handover values and disable automatic handover in the application release.
4. Copy [examples/standard.yaml](examples/standard.yaml) to a private configuration file.
   Replace the illustrative digest with the verified control-plane SHA-256 digest. Use the same
   registry, repository and digest in both releases. The Job refuses a tag without a digest.
   The standard profile reads only `ca.crt` from `sagat-postgres-ca`. Include
   `sslrootcert=/etc/sagat/postgres-ca/ca.crt` in the PostgreSQL URL for that certificate.
   Change the DNS and PostgreSQL namespace and pod labels to match the cluster. This profile
   selects in-cluster pods. Verify that DNS uses port 53 and set the PostgreSQL port as needed.
   For managed PostgreSQL, replace `networkPolicy.egress.postgres.to` in both charts with the
   provider's approved CIDRs, for example `[{ipBlock: {cidr: 192.0.2.9/32}}]`. Use real
   addresses and keep TLS verification enabled. This chart requires a namespace and pod label
   pair or an explicit non-global IP block for every peer.
   Set `image.pullSecrets` to a list of objects with a `name` for a private registry.

## Run once and check the result

Use the intended cluster context. The namespace and Secrets must exist before the Job starts.
Use the chart directory or its packaged archive as the chart argument.

```sh
kubectl config current-context
helm lint infra/helm-migrate --strict -f /secure/path/schema.yaml
helm template sagat-schema infra/helm-migrate -n sagat-system -f /secure/path/schema.yaml \
  | kubectl apply --dry-run=server -n sagat-system -f -
helm install sagat-schema infra/helm-migrate -n sagat-system -f /secure/path/schema.yaml \
  --wait --wait-for-jobs --timeout 35m
kubectl -n sagat-system get job sagat-schema-migrate
```

Proceed only when the Job reports one successful completion. A timeout in Helm can leave the
Job running. If it fails, stop the rollout, inspect the Job events and restricted logs, and
check the recorded migration state. Automatic retries are disabled. Fix the cause before
creating another release. The default active deadline is 1,800 seconds. Adjust
`deadlineSeconds` and the longer Helm timeout to the rehearsed migration time.

After retaining the evidence, remove the completed release and withdraw access to the owner
Secret. Keep the handover Secret until the application completes handover.

```sh
helm uninstall sagat-schema -n sagat-system
```

Uninstalling removes the Job and its Kubernetes resources. The schema remains in PostgreSQL.
For the next maintenance window, use a fresh install. An in-place upgrade is refused to avoid
mistaking a previous Job's success for a new migration. Never run a schema downgrade during
Helm rollback. Check the [instance registry](../../docs/runbooks/instance-registry.md) before
rolling an application back to an older binary.
