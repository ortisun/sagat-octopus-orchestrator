//! Hold the failure until commit, after each store has staged its wake batch.
use sagat_application::worker::wake::{WakeKey, WakeSink};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

#[derive(Default)]
pub(super) struct Notices(AtomicUsize);

impl WakeSink for Notices {
    fn ready(&self, _: &WakeKey, count: usize) {
        self.0.fetch_add(count, Ordering::SeqCst);
    }
}

impl Notices {
    pub(super) async fn refuse(pool: &sqlx::PgPool) -> Arc<Self> {
        Self::arm(pool).await;
        Arc::default()
    }

    async fn arm(pool: &sqlx::PgPool) {
        sqlx::raw_sql(
            "CREATE FUNCTION refuse_task_commit() RETURNS trigger LANGUAGE plpgsql AS $$
             BEGIN RAISE EXCEPTION 'refuse ready commit'; END $$;
             CREATE CONSTRAINT TRIGGER refuse_task AFTER INSERT ON event_outbox
             DEFERRABLE INITIALLY DEFERRED FOR EACH ROW WHEN (NEW.event_type='task.ready')
             EXECUTE FUNCTION refuse_task_commit()",
        )
        .execute(pool)
        .await
        .expect("deferred failure");
    }

    pub(super) async fn allow(&self, pool: &sqlx::PgPool) {
        self.expect(0);
        sqlx::query("DROP TRIGGER refuse_task ON event_outbox")
            .execute(pool)
            .await
            .expect("allow commit");
    }

    pub(super) fn expect(&self, count: usize) {
        assert_eq!(self.0.load(Ordering::SeqCst), count);
    }
}

#[tokio::test]
async fn a_scoped_completion_notifies_only_when_the_next_step_commits() {
    use crate::support::scope_flow::{Flow, reserve_and_charge};
    use serde_json::json;
    let sink = Arc::new(Notices::default());
    let name = "wake-scoped";
    let flow = Flow::start_with_options(
        name,
        reserve_and_charge(name, 1),
        json!([1]),
        crate::support::api::Options {
            worker: sagat_application::worker::WorkerSettings {
                wake: true,
                ..Default::default()
            },
            wake_sink: Some(sink.clone()),
            ..Default::default()
        },
    )
    .await;
    flow.drive().await;
    let tasks = flow.poll().await;
    assert_eq!(tasks.len(), 1);
    assert_eq!(sink.0.swap(0, Ordering::SeqCst), 1);
    let pool = &flow.api.db.pool;
    Notices::arm(pool).await;
    flow.try_complete(&tasks[0], json!({"ok":true}), "scoped-wake")
        .await
        .expect_err("commit refused");
    sink.allow(pool).await;
    flow.try_complete(&tasks[0], json!({"ok":true}), "scoped-wake")
        .await
        .expect("commit");
    sink.expect(1);
}
