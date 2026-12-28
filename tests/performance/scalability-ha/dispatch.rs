//! Optional, matched database and worker counters for the open arrivals fixture.
use super::*;
use sagat_application::instances::{Beat, Counting, InstanceKind, Member};
use sagat_infra_postgres::PgInstanceStore;
use sagat_telemetry::Metrics;
use serde_json::Value;
use support::engine::Replica;

pub(super) struct Dispatch {
    mode: String,
    members: Vec<Member<PgInstanceStore>>,
    metrics: &'static Metrics,
    before: (i64, i64, String),
}

async fn statements(w: &World) -> (i64, i64, String) {
    sqlx::query_as(
        "SELECT (SELECT coalesce(sum(calls),0)::bigint FROM pg_stat_statements
                 WHERE dbid = (SELECT oid FROM pg_database WHERE datname = current_database())),
                dealloc, stats_reset::text FROM pg_stat_statements_info
         WHERE current_setting('pg_stat_statements.track') = 'all'",
    )
    .fetch_one(&w.db.pool)
    .await
    .expect("preload pg_stat_statements with nested tracking")
}

fn counter(text: &str, key: &str) -> u64 {
    text.lines()
        .filter_map(|line| line.split_once(' '))
        .find_map(|(name, value)| (name == key).then(|| value.parse().expect("integer counter")))
        .unwrap_or_default()
}

fn sample(text: &str, mode: &str, statements: i64, expected: usize) -> Result<Value, &'static str> {
    let stage = |name| {
        counter(
            text,
            &format!("worker_claim_candidates_total{{stage=\"{name}\"}}"),
        )
    };
    let leased = stage("leased");
    let probed = stage("probed");
    let polls = counter(text, "worker_poll_statements_total");
    if leased == 0 || leased != expected as u64 || probed < leased || polls == 0 || statements <= 0
    {
        return Err("missing or inconsistent dispatch counters");
    }
    Ok(json!({
        "mode":mode, "statements":statements, "poll_statements":polls,
        "bounded":counter(text,"worker_poll_bounded_total"),
        "refetched":counter(text,"worker_poll_refetched_total"),
        "spread":counter(text,"worker_poll_spread_total"),
        "fetched":stage("fetched"),"probed":probed,"opened":stage("opened"),"leased":leased,
        "statements_per_lease":statements as f64 / leased as f64,
        "probes_per_lease":probed as f64 / leased as f64,
    }))
}

fn valid(mode: &str, measurement: &str) -> bool {
    measurement == "open" && matches!(mode, "baseline" | "bound" | "spread")
}

impl Dispatch {
    pub(super) async fn begin(
        setting: Option<String>,
        measurement: &str,
        w: &World,
        apis: &mut [Replica],
    ) -> Option<Self> {
        let mode = setting?;
        assert!(
            valid(&mode, measurement),
            "use baseline, bound or spread with open arrivals"
        );
        let metrics = Metrics::global();
        let mut members = Vec::new();
        for (i, api) in apis.iter_mut().enumerate() {
            let member = Member::new(
                PgInstanceStore::new(api.execution_pool.clone()),
                uuid::Uuid::from_u128(i as u128 + 1),
                InstanceKind::ExecutionEngine,
                "0.3.0",
                &[],
                None,
            );
            assert_eq!(
                member.register().await.expect("registry"),
                Counting::Counted
            );
            let rank = member.poll_rank();
            api.workers = match mode.as_str() {
                "spread" => api.workers.clone().with_poll_spread(rank),
                "bound" => api.workers.clone().with_poll_bound(8),
                _ => api.workers.clone(),
            };
            members.push(member);
        }
        sqlx::query("CREATE EXTENSION IF NOT EXISTS pg_stat_statements")
            .execute(&w.db.pool)
            .await
            .expect("statement counters");
        Self::beat(&members).await;
        Some(Self {
            mode,
            members,
            metrics,
            before: statements(w).await,
        })
    }

    async fn beat(members: &[Member<PgInstanceStore>]) {
        for member in members {
            assert_eq!(member.beat().await.expect("heartbeat"), Beat::Serving);
        }
    }

    pub(super) async fn maintain(&self) {
        loop {
            tokio::time::sleep(Duration::from_secs(10)).await;
            Self::beat(&self.members).await;
        }
    }

    pub(super) async fn finish(self, w: &World, expected: usize) -> Value {
        let (calls, dealloc, reset) = statements(w).await;
        assert_eq!(
            (dealloc, reset),
            (self.before.1, self.before.2),
            "statement counters lost"
        );
        for member in self.members {
            member.leave().await;
        }
        // The opening observer query is counted when it returns, the closing one is still running.
        sample(
            &self.metrics.render(),
            &self.mode,
            calls - self.before.0 - 1,
            expected,
        )
        .expect("dispatch counters")
    }
}

#[test]
fn dispatch_requires_an_isolated_open_experiment() {
    assert!(!valid("bound", "gate"));
    assert!(!valid("both", "open"));
    for mode in ["baseline", "bound", "spread"] {
        assert!(valid(mode, "open"));
    }
}

#[test]
fn dispatch_rejects_missing_or_unaccounted_leases() {
    let text = "worker_claim_candidates_total{stage=\"leased\"} 3\nworker_claim_candidates_total{stage=\"probed\"} 6\nworker_poll_statements_total 9";
    assert!(sample("", "spread", 12, 3).is_err());
    assert!(sample(text, "spread", 12, 4).is_err());
    let report = sample(text, "spread", 12, 3).expect("valid sample");
    assert_eq!(report["statements_per_lease"], 4.0);
    assert_eq!(report["probes_per_lease"], 2.0);
}
