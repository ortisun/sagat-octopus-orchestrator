use super::*;
use crate::support::bounded;

#[test]
fn duplicate_task_id_is_a_fixed_safe_integrity_failure() {
    let run = RunId::generate();
    let completions = [
        CompletedTask {
            task_id: "same-task".to_owned(),
            run_id: run,
            node: "a".to_owned(),
        },
        CompletedTask {
            task_id: "same-task".to_owned(),
            run_id: run,
            node: "b".to_owned(),
        },
        CompletedTask {
            task_id: "third-task".to_owned(),
            run_id: run,
            node: "c".to_owned(),
        },
    ];

    let failure = verify_completion_identities(CHAIN_NODES, &[run], &completions)
        .expect_err("a duplicate TaskId must invalidate the configuration");
    assert_eq!(failure.label(), "duplicate_task_id");
}

#[test]
fn dispatch_accepts_only_the_single_activity_in_its_own_measurement() {
    let run = RunId::generate();
    let completed = [CompletedTask {
        task_id: "one".to_owned(),
        run_id: run,
        node: "a".to_owned(),
    }];
    assert!(verify_completion_identities(&["a"], &[run], &completed).is_ok());
    assert!(verify_completion_identities(CHAIN_NODES, &[run], &completed).is_err());
    assert!(verify_completion_identities(&["b"], &[run], &completed).is_err());
}

#[tokio::test]
async fn pending_integrity_oracle_returns_a_safe_timeout_failure() {
    bounded::within(
        "pending integrity oracle test",
        Duration::from_secs(5),
        async {
            let result = bounded_integrity_oracle(Duration::from_millis(10), async {
                std::future::pending::<Result<(), IntegrityFailure>>().await
            })
            .await;

            assert!(matches!(result, Err(IntegrityFailure::TimedOut)));
            assert_eq!(
                result.expect_err("pending oracle must time out").label(),
                "integrity_oracle_timed_out"
            );
        },
    )
    .await;
}

#[test]
fn measured_transitions_do_not_stop_after_three_empty_polls() {
    let progress = transition_load::Completions::new(2 * CHAIN_NODES.len());
    for _ in 0..5 {
        progress.acknowledge();
    }
    for _ in 0..3 {
        assert!(!progress.finished());
    }
    progress.acknowledge();
    assert!(progress.finished());
}

#[test]
fn measured_transitions_use_absolute_arrivals_and_sdk_jitter() {
    use transition_load::{arrival_offset, receive_delay};
    assert_eq!(arrival_offset(9, 3), Duration::from_secs(3));
    assert_eq!(arrival_offset(1, 4), Duration::from_millis(250));
    for (hint, jitter, expected) in [
        (0, 0, 800),
        (1, 0, 50),
        (500, 0, 400),
        (500, 255, 600),
        (90000, 255, 60000),
    ] {
        assert_eq!(
            receive_delay(Duration::from_millis(hint), jitter),
            Duration::from_millis(expected)
        );
    }
}

#[test]
fn measured_transitions_reject_invalid_load_or_gate_configuration() {
    use transition_load::Plan;
    let gate = Plan::parse("gate", None, None, None, None).unwrap();
    assert_eq!((gate.runs, gate.replicas, gate.workers), (1000, 1, 16));
    let open = Plan::parse("open", None, Some("7"), None, Some("2")).unwrap();
    assert_eq!((open.runs, open.replicas, open.workers), (1260, 2, 4));
    for invalid in [
        Plan::parse("gate", Some("20"), None, None, None),
        Plan::parse("unknown", None, None, None, None),
        Plan::parse("open", None, Some("0"), None, None),
        Plan::parse("open", None, Some("5"), Some("0"), None),
        Plan::parse("open", None, Some("9"), None, Some("3")),
        Plan::parse("open", None, Some("18446744073709551615"), None, None),
    ] {
        assert!(invalid.is_err());
    }
}

#[test]
fn measured_transitions_keep_late_completions_out_of_the_arrival_window() {
    let bins = transition_load::per_second(&[0, 999_999, 1_000_000, 2_000_000], 2);
    assert_eq!(bins, [2, 1]);
}

#[test]
fn measured_transitions_never_replace_an_earlier_sample() {
    let file = std::env::temp_dir().join(format!("sagat-rate-{}.json", uuid::Uuid::new_v4()));
    transition_load::write_sample(&file, &json!({"transitions":3})).unwrap();
    assert!(transition_load::write_sample(&file, &json!({"transitions":6})).is_err());
    let saved: serde_json::Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    std::fs::remove_file(file).unwrap();
    assert_eq!(saved["transitions"], 3);
}
