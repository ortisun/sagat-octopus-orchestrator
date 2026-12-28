//! A single open business identifier and a single compensation stack across processes.
use crate::harness::{self, observation, worker_log};
use serde_json::{Value, json};

fn workflows() -> Value {
    let mut built: Value = serde_json::from_str(include_str!(
        "../../contract/sdk-conformance/expected/saga-compensation.workflows.json"
    ))
    .expect("reviewed saga");
    let mut saga = built["workflows"]["saga"].take();
    saga["entrypoint"] = json!("paid");
    saga["nodes"].as_array_mut().expect("nodes").push(json!({
        "id":"paid", "type":"waitEvent", "eventType":"payment.confirmed",
        "correlationExpr":"input.orderId", "timeoutMs":600000, "next":"tx"
    }));
    json!({"saga":saga})
}

fn barrier(event: &str, step: &str) -> Value {
    json!({"id":"barrier","op":"awaitJournal","run":"open","eventType":event,"stepId":step,"timeoutMs":60000})
}

fn phase(lang: &'static str, activities: &[&str], last: Value) -> (&'static str, Value) {
    let mut steps = vec![json!({
        "id":"open","op":"start","workflow":"saga","input":{"orderId":"order-1"},
        "businessId":"order-{{unique}}", "businessIdConflictPolicy":"USE_EXISTING",
        "idempotencyKey":format!("shared-{lang}-{{{{unique}}}}")
    })];
    let mut workers = json!({});
    if !activities.is_empty() {
        let mut template: Value = serde_json::from_str(include_str!(
            "../../contract/sdk-conformance/scenarios/saga-compensation.json"
        ))
        .expect("worker fixture");
        let mut worker = template["workers"]["w1"].take();
        worker["workerName"] = json!(format!("shared-{lang}"));
        worker["autostart"] = json!(false);
        worker["activities"]
            .as_object_mut()
            .expect("activities")
            .retain(|name, _| activities.contains(&name.as_str()));
        workers["w1"] = worker;
        steps.push(json!({"id":"serve","op":"startWorker","worker":"w1"}));
    }
    steps.push(last);
    (
        lang,
        json!({"name":"shared-saga","workers":workers,"steps":steps}),
    )
}

#[test]
#[ignore = "requires all six SDK toolchains and a disposable PostgreSQL server"]
fn six_languages_share_one_saga() {
    harness::block_on(async {
        let phases = [
            phase("python", &[], barrier("wait.started", "paid")),
            phase(
                "dotnet",
                &[],
                json!({"id":"pay","op":"signal","run":"open","name":"payment.confirmed","payload":{"paid":"12.50"}}),
            ),
            phase(
                "go",
                &["saga.reserve"],
                barrier("step.completed", "reserve"),
            ),
            phase(
                "java",
                &["saga.charge"],
                barrier("step.completed", "charge"),
            ),
            phase(
                "typescript",
                &[],
                json!({"id":"history","op":"events","run":"open"}),
            ),
            phase(
                "rust",
                &["saga.ship", "saga.refund", "saga.release"],
                json!({"id":"done","op":"waitForCompletion","run":"open","timeoutMs":60000}),
            ),
        ];
        let (docs, state) = harness::shared_platform(workflows(), &phases).await;
        let run = observation(&docs["python"], "open")["result"]["runId"]
            .as_str()
            .expect("run id");
        for (lang, _) in phases {
            let open = &observation(&docs[lang], "open")["result"];
            assert_eq!(open["started"], lang == "python", "{lang} creation");
            assert_eq!(open["runId"], run, "{lang} holder");
        }
        assert_eq!(
            observation(&docs["dotnet"], "pay")["result"]["deliveredTo"],
            json!(["paid"])
        );
        let events = observation(&docs["typescript"], "history")["result"]["events"]
            .as_array()
            .expect("journal");
        let completed: Vec<_> = events
            .iter()
            .filter(|e| e["type"] == "step.completed" || e["type"] == "wait.satisfied")
            .map(|e| &e["stepId"])
            .collect();
        assert_eq!(completed, ["paid", "reserve", "charge"]);
        let go = worker_log(&docs["go"], "w1");
        let java = worker_log(&docs["java"], "w1");
        let rust = worker_log(&docs["rust"], "w1");
        assert_eq!((go.len(), java.len(), rust.len()), (1, 1, 3));
        assert_eq!(rust[0]["activity"], "saga.ship");
        for (forward, undo, node, activity) in [
            (&java[0], &rust[1], "charge", "saga.refund"),
            (&go[0], &rust[2], "reserve", "saga.release"),
        ] {
            assert_eq!(forward["node"], node);
            assert_eq!(forward["outcome"], "returned");
            assert_eq!(undo["activity"], activity);
            assert_eq!(undo["taskKind"], "COMPENSATION");
            assert_eq!(undo["targetNode"], node);
            assert_eq!(
                undo["targetIdempotencyKey"],
                forward["idempotencyKey"]
                    .as_str()
                    .expect("original provider key")
            );
            assert_eq!(undo["outcome"], "returned");
        }
        let done = &observation(&docs["rust"], "done")["result"];
        assert_eq!(done["failureCode"], "NO_STOCK");
        assert_eq!(done["status"], "COMPENSATED");
        assert_eq!(state.as_array().expect("runs").len(), 1);
        assert_eq!(state[0]["runId"], run);
        assert_eq!(state[0]["status"], "COMPENSATED");
    });
}
