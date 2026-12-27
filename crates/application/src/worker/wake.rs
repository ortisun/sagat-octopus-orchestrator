//! Local stream permits for committed ready work (Requirements 052-050 and 052-051).

use std::collections::{BTreeSet, HashMap};
use std::future::poll_fn;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Poll, Waker};

use sagat_domain::identity::{NamespaceId, TenantId};
use std::time::{Duration, Instant};

type Address = (TenantId, NamespaceId, [u8; 16]);

pub trait WakeSink: Send + Sync {
    fn ready(&self, key: &WakeKey, count: usize);
}

pub trait WakePublisher: Send + Sync {
    fn publish(&self, key: &WakeKey);
}

/// One sink for all stores sharing a process. Publication must never wait for I/O.
pub struct CommitWake {
    pub registry: Arc<WakeRegistry>,
    pub publisher: Option<Arc<dyn WakePublisher>>,
}

impl WakeSink for CommitWake {
    fn ready(&self, key: &WakeKey, count: usize) {
        if count != 0 {
            self.registry.ready(key, count);
            if let Some(publisher) = &self.publisher {
                publisher.publish(key);
            }
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum RemoteWake {
    Absent,
    Limited,
    Accepted,
}

impl WakeKey {
    fn address(&self) -> Address {
        (self.tenant_id, self.namespace_id, self.activity_token())
    }

    #[must_use]
    pub fn activity_token(&self) -> [u8; 16] {
        use sha2::{Digest, Sha256};
        let mut token = [0; 16];
        token.copy_from_slice(&Sha256::digest(self.activity.as_bytes())[..16]);
        token
    }
}

/// Only work matching all three parts can interrupt a stream's idle wait.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct WakeKey {
    pub tenant_id: TenantId,
    pub namespace_id: NamespaceId,
    pub activity: String,
}

#[derive(Default)]
struct Entry {
    streams: BTreeSet<u64>,
    available: usize,
    assigned: usize,
    // Each 50 ms of credit buys one remote hint, with at most one second banked.
    remote: Option<(Instant, Duration)>,
}

impl Entry {
    fn admit(&mut self, now: Instant) -> bool {
        const CAP: Duration = Duration::from_secs(1);
        const COST: Duration = Duration::from_millis(50);
        let (last, credit) = self.remote.get_or_insert((now, CAP));
        if now > *last {
            *credit = credit.saturating_add(now - *last).min(CAP);
            *last = now;
        }
        if *credit < COST {
            return false;
        }
        *credit -= COST;
        true
    }
}

enum Waiter {
    Sleeping(Waker),
    Assigned(WakeKey),
}

#[derive(Default)]
struct State {
    next: u64,
    keys: HashMap<WakeKey, Entry>,
    addresses: HashMap<Address, WakeKey>,
    // Absent while claiming. Every activity of a parked stream shares the same slot.
    waiters: HashMap<u64, Waiter>,
}

impl State {
    fn offer(&mut self, key: &WakeKey, count: usize) -> Vec<Waker> {
        let Some(entry) = self.keys.get_mut(key) else {
            return Vec::new();
        };
        let mut left = count.min(entry.streams.len() - entry.available - entry.assigned);
        let mut wakes = Vec::new();
        for id in &entry.streams {
            if left == 0 {
                break;
            }
            if let Some(Waiter::Sleeping(_)) = self.waiters.get(id)
                && let Some(Waiter::Sleeping(waker)) =
                    self.waiters.insert(*id, Waiter::Assigned(key.clone()))
            {
                wakes.push(waker);
                entry.assigned += 1;
                left -= 1;
            }
        }
        entry.available += left;
        wakes
    }
}

/// A process-local hint. A permit never establishes authority to execute a task.
#[derive(Default)]
pub struct WakeRegistry(Mutex<State>);

impl WakeRegistry {
    pub fn remote(&self, tenant: TenantId, namespace: NamespaceId, token: [u8; 16]) -> RemoteWake {
        self.receive((tenant, namespace, token), Instant::now())
    }

    fn receive(&self, address: Address, now: Instant) -> RemoteWake {
        let mut state = self.state();
        let Some(key) = state.addresses.get(&address).cloned() else {
            return RemoteWake::Absent;
        };
        let Some(entry) = state.keys.get_mut(&key) else {
            return RemoteWake::Absent;
        };
        if !entry.admit(now) {
            return RemoteWake::Limited;
        }
        let wakes = state.offer(&key, 1);
        drop(state);
        for waker in wakes {
            waker.wake();
        }
        RemoteWake::Accepted
    }
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Register before scanning. Only use the activities of a validated, eligible session.
    #[must_use]
    pub fn register(
        self: &Arc<Self>,
        tenant_id: TenantId,
        namespace_id: NamespaceId,
        activities: &[String],
    ) -> Option<Registration> {
        if activities.is_empty() || activities.len() > super::MAX_ACTIVITIES {
            return None;
        }
        let mut state = self.state();
        let id = state.next;
        state.next = id.checked_add(1)?;
        let mut keys = Vec::with_capacity(activities.len());
        for activity in activities {
            let key = WakeKey {
                tenant_id,
                namespace_id,
                activity: activity.clone(),
            };
            let entry = state.keys.entry(key.clone()).or_default();
            if entry.streams.insert(id) {
                if entry.streams.len() == 1 {
                    state.addresses.insert(key.address(), key.clone());
                }
                keys.push(key);
            }
        }
        Some(Registration {
            registry: Arc::clone(self),
            keys,
            id,
            consumed: false,
        })
    }

    /// Offer one permit per ready step after a successful commit. Never call an
    /// executor while the registry lock is held.
    pub fn ready(&self, key: &WakeKey, count: usize) {
        let wakes = self.state().offer(key, count);
        for wake in wakes {
            wake.wake();
        }
    }

    /// A claim can debit unassigned permits only, even when it leases a whole fan-out.
    pub fn leased(&self, key: &WakeKey, count: usize) {
        if let Some(entry) = self.state().keys.get_mut(key) {
            entry.available = entry.available.saturating_sub(count);
        }
    }
}

/// Owns a stream's registrations across the scan and the following wait.
/// Dropping it on any exit path unregisters every key.
pub struct Registration {
    registry: Arc<WakeRegistry>,
    keys: Vec<WakeKey>,
    id: u64,
    consumed: bool,
}

impl Registration {
    /// Wait for one permit. The adapter owns the idle timer and competes
    /// with this future for cancellation, window expiry and shutdown.
    pub async fn wait(mut self) {
        poll_fn(|cx| {
            let waker = cx.waker().clone();
            let mut state = self.registry.state();
            if matches!(state.waiters.get(&self.id), Some(Waiter::Assigned(_))) {
                self.consumed = true;
                return Poll::Ready(());
            }
            for key in &self.keys {
                if let Some(entry) = state.keys.get_mut(key)
                    && entry.available > 0
                {
                    entry.available -= 1;
                    return Poll::Ready(());
                }
            }
            let previous = state.waiters.insert(self.id, Waiter::Sleeping(waker));
            drop(state);
            drop(previous);
            Poll::Pending
        })
        .await;
    }
}

impl Drop for Registration {
    fn drop(&mut self) {
        let mut state = self.registry.state();
        let waiter = state.waiters.remove(&self.id);
        if let Some(Waiter::Assigned(key)) = &waiter
            && let Some(entry) = state.keys.get_mut(key)
        {
            entry.assigned -= 1;
        }
        for key in &self.keys {
            if let Some(entry) = state.keys.get_mut(key) {
                entry.streams.remove(&self.id);
                if entry.streams.is_empty() {
                    state.keys.remove(key);
                    state.addresses.remove(&key.address());
                } else {
                    entry.available = entry.available.min(entry.streams.len() - entry.assigned);
                }
            }
        }
        let wakes = match &waiter {
            Some(Waiter::Assigned(key)) if !self.consumed => state.offer(key, 1),
            _ => Vec::new(),
        };
        drop(state);
        for wake in wakes {
            wake.wake();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::future::Future;
    use std::pin::Pin;
    use std::task::{Context, Poll, Waker};
    use uuid::Uuid;

    fn key(name: &str) -> WakeKey {
        WakeKey {
            tenant_id: TenantId::new(Uuid::from_u128(1)),
            namespace_id: NamespaceId::new(Uuid::from_u128(2)),
            activity: name.into(),
        }
    }

    fn stream(registry: &Arc<WakeRegistry>, names: &[&str]) -> Registration {
        let first = key("a");
        let activities = names
            .iter()
            .map(|name| name.to_string())
            .collect::<Vec<_>>();
        registry
            .register(first.tenant_id, first.namespace_id, &activities)
            .expect("valid registration")
    }

    fn poll(wait: &mut Pin<Box<impl Future<Output = ()>>>) -> Poll<()> {
        wait.as_mut().poll(&mut Context::from_waker(Waker::noop()))
    }

    #[test]
    fn a_wake_flood_is_limited_per_key() {
        let registry = Arc::new(WakeRegistry::default());
        let a = key("a");
        let address = (a.tenant_id, a.namespace_id, a.activity_token());
        let now = Instant::now();
        assert_eq!(registry.receive(address, now), RemoteWake::Absent);
        let registration = stream(&registry, &["a", "b"]);
        for _ in 0..20 {
            assert_eq!(registry.receive(address, now), RemoteWake::Accepted);
        }
        assert_eq!(registry.receive(address, now), RemoteWake::Limited);
        assert_eq!(
            registry.receive(
                (a.tenant_id, a.namespace_id, key("b").activity_token()),
                now
            ),
            RemoteWake::Accepted
        );
        let later = now + std::time::Duration::from_millis(50);
        assert_eq!(registry.receive(address, later), RemoteWake::Accepted);
        assert_eq!(registry.receive(address, later), RemoteWake::Limited);
        assert!(poll(&mut Box::pin(registration.wait())).is_ready());
        assert_eq!(registry.receive(address, later), RemoteWake::Absent);
    }

    #[test]
    fn a_commit_between_the_scan_and_the_park_leaves_one_permit() {
        let registry = Arc::new(WakeRegistry::default());
        let first = stream(&registry, &["a", "a"]);
        registry.ready(&key("a"), 1);
        let mut second = Box::pin(stream(&registry, &["a"]).wait());
        assert!(poll(&mut Box::pin(first.wait())).is_ready());
        assert!(poll(&mut second).is_pending());
    }

    #[test]
    fn a_permit_added_while_a_stream_is_parked_is_handed_to_it() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        struct Probe(Arc<WakeRegistry>, AtomicUsize);
        impl std::task::Wake for Probe {
            fn wake(self: Arc<Self>) {
                assert!(
                    self.0.0.try_lock().is_ok(),
                    "callback must run outside the lock"
                );
                self.1.fetch_add(1, Ordering::Relaxed);
            }
        }
        let registry = Arc::new(WakeRegistry::default());
        let probe = Arc::new(Probe(Arc::clone(&registry), AtomicUsize::new(0)));
        let waker = Waker::from(Arc::clone(&probe));
        let mut wait = Box::pin(stream(&registry, &["a", "b"]).wait());
        assert!(
            wait.as_mut()
                .poll(&mut Context::from_waker(&waker))
                .is_pending()
        );
        registry.ready(&key("a"), 1);
        registry.ready(&key("a"), 2);
        registry.ready(&key("b"), 1);
        assert_eq!(probe.1.load(Ordering::Relaxed), 1);
        assert!(poll(&mut wait).is_ready());
        assert!(registry.state().waiters.is_empty());
    }

    #[test]
    fn one_step_made_ready_wakes_at_most_one_of_eight_streams() {
        let registry = Arc::new(WakeRegistry::default());
        let mut waits: Vec<_> = (0..8)
            .map(|_| Box::pin(stream(&registry, &["a"]).wait()))
            .collect();
        assert!(waits.iter_mut().all(|w| poll(w).is_pending()));
        registry.ready(&key("a"), 1);
        registry.leased(&key("a"), 1);
        assert_eq!(waits.iter_mut().map(poll).filter(Poll::is_ready).count(), 1);
    }

    #[test]
    fn the_permits_of_a_key_never_exceed_its_registered_streams() {
        let registry = Arc::new(WakeRegistry::default());
        let first = stream(&registry, &["a", "a"]);
        let next = stream(&registry, &["a"]);
        registry.ready(&key("a"), usize::MAX);
        registry.ready(&key("a"), usize::MAX);
        registry.leased(&key("a"), 2);
        let mut wait = Box::pin(first.wait());
        assert!(poll(&mut wait).is_pending());
        registry.ready(&key("a"), 1);
        assert!(poll(&mut wait).is_ready());
        assert!(poll(&mut Box::pin(next.wait())).is_pending());
    }

    #[test]
    fn a_cancelled_wait_returns_its_handoff_and_releases_all_keys() {
        let registry = Arc::new(WakeRegistry::default());
        let mut first = Box::pin(stream(&registry, &["a", "b"]).wait());
        let mut second = Box::pin(stream(&registry, &["a"]).wait());
        assert!(poll(&mut first).is_pending());
        assert!(poll(&mut second).is_pending());
        registry.ready(&key("a"), 1);
        drop(first);
        assert!(poll(&mut second).is_ready());
        assert!(registry.state().keys.is_empty());
    }

    #[test]
    fn a_stream_can_only_accept_one_handoff_across_its_activities() {
        let registry = Arc::new(WakeRegistry::default());
        let mut first = Box::pin(stream(&registry, &["a", "b"]).wait());
        let second = stream(&registry, &["b"]);
        assert!(poll(&mut first).is_pending());
        registry.ready(&key("a"), 1);
        registry.ready(&key("b"), 1);
        assert!(poll(&mut first).is_ready());
        assert!(poll(&mut Box::pin(second.wait())).is_ready());
    }

    #[test]
    fn the_registry_holds_no_entry_without_a_registered_stream() {
        let registry = Arc::new(WakeRegistry::default());
        registry.ready(&key("a"), 1);
        assert!(registry.state().keys.is_empty());
        let mut wait = Box::pin(stream(&registry, &["a"]).wait());
        registry.ready(
            &WakeKey {
                tenant_id: TenantId::new(Uuid::from_u128(3)),
                ..key("a")
            },
            1,
        );
        registry.ready(
            &WakeKey {
                namespace_id: NamespaceId::new(Uuid::from_u128(4)),
                ..key("a")
            },
            1,
        );
        registry.ready(&key("b"), 1);
        assert!(poll(&mut wait).is_pending());
        drop(wait);
        assert!(registry.state().keys.is_empty());
    }
}
