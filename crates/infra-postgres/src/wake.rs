use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use sagat_application::worker::wake::{WakeKey, WakeSink};
use sagat_domain::identity::{NamespaceId, TenantId};

#[derive(Clone, Default)]
pub(crate) struct WakeSinkSlot(Option<Arc<dyn WakeSink>>);

impl fmt::Debug for WakeSinkSlot {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_tuple("WakeSinkSlot")
            .field(&self.0.is_some())
            .finish()
    }
}

impl WakeSinkSlot {
    pub(crate) const fn none() -> Self {
        Self(None)
    }

    pub(crate) fn of(sink: Arc<dyn WakeSink>) -> Self {
        Self(Some(sink))
    }

    pub(crate) const fn is_some(&self) -> bool {
        self.0.is_some()
    }
}

#[derive(Default)]
pub(crate) struct WakeBatch {
    sink: WakeSinkSlot,
    ready: HashMap<WakeKey, usize>,
}

impl WakeBatch {
    pub(crate) fn new(sink: WakeSinkSlot) -> Self {
        Self {
            sink,
            ready: HashMap::new(),
        }
    }

    pub(crate) fn record(
        &mut self,
        tenant_id: TenantId,
        namespace_id: NamespaceId,
        activity: &str,
    ) {
        if self.sink.0.is_some() {
            *self
                .ready
                .entry(WakeKey {
                    tenant_id,
                    namespace_id,
                    activity: activity.to_owned(),
                })
                .or_default() += 1;
        }
    }

    pub(crate) fn committed(self) {
        let Some(sink) = self.sink.0 else {
            return;
        };
        for (key, count) in self.ready {
            sink.ready(&key, count);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use uuid::Uuid;

    use super::*;

    #[derive(Default)]
    struct RecordingSink(Mutex<HashMap<WakeKey, usize>>);

    impl WakeSink for RecordingSink {
        fn ready(&self, key: &WakeKey, count: usize) {
            *self
                .0
                .lock()
                .expect("sink lock")
                .entry(key.clone())
                .or_default() += count;
        }
    }

    fn ids() -> (TenantId, NamespaceId) {
        (
            TenantId::new(Uuid::from_u128(1)),
            NamespaceId::new(Uuid::from_u128(2)),
        )
    }

    #[test]
    fn a_failed_commit_publishes_nothing() {
        let sink = Arc::new(RecordingSink::default());
        let mut batch = WakeBatch::new(WakeSinkSlot::of(sink.clone()));
        let (tenant_id, namespace_id) = ids();
        batch.record(tenant_id, namespace_id, "ship");
        drop(batch);
        assert!(sink.0.lock().expect("sink lock").is_empty());
    }

    #[test]
    fn a_successful_commit_coalesces_ready_steps_by_key() {
        let sink = Arc::new(RecordingSink::default());
        let mut batch = WakeBatch::new(WakeSinkSlot::of(sink.clone()));
        let (tenant_id, namespace_id) = ids();
        batch.record(tenant_id, namespace_id, "ship");
        batch.record(tenant_id, namespace_id, "ship");
        batch.record(tenant_id, namespace_id, "bill");
        batch.committed();
        let calls = sink.0.lock().expect("sink lock");
        assert_eq!(calls.len(), 2);
        assert_eq!(
            calls.get(&WakeKey {
                tenant_id,
                namespace_id,
                activity: "ship".into(),
            }),
            Some(&2)
        );
        assert_eq!(
            calls.get(&WakeKey {
                tenant_id,
                namespace_id,
                activity: "bill".into(),
            }),
            Some(&1)
        );
    }
}
