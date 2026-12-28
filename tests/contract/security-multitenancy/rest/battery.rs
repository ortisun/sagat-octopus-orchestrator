//! The cross-tenant battery (SC-009-001, US01): every implemented operation, attacked with a valid
//! token of *another tenant* that holds the administrator role there, against the resources of the
//! victim.
//!
//! Three things must hold for each operation:
//!
//! 1. A resource the attacker addresses (in the path or in the body) answers `404`, with exactly
//!    the body a resource that does not exist would get: its existence is not discoverable.
//! 2. Operations that need no foreign identifier (a listing, an operation on the attacker's own
//!    tenant) never show the victim's identifiers.
//! 3. After the whole battery, the victim's data is byte-for-byte what it was.
//!
//! The battery is driven by the OpenAPI document: an implemented operation without an entry fails
//! the test, so a new endpoint cannot ship without being attacked.

use std::collections::{BTreeMap, BTreeSet};

use reqwest::Method;
use sagat_domain::identity::{Membership, Role};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::support::api::{Options, TestApi, start_with};
use crate::support::contract::OpenApi;
use crate::support::{now, subject};

/// What the attacker sends for one operation: a body that is valid, so that validation cannot be
/// what refuses it.
fn body_of(operation: &str) -> Option<Value> {
    Some(match operation {
        "createWorkspace" => json!({"slug": "attacker-ws"}),
        "createNamespace" => json!({"slug": "attacker-ns", "environment": "dev"}),
        "createWorkflowDraft" => json!({"name": "attacker-flow", "ir": flow("attacker-flow")}),
        "updateWorkflowDraft" => json!({"draftRevision": 1, "ir": flow("victim-flow")}),
        "publishWorkflow" => json!({"draftRevision": 1}),
        // Feature 007: a dry run of the victim's draft with a document of the attacker's.
        "validateWorkflowDraft" => json!({"ir": flow("attacker-flow")}),
        "startRun" => json!({"workflowId": "{workflowId}", "input": {}}),
        // Feature 018: the attacker signals-or-starts under the victim's workflow.
        "signalWithStart" => json!({
            "workflowId": "{workflowId}", "businessId": "battery-probe", "input": {},
            "signal": {"name": "battery.probe", "payload": {}}
        }),
        // Feature 018: the attacker asks for the values of the input of the victim's schedule.
        "discloseScheduleInput" => json!({}),
        "updateWithStart" => json!({
            "workflowId": "{workflowId}", "businessId": "battery-probe", "input": {},
            "update": {"name": "battery.probe", "updateKey": "battery-probe-0001", "args": {}}
        }),
        "operateRun" => json!({"action": "CANCEL", "reason": "cross-tenant battery probe"}),
        // Feature 018: the attacker asks what a reset of the victim's run would do, and resets it.
        "previewReset" => json!({"sequence": 1}),
        "resetRun" => json!({
            "sequence": 1, "reason": "cross-tenant battery probe", "acknowledgeReexecution": true
        }),
        "inspectRunPayload" | "discloseRunPayload" => json!({"source": "input"}),
        "signalRun" => json!({"paid": true}),
        // Feature 014: a chain is addressed by its id; the head the attacker claims to have seen
        // is made up, so the only thing that can refuse the call is that the chain is not theirs.
        "queryRun" => json!({"args": {}}),
        "updateRunState" => json!({"updateKey": "battery-probe-0001", "args": {}}),
        "decideWorkflowApproval" => {
            json!({"decisionKey": "battery-probe-0001", "decision": "APPROVE"})
        }
        "queryExecutionChain" => json!({"args": {}}),
        "updateExecutionChain" => json!({"updateKey": "battery-probe-0001", "args": {}}),
        "signalExecutionChain" => json!({
            "expectedRunId": "01900000-0000-7000-8000-000000000000", "payload": {"paid": true}
        }),
        "cancelExecutionChain" => json!({
            "expectedRunId": "01900000-0000-7000-8000-000000000000",
            "reason": "cross-tenant battery probe"
        }),
        "setTenantQuota" | "setNamespaceQuota" | "setActivityQuota" => json!({"limit": 1}),
        "bindWorker" => json!({"activities": ["*"], "pools": ["attacker-pool"]}),
        "setSecretPools" => json!({"pools": ["attacker-pool"]}),
        "putDatabaseConnection" => {
            json!({"requestId":Uuid::now_v7().to_string(),"expectedRevision":0,"status":"PAUSED","config":{"driver":"postgresql","host":"db.example.com","port":5432,"database":"orders","tls":{"mode":"verify-full"},"secretName":"stripe-key"}})
        }
        "deleteDatabaseConnection" => {
            json!({"requestId":Uuid::now_v7().to_string(),"expectedRevision":1})
        }
        "probeDatabaseConnection" => json!({}),
        "startDatabaseExecution" => json!({
            "mode": "step", "input": {},
            "definition": {
                "apiVersion": "sagat-octopus-orchestrator.io/v1", "kind": "Workflow",
                "metadata": {"name": "attacker-query"}, "entrypoint": "a",
                "nodes": [{"id": "a", "type": "database", "connectionRef": {"name": "orders-db"},
                    "operation": "query", "statement": "SELECT 1"}]
            }
        }),
        "putSecret" => json!({"value": "attacker-supplied-value-0001"}),
        "migrateSecretToOpenBao" => {
            json!({"requestId": Uuid::now_v7().to_string(), "expectedVersion": 1})
        }
        "setEgressPolicy" => json!({"rules": ["attacker.example.net"]}),
        // Feature 004: what an attacker would send to take over the victim's event plumbing.
        "publishEvent" => json!({"type": "order.created", "data": {"attacker": true}}),
        "createEventEndpoint" => json!({"slug": "attacker-endpoint", "secretName": "stripe-key"}),
        "updateEventEndpoint" => json!({"secretName": "stripe-key"}),
        "createWebhookSubscription" => json!({
            "name": "attacker-hook", "url": "https://attacker.example.net/in",
            "secretName": "stripe-key", "events": ["run.finished"]
        }),
        "updateWebhookSubscription" => json!({
            "url": "https://attacker.example.net/in", "secretName": "stripe-key",
            "events": ["run.finished"]
        }),
        "redriveWebhookDeliveries" | "redriveBrokerDeliveries" => json!({}),
        "createBrokerSubscription" => json!({
            "name": "attacker-broker", "kind": "NATS",
            "settings": {"servers": ["tls://attacker.example.net:4222"], "subject": "events"},
            "events": ["run.finished"]
        }),
        "updateBrokerSubscription" => json!({
            "kind": "NATS", "settings": {"servers": ["tls://attacker.example.net:4222"], "subject": "events"},
            "events": ["run.finished"]
        }),
        "createConnector" => json!({
            "slug": "attacker-connector", "kind": "KAFKA",
            "settings": {"servers": ["attacker.example.net:9092"], "topic": "orders", "startFrom": "earliest"}
        }),
        "updateConnector" => json!({
            "kind": "KAFKA",
            "settings": {"servers": ["attacker.example.net:9092"], "topic": "orders", "startFrom": "earliest"}
        }),
        "receiveSignedWebhook" => json!({"attacker": true}),
        // Feature 005: what an attacker would send to write, try, build or report on the victim's
        // scripts. (The body is read before the handler looks at the path, so an operation that
        // takes one needs a valid one for the answer to be the 404 it is meant to be.)
        "createScript" => {
            json!({"name": "attacker-script", "language": "typescript", "source": "export default () => 1"})
        }
        "updateScript" => json!({"revision": 1, "source": "export default () => 'attacker'"}),
        "createScriptTestRun" => json!({"input": {"attacker": true}}),
        "claimScriptBuild" => json!({"toolchains": {"typescript": "node@sha256:aa;shim=1"}}),
        "claimScriptTestRun" => json!({"languages": ["typescript"]}),
        "heartbeatScriptBuild" | "heartbeatScriptTestRun" => json!({"leaseToken": "0".repeat(64)}),
        "completeScriptBuild" => {
            json!({"leaseToken": "0".repeat(64), "outcome": "failed", "kind": "rejected", "message": "attacker"})
        }
        "completeScriptTestRun" => {
            json!({"leaseToken": "0".repeat(64), "result": {"attacker": true}})
        }
        "recordScriptExecution" => {
            json!({"namespaceId": "{namespaceId}", "digest": format!("sha256:{}", "ab".repeat(32)), "status": "FAILED", "denied": ["attacker"]})
        }
        "recordScriptRunnerIncident" => json!({
            "target": {
                "kind": "production", "namespaceId": "{namespaceId}",
                "runId": "{runId}", "stepId": Uuid::now_v7().to_string(),
                "attempt": 1, "generation": 1, "leaseToken": "0".repeat(64)
            },
            "category": "NOT_ALLOWLISTED"
        }),
        // Feature 011: an administrator of another tenant changing what the victim publishes.
        "setPublicationPolicy" => {
            json!({"requiredApprovals": 0, "reason": "cross-tenant battery probe"})
        }
        "openPublicationRequest" => json!({"draftRevision": 1}),
        "approvePublicationRequest" | "rejectPublicationRequest" => {
            json!({"reason": "cross-tenant battery probe"})
        }
        "activateWorkflowVersion" => {
            json!({"version": 1, "reason": "cross-tenant battery probe", "acceptBreaking": true})
        }
        "promoteWorkflowVersion" => {
            json!({"namespaceId": "{namespaceId}", "reason": "cross-tenant battery probe", "acceptBreaking": true})
        }
        // Feature 018: an administrator of another tenant writing or pausing the victim's schedules.
        "createSchedule" => json!({
            "name": "attacker-schedule", "spec": {"intervals": [{"everyMs": 3_600_000}]},
            "action": {"workflowId": "{workflowId}", "input": {"attacker": true}}
        }),
        "updateSchedule" => json!({
            "name": "victim-schedule", "spec": {"intervals": [{"everyMs": 3_600_000}]},
            "action": {"workflowId": "{workflowId}", "input": {"attacker": true}},
            "expectedRevision": 1
        }),
        "pauseSchedule" | "resumeSchedule" => json!({"note": "cross-tenant battery probe"}),
        "triggerSchedule" => json!({"overlap": "ALLOW_ALL"}),
        "createScheduleBackfill" => {
            json!({"start": "2026-10-01T00:00:00Z", "end": "2026-10-02T00:00:00Z"})
        }
        // Feature 018: an administrator of another tenant batching, previewing or cancelling over
        // the victim's runs.
        "createBatchOperation" => json!({
            "selector": {"filter": {}}, "action": "CANCEL",
            "reason": "cross-tenant battery probe"
        }),
        "previewBatchOperation" => json!({"selector": {"filter": {}}}),
        "cancelBatchOperation" => json!({"reason": "cross-tenant battery probe"}),
        // Feature 008: an administrator of another tenant draining the victim's worker.
        "drainWorker" | "undrainWorker" => {
            json!({"reason": "cross-tenant battery probe"})
        }
        _ => return None,
    })
}

fn flow(name: &str) -> Value {
    json!({
        "apiVersion": "sagat-octopus-orchestrator.io/v1", "kind": "Workflow",
        "metadata": {"name": name}, "entrypoint": "a",
        "nodes": [{"id": "a", "type": "activity", "activity": "act.a"}]
    })
}

/// What an error looks like once the parts that legitimately differ are dropped.
fn shape(body: &Value) -> Value {
    json!({
        "code": body["code"], "message": body["message"], "retryable": body["retryable"],
        "details": body["details"],
    })
}

struct Victim {
    ids: BTreeMap<&'static str, String>,
}

impl Victim {
    /// `template` with each path parameter replaced: by the victim's real value, or (for the
    /// baseline) by one that exists nowhere.
    fn fill(&self, template: &str, real: bool) -> String {
        let mut path = template.to_owned();
        for (name, value) in &self.ids {
            let placeholder = format!("{{{name}}}");
            if path.contains(&placeholder) {
                let replacement = if real || !is_resource_id(name) {
                    value.clone()
                } else {
                    Uuid::now_v7().to_string()
                };
                path = path.replace(&placeholder, &replacement);
            }
        }
        path
    }
}

/// The parameters that name a resource of a tenant (the others are names and enumerations).
fn is_resource_id(name: &str) -> bool {
    matches!(
        name,
        "workspaceId"
            | "namespaceId"
            | "workflowId"
            | "runId"
            | "scheduleId"
            | "businessId"
            | "batchId"
            | "resetId"
            | "scriptId"
            | "executionId"
            | "requestId"
    )
}

async fn send(
    api: &TestApi,
    method: &str,
    path: &str,
    who: (&str, &str),
    body: Option<&Value>,
) -> (u16, Value) {
    let mut request = api
        .as_user(
            Method::from_bytes(method.as_bytes()).expect("method"),
            path,
            who.0,
            who.1,
        )
        .header("x-octopus-namespace", "payments")
        .header("idempotency-key", format!("key-{}", Uuid::now_v7()));
    if let Some(body) = body {
        request = request.json(body);
    }
    let response = request.send().await.expect("send");
    let status = response.status().as_u16();
    let text = response.text().await.expect("body");
    (status, serde_json::from_str(&text).unwrap_or(Value::Null))
}

/// Everything the victim can read about its own data, to compare before and after.
async fn snapshot(api: &TestApi, victim: &Victim) -> Value {
    let ns = &victim.ids["namespaceId"];
    let wf = &victim.ids["workflowId"];
    let run = &victim.ids["runId"];
    let mut out = BTreeMap::new();
    for path in [
        "/workspaces".to_owned(),
        "/namespaces".to_owned(),
        "/workflows".to_owned(),
        format!("/workflows/{wf}"),
        format!("/workflows/{wf}/versions"),
        "/runs".to_owned(),
        format!("/runs/{run}"),
        format!("/runs/{run}/events"),
        "/quotas".to_owned(),
        format!("/namespaces/{ns}/quotas"),
        format!("/namespaces/{ns}/activity-quotas"),
        format!("/namespaces/{ns}/worker-bindings"),
        format!("/namespaces/{ns}/secrets"),
        format!("/namespaces/{ns}/secrets/stripe-key/access"),
        format!("/namespaces/{ns}/secrets/stripe-key/pools"),
        format!("/namespaces/{ns}/egress-policy"),
        format!("/namespaces/{ns}/scripts"),
        format!("/namespaces/{ns}/schedules"),
        format!("/namespaces/{ns}/batch-operations"),
        format!(
            "/namespaces/{ns}/batch-operations/{}",
            victim.ids["batchId"]
        ),
        format!(
            "/namespaces/{ns}/batch-operations/{}/items",
            victim.ids["batchId"]
        ),
        format!(
            "/namespaces/{ns}/scripts/{}/versions",
            victim.ids["scriptId"]
        ),
        format!(
            "/namespaces/{ns}/scripts/{}/test-runs",
            victim.ids["scriptId"]
        ),
    ] {
        let (status, body) = send(api, "GET", &path, ("alice", "acme"), None).await;
        assert_eq!(status, 200, "{path}: {body}");
        out.insert(path, body);
    }
    json!(out)
}

#[tokio::test]
async fn every_implemented_operation_resists_an_administrator_of_another_tenant() {
    let spec = OpenApi::load();
    let api = start_with(Options {
        blobs: Some(sagat_application::blobs::BlobLimits::default()),
        ..Options::default()
    })
    .await;
    let acme = api.tenant("acme", "alice").await;
    let globex = api.tenant("globex", "bob").await;
    // A third tenant whose `bob` sends every call that globex's `bob` sends with the victim's ids, with ids that exist
    // nowhere: the two trails must be the same (feature 009, D60; gap G041-028).
    let initech = api.tenant("initech", "bob").await;
    api.owner_store
        .insert_membership(&Membership::restore(
            acme,
            subject("dave"),
            Role::Developer,
            now(),
        ))
        .await
        .expect("grant");
    api.owner_store
        .insert_membership(&Membership::restore(
            globex,
            subject("runner-bob"),
            Role::Runner,
            now(),
        ))
        .await
        .expect("grant runner");
    api.owner_store
        .insert_membership(&Membership::restore(
            initech,
            subject("runner-bob"),
            Role::Runner,
            now(),
        ))
        .await
        .expect("grant runner");

    // The victim: a tenant with data of every kind the API can hold.
    let ws = api.create_workspace("alice", "acme", "platform").await;
    let ns = api
        .create_namespace("alice", "acme", &ws, "payments", "dev")
        .await;
    // The attacker has a namespace with the same slug, so the header resolves for it too.
    let globex_ws = api.create_workspace("bob", "globex", "platform").await;
    api.create_namespace("bob", "globex", &globex_ws, "payments", "dev")
        .await;
    let initech_ws = api.create_workspace("bob", "initech", "platform").await;
    api.create_namespace("bob", "initech", &initech_ws, "payments", "dev")
        .await;

    let alice = ("alice", "acme");
    let (status, created) = send(
        &api,
        "POST",
        "/workflows",
        alice,
        Some(&json!({"name": "victim-flow", "ir": flow("victim-flow")})),
    )
    .await;
    assert_eq!(status, 201, "{created}");
    let wf = created["id"].as_str().expect("id").to_owned();
    let (status, published) = send(
        &api,
        "POST",
        &format!("/workflows/{wf}/publish"),
        alice,
        Some(&json!({"draftRevision": 1})),
    )
    .await;
    assert_eq!(status, 201, "{published}");
    let (status, run) = send(
        &api,
        "POST",
        "/runs",
        alice,
        Some(&json!({
            "workflowId": wf, "input": {"victim": true},
            "businessId": "victim-order-4471"
        })),
    )
    .await;
    assert_eq!(status, 202, "{run}");
    let run = run["runId"].as_str().expect("run id").to_owned();
    // A request to publish of the victim's (the namespace asks for no approval: born approved).
    let (status, request) = send(
        &api,
        "POST",
        &format!("/workflows/{wf}/publication-requests"),
        alice,
        Some(&json!({"draftRevision": 1})),
    )
    .await;
    assert_eq!(status, 201, "{request}");
    let request = request["id"].as_str().expect("request id").to_owned();
    for (method, path, body) in [
        (
            "PUT",
            format!("/namespaces/{ns}/secrets/stripe-key"),
            Some(json!({"value": "victim-secret-value-0001"})),
        ),
        (
            "PUT",
            format!("/namespaces/{ns}/secrets/stripe-key/access/dave"),
            None,
        ),
        (
            "PUT",
            format!("/namespaces/{ns}/secrets/stripe-key/pools"),
            Some(json!({"pools": ["victim-pool"]})),
        ),
        (
            "PUT",
            format!("/namespaces/{ns}/worker-bindings/worker-7"),
            Some(json!({"activities": ["payments.*"], "pools": ["victim-pool"]})),
        ),
        (
            "PUT",
            format!("/namespaces/{ns}/egress-policy"),
            Some(json!({"rules": ["partner.example.com"]})),
        ),
        (
            "PUT",
            format!("/namespaces/{ns}/quotas/active_runs"),
            Some(json!({"limit": 77})),
        ),
        (
            "PUT",
            format!("/namespaces/{ns}/activity-quotas/payment.capture"),
            Some(json!({"limit": 3})),
        ),
        (
            "PUT",
            "/quotas/workflows".to_owned(),
            Some(json!({"limit": 88})),
        ),
    ] {
        let (status, body) = send(&api, method, &path, alice, body.as_ref()).await;
        assert!(
            status == 200 || status == 204,
            "{method} {path}: {status} {body}"
        );
    }

    // Scripts of every kind the victim can hold: a draft, a version being built, a test run.
    let (status, script) = send(
        &api,
        "POST",
        &format!("/namespaces/{ns}/scripts"),
        alice,
        Some(&json!({"name": "victim-script", "language": "typescript", "source": "export default () => 'victim-source'"})),
    )
    .await;
    assert_eq!(status, 201, "{script}");
    let script = script["id"].as_str().expect("script id").to_owned();
    let (status, version) = send(
        &api,
        "POST",
        &format!("/namespaces/{ns}/scripts/{script}/versions"),
        alice,
        None,
    )
    .await;
    assert_eq!(status, 202, "{version}");
    let (status, test_run) = send(
        &api,
        "POST",
        &format!("/namespaces/{ns}/scripts/{script}/test-runs"),
        alice,
        Some(&json!({"input": {"victim": true}})),
    )
    .await;
    assert_eq!(status, 202, "{test_run}");
    let test_run = test_run["id"].as_str().expect("test run id").to_owned();

    let (status, schedule) = send(
        &api,
        "POST",
        &format!("/namespaces/{ns}/schedules"),
        alice,
        Some(&json!({
            "name": "victim-schedule", "spec": {"intervals": [{"everyMs": 3_600_000}]},
            "action": {"workflowId": wf, "input": {"victim": true}}
        })),
    )
    .await;
    assert_eq!(status, 201, "{schedule}");
    let schedule = schedule["scheduleId"]
        .as_str()
        .expect("schedule id")
        .to_owned();

    let (status, batch) = send(
        &api,
        "POST",
        &format!("/namespaces/{ns}/batch-operations"),
        alice,
        Some(&json!({
            "selector": {"filter": {}}, "action": "CANCEL", "reason": "the victim's own batch"
        })),
    )
    .await;
    assert_eq!(status, 202, "{batch}");
    let batch = batch["batchId"].as_str().expect("batch id").to_owned();

    // Feature 018: a reset the victim made from a run of their own that ended, so the register has an
    // entry to be asked for.
    let (status, ended) = send(
        &api,
        "POST",
        &format!("/runs/{run}/operations"),
        alice,
        Some(&json!({"action": "CANCEL", "reason": "the victim ends its own run"})),
    )
    .await;
    assert!(status == 200 || status == 202, "{status} {ended}");
    let (status, reset) = send(
        &api,
        "POST",
        &format!("/runs/{run}/resets"),
        alice,
        Some(&json!({
            "sequence": 1, "reason": "the victim resets its own run", "acknowledgeReexecution": true
        })),
    )
    .await;
    assert_eq!(status, 202, "{reset}");
    let reset = reset["resetId"].as_str().expect("reset id").to_owned();

    let victim = Victim {
        ids: BTreeMap::from([
            ("resetId", reset.clone()),
            ("scheduleId", schedule.clone()),
            ("businessId", "victim-order-4471".to_owned()),
            ("batchId", batch.clone()),
            ("backfillId", Uuid::now_v7().to_string()),
            ("scriptId", script.clone()),
            ("testRunId", test_run.clone()),
            ("executionId", Uuid::now_v7().to_string()),
            ("jobId", Uuid::now_v7().to_string()),
            ("digest", format!("sha256:{}", "ab".repeat(32))),
            ("workspaceId", ws.clone()),
            ("namespaceId", ns.clone()),
            ("workflowId", wf.clone()),
            ("runId", run.clone()),
            ("requestId", request.clone()),
            ("versionNumber", "1".to_owned()),
            ("signalName", "payment.confirmed".to_owned()),
            ("resource", "workflows".to_owned()),
            ("activity", "payment.capture".to_owned()),
            ("subject", "worker-7".to_owned()),
            ("secretName", "stripe-key".to_owned()),
            ("connectionName", "orders-db".to_owned()),
            ("nodeId", "a".to_owned()),
        ]),
    };
    let before = snapshot(&api, &victim).await;
    let victim_ids: Vec<&String> =
        vec![&ws, &ns, &wf, &run, &script, &test_run, &request, &schedule];

    // Operations nobody has built yet are listed by name, so they cannot be forgotten later.
    let not_built: BTreeSet<&str> = [
        "publishEvent",
        "receiveSignedWebhook",
        // Feature 035 merged its contract before its routes (`x-planned: '035'`); each leaves this list when its route
        // lands, and the battery then attacks it like any other (so it also needs its `body_of` entry).
        "startCatalogBrowse",
        "getCatalogBrowse",
        // Feature 041 merged its contract before its routes (`x-planned: '041'`, T041-3); each leaves this list in the task
        // that serves it (T041-11, T041-12, T041-30).
        "listRunLogs",
        "listRunLogStreams",
        "streamRunLogs",
        "deleteRunLogs",
        // Feature 025 declares the contracts first. Remove each entry when its route is implemented.
        "listAiProviders",
        "getAiProvider",
        "putAiProvider",
        "deleteAiProvider",
        "probeAiProvider",
        "listMcpServers",
        "getMcpServer",
        "putMcpServer",
        "deleteMcpServer",
        "refreshMcpServerTools",
        "getMcpToolSnapshot",
        "listMcpExposures",
        "getMcpExposure",
        "putMcpExposure",
        "deleteMcpExposure",
        "listMcpTokens",
        "mintMcpToken",
        "revokeMcpToken",
        "getAgentTranscript",
        "getAgentToolCallForApproval",
        "requestAuthoringProposal",
    ]
    .into_iter()
    .collect();
    let bob = ("bob", "globex");
    let mut attacked = BTreeSet::new();
    let mut addressed = 0;

    for (method, template, operation, implemented) in spec.all_operations() {
        if !implemented {
            assert!(
                not_built.contains(operation.as_str()),
                "{operation} is neither implemented nor on the list of operations not built yet"
            );
            continue;
        }
        if matches!(operation.as_str(), "getHealth" | "getReadiness") {
            continue; // probes: no tenant, no data
        }
        let incident = operation == "recordScriptRunnerIncident";
        let names_a_victim_resource = template
            .split('/')
            .filter_map(|part| part.strip_prefix('{').and_then(|p| p.strip_suffix('}')))
            .any(is_resource_id)
            || matches!(
                operation.as_str(),
                "startRun" | "signalWithStart" | "updateWithStart" | "recordScriptRunnerIncident"
            );
        let body = body_of(&operation).map(|b| {
            // A body that names the victim's workflow (startRun) or namespace (a report from a
            // runner) names it by its real id.
            serde_json::from_str(
                &b.to_string()
                    .replace("{workflowId}", &wf)
                    .replace("{namespaceId}", &ns)
                    .replace("{runId}", &run),
            )
            .expect("json")
        });

        // Deleting a schedule names the revision it expects, in the query.
        let query = if operation == "deleteSchedule" {
            "?expectedRevision=1"
        } else {
            ""
        };
        let real = format!("{}{query}", victim.fill(&template, true));
        let attacker = if incident {
            ("runner-bob", "globex")
        } else {
            bob
        };
        let baseline = if incident {
            ("runner-bob", "initech")
        } else {
            ("bob", "initech")
        };
        let (status, answer) = send(&api, &method, &real, attacker, body.as_ref()).await;

        if names_a_victim_resource {
            addressed += 1;
            let absent_status = if incident { 409 } else { 404 };
            assert_eq!(
                status, absent_status,
                "{operation} {method} {template}: {answer}"
            );
            // The same call against ids that exist nowhere gets the same answer.
            let fake = format!("{}{query}", victim.fill(&template, false));
            let fake_body = body.as_ref().map(|b| {
                serde_json::from_str(
                    &b.to_string()
                        .replace(wf.as_str(), &Uuid::now_v7().to_string())
                        .replace(ns.as_str(), &Uuid::now_v7().to_string())
                        .replace(run.as_str(), &Uuid::now_v7().to_string()),
                )
                .expect("json")
            });
            let (fake_status, fake_answer) =
                send(&api, &method, &fake, baseline, fake_body.as_ref()).await;
            assert_eq!(fake_status, absent_status, "{operation} (baseline)");
            assert_eq!(
                shape(&answer),
                shape(&fake_answer),
                "{operation}: a resource of another tenant must look exactly like a missing one"
            );
        } else {
            // Not addressed at a foreign resource: it acts on the attacker's own tenant, or lists
            // it. Whatever it answers, it must not mention the victim.
            assert!(
                status < 500,
                "{operation} {method} {template} failed: {status} {answer}"
            );
            let text = answer.to_string();
            for id in &victim_ids {
                assert!(
                    !text.contains(id.as_str()),
                    "{operation} leaked an identifier of the victim: {text}"
                );
            }
            for needle in [
                "victim-flow",
                "victim-secret-value",
                "partner.example.com",
                "worker-7",
                "victim-pool",
                "victim-script",
                "victim-source",
                "victim-order-4471",
            ] {
                assert!(
                    !text.contains(needle),
                    "{operation} leaked {needle}: {text}"
                );
            }
        }
        attacked.insert(operation);
    }
    assert!(
        addressed >= 25,
        "the battery attacked only {addressed} addressed operations"
    );
    let expected = spec
        .all_operations()
        .iter()
        .filter(|(_, _, id, implemented)| {
            *implemented && !matches!(id.as_str(), "getHealth" | "getReadiness")
        })
        .count();
    assert_eq!(
        attacked.len(),
        expected,
        "every implemented operation was attacked"
    );

    // The victim's data did not move.
    assert_eq!(snapshot(&api, &victim).await, before);

    // What the two callers left in their own tenants' trails about lookups that found nothing is the same: a foreign
    // identifier leaves what a missing one leaves (feature 009, D60; gap G041-028). The writes are off the request path.
    let boundary = |slug: &'static str| {
        let pool = api.db.pool.clone();
        async move {
            sqlx::query_as::<_, (String, String, String, Option<String>)>(
                "SELECT DISTINCT a.action, a.resource_type, a.resource_id, a.reason FROM audit_records a \
                 JOIN tenants t ON t.id = a.tenant_id \
                 WHERE t.slug = $1 AND a.action IN ('access.denied.not_found', 'access.denied.cross_tenant') \
                 ORDER BY 1, 2, 3, 4",
            )
            .bind(slug)
            .fetch_all(&pool)
            .await
            .expect("the boundary records")
        }
    };
    let (globex_trail, initech_trail) = crate::support::eventually_within(
        "the same boundary records in both callers' tenants",
        std::time::Duration::from_secs(30),
        || async {
            let globex_trail = boundary("globex").await;
            let initech_trail = boundary("initech").await;
            (!initech_trail.is_empty() && globex_trail == initech_trail)
                .then_some((globex_trail, initech_trail))
        },
    )
    .await;
    // Every write accepted by now has landed: the sets must still be the same, so that a late stray record is seen.
    api.store.flush_denial_writes().await;
    api.executions.flush_denial_writes().await;
    api.execution_store.flush_denial_writes().await;
    assert_eq!(globex_trail, initech_trail);
    assert_eq!(boundary("globex").await, globex_trail);
    assert_eq!(boundary("initech").await, initech_trail);
    // A record of the attacker's own trail that names an identifier of the victim's must be one that the same call with
    // an identifier that exists nowhere leaves too (the identifier is then only what the caller sent, as for
    // `database.denied`); a boundary record names none at all.
    let trail_of = |slug: &'static str| {
        let pool = api.db.pool.clone();
        async move {
            sqlx::query_as::<_, (String, String, Option<String>)>(
                "SELECT a.action, a.resource_id, a.reason FROM audit_records a \
                 JOIN tenants t ON t.id = a.tenant_id WHERE t.slug = $1",
            )
            .bind(slug)
            .fetch_all(&pool)
            .await
            .expect("the trail")
        }
    };
    let (trail, baseline_trail) = (trail_of("globex").await, trail_of("initech").await);
    for id in &victim_ids {
        for row in trail
            .iter()
            .filter(|row| format!("{row:?}").contains(id.as_str()))
        {
            assert!(
                !row.0.starts_with("access.denied."),
                "a boundary record names the victim's {id}: {row:?}"
            );
            assert!(
                baseline_trail
                    .iter()
                    .any(|other| other.0 == row.0 && other.2 == row.2 && other.1 != row.1),
                "only a foreign identifier leaves {row:?}: a missing one leaves no such record"
            );
        }
    }

    // The attempts are in the platform's security audit against the attacker's tenant, with the victim's tenant, and
    // never against the victim's; the probes of ids that exist nowhere left nothing there.
    let probes: Vec<(String, Option<Uuid>)> = crate::support::eventually("the probes", || async {
        let rows: Vec<(String, Option<Uuid>)> = sqlx::query_as(
            "SELECT a.resource_id, a.owner_tenant_id FROM security_audit_records a \
             JOIN tenants t ON t.id = a.caller_tenant_id WHERE t.slug = 'globex'",
        )
        .fetch_all(&api.db.pool)
        .await
        .expect("probes");
        (!rows.is_empty()).then_some(rows)
    })
    .await;
    assert!(
        probes
            .iter()
            .all(|(id, owner)| victim_ids.contains(&id) && *owner == Some(acme.as_uuid())),
        "{probes:?}"
    );
    for slug in ["acme", "initech"] {
        let others: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM security_audit_records a JOIN tenants t ON t.id = a.caller_tenant_id \
             WHERE t.slug = $1",
        )
        .bind(slug)
        .fetch_one(&api.db.pool)
        .await
        .expect("count");
        assert_eq!(others, 0, "{slug}");
    }
}

#[tokio::test]
async fn without_a_valid_token_no_operation_answers_anything_but_401() {
    let spec = OpenApi::load();
    let api = start_with(Options {
        blobs: Some(sagat_application::blobs::BlobLimits::default()),
        ..Options::default()
    })
    .await;
    for (method, template, operation, implemented) in spec.all_operations() {
        if !implemented || matches!(operation.as_str(), "getHealth" | "getReadiness") {
            continue;
        }
        let path = template
            .replace("{workspaceId}", "x")
            .replace("{namespaceId}", &Uuid::now_v7().to_string())
            .replace("{workflowId}", "x")
            .replace("{runId}", "x")
            .replace("{versionNumber}", "1")
            .replace("{signalName}", "s")
            .replace("{resource}", "workflows")
            .replace("{subject}", "s")
            .replace("{secretName}", "k");
        for (what, token) in [("no token", None), ("garbage", Some("not.a.jwt"))] {
            let mut request = api.request(
                Method::from_bytes(method.as_bytes()).expect("method"),
                &path,
            );
            if let Some(token) = token {
                request = request.bearer_auth(token);
            }
            let response = request.send().await.expect("send");
            assert_eq!(
                response.status().as_u16(),
                401,
                "{operation} with {what} must be refused before anything else"
            );
        }
    }
}
