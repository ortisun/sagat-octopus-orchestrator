//! A server-owned turn within one namespace (designs 038 and 052).
//! Rotate the eligible window only. A lone poll keeps scan order until the process
//! observes contention, and always when spreading is disabled. Requirements
//! 052-041 and 052-042 refine Requirement 038-004. The turn changes the
//! starting point only. Eligibility and lease authority stay with the claim.

use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use sagat_domain::execution::RunId;
use sagat_domain::identity::{NamespaceId, TenantId};

use crate::instances::PollRank;

type Key = (TenantId, NamespaceId);
const RECENT: Duration = Duration::from_secs(1);
const MAX_RECENT: usize = 10_000;

#[derive(Debug, Default)]
struct Contention {
    latest: HashMap<Key, Instant>,
    order: BTreeSet<(Instant, Key)>,
}

impl Contention {
    fn expire(&mut self, now: Instant) {
        while let Some(&(at, key)) = self.order.first() {
            if self.order.len() <= MAX_RECENT && now.saturating_duration_since(at) < RECENT {
                break;
            }
            self.order.pop_first();
            self.latest.remove(&key);
        }
    }

    fn record(&mut self, key: Key, now: Instant) {
        if let Some(old) = self.latest.insert(key, now) {
            self.order.remove(&(old, key));
        }
        self.order.insert((now, key));
        self.expire(now);
    }
}

type SessionKey = (TenantId, NamespaceId, uuid::Uuid);

/// A one-use hint for the second scan only. The first scan always sees the head.
#[derive(Default)]
struct DeferredWalks {
    entries: HashMap<SessionKey, (Instant, Vec<RunId>)>,
    order: BTreeSet<(Instant, SessionKey)>,
}

impl DeferredWalks {
    fn take(&mut self, key: SessionKey, now: Instant, ttl: Duration) -> Vec<RunId> {
        while let Some(&(when, oldest)) = self.order.first() {
            if now.saturating_duration_since(when) < ttl {
                break;
            }
            self.order.pop_first();
            self.entries.remove(&oldest);
        }
        let Some((when, runs)) = self.entries.remove(&key) else {
            return Vec::new();
        };
        self.order.remove(&(when, key));
        runs
    }

    fn remember(&mut self, key: SessionKey, runs: Vec<RunId>, now: Instant) {
        if runs.len() > 64 {
            return;
        }
        if let Some((previous, _)) = self.entries.insert(key, (now, runs)) {
            self.order.remove(&(previous, key));
        }
        self.order.insert((now, key));
        if self.entries.len() > MAX_RECENT
            && let Some((_, oldest)) = self.order.pop_first()
        {
            self.entries.remove(&oldest);
        }
    }
}

#[derive(Debug)]
struct Round {
    count: usize,
    decided: Instant,
    position: Option<(usize, usize)>,
}

struct Spread {
    rank: Arc<PollRank>,
    recent: Mutex<Contention>,
    now: Box<dyn Fn() -> Instant + Send + Sync>,
}

#[derive(Default)]
pub(super) struct PollsInFlight {
    rounds: Mutex<HashMap<Key, Round>>,
    spread: Option<Spread>,
    deferred: Mutex<DeferredWalks>,
}

pub(super) struct PollTurn {
    polls: Arc<PollsInFlight>,
    key: Key,
    ahead: usize,
    position: Option<(usize, usize)>,
}

impl PollsInFlight {
    pub(super) fn spread(
        rank: Arc<PollRank>,
        now: impl Fn() -> Instant + Send + Sync + 'static,
    ) -> Self {
        Self {
            spread: Some(Spread {
                rank,
                recent: Mutex::default(),
                now: Box::new(now),
            }),
            ..Self::default()
        }
    }

    pub(super) fn enter(self: &Arc<Self>, tenant: TenantId, namespace: NamespaceId) -> PollTurn {
        self.enter_at((tenant, namespace), self.now())
    }

    fn now(&self) -> Instant {
        self.spread
            .as_ref()
            .map_or_else(Instant::now, |spread| (spread.now)())
    }

    fn enter_at(self: &Arc<Self>, key: Key, now: Instant) -> PollTurn {
        let mut rounds = self.rounds.lock().unwrap_or_else(PoisonError::into_inner);
        let round = rounds.entry(key).or_insert(Round {
            count: 0,
            decided: now,
            position: None,
        });
        if let Some(Spread { rank, recent, .. }) = &self.spread
            && (round.count == 0 || now.saturating_duration_since(round.decided) >= RECENT)
        {
            let mut recent = recent.lock().unwrap_or_else(PoisonError::into_inner);
            recent.expire(now);
            round.position = if recent.latest.contains_key(&key) {
                rank.current(now)
            } else {
                None
            };
            round.decided = now;
        }
        let ahead = round.count;
        round.count += 1;
        PollTurn {
            polls: Arc::clone(self),
            key,
            ahead,
            position: round.position,
        }
    }
}

impl PollTurn {
    pub(super) fn previous_walk(&self, session: uuid::Uuid, idle: Duration) -> Vec<RunId> {
        let key = (self.key.0, self.key.1, session);
        let ttl = idle.saturating_mul(2).max(RECENT);
        let now = self.polls.now();
        self.polls
            .deferred
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take(key, now, ttl)
    }

    pub(super) fn defer(&self, session: uuid::Uuid, runs: Vec<RunId>) {
        let key = (self.key.0, self.key.1, session);
        let now = self.polls.now();
        self.polls
            .deferred
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remember(key, runs, now);
    }

    pub(super) fn contended(&self) {
        if let Some(spread) = &self.polls.spread {
            spread
                .recent
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .record(self.key, (spread.now)());
        }
    }

    pub(super) fn rotate<T>(&self, candidates: &mut [T], wanted: usize) -> bool {
        let offset = self
            .position
            .map_or(0, |(rank, count)| rank * candidates.len() / count);
        if !candidates.is_empty() {
            let start = self.ahead.saturating_mul(wanted).saturating_add(offset) % candidates.len();
            candidates.rotate_left(start);
        }
        offset != 0
    }
}

impl Drop for PollTurn {
    fn drop(&mut self) {
        let mut rounds = self
            .polls
            .rounds
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(round) = rounds.get_mut(&self.key) {
            round.count -= 1;
            if round.count == 0 {
                rounds.remove(&self.key);
            }
        }
    }
}

/// Sessions that have received the short unary hint during the current idle interval.
#[derive(Debug, Default)]
pub(super) struct FastRetries(Mutex<RetryLog>);

#[derive(Debug, Default)]
struct RetryLog {
    sessions: std::collections::HashSet<uuid::Uuid>,
    sent: std::collections::VecDeque<(std::time::Instant, uuid::Uuid)>,
}

impl FastRetries {
    pub(super) fn allow(
        &self,
        session: uuid::Uuid,
        now: std::time::Instant,
        idle: std::time::Duration,
    ) -> bool {
        let mut log = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        while let Some(&(then, id)) = log.sent.front() {
            if now.saturating_duration_since(then) < idle {
                break;
            }
            log.sent.pop_front();
            log.sessions.remove(&id);
        }
        if log.sessions.insert(session) {
            log.sent.push_back((now, session));
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn start_past<T>(candidates: &mut [T], ahead: usize, wanted: usize) {
        let polls = Arc::new(PollsInFlight::default());
        let mut turn = polls.enter(TenantId::generate(), NamespaceId::generate());
        turn.ahead = ahead;
        turn.rotate(candidates, wanted);
    }

    #[test]
    fn deferred_probes_are_scoped_consumed_and_expire() {
        let mut hints = DeferredWalks::default();
        let now = Instant::now();
        let key = (
            TenantId::generate(),
            NamespaceId::generate(),
            uuid::Uuid::new_v4(),
        );
        let run = sagat_domain::execution::RunId::generate();
        let ttl = Duration::from_secs(1);
        hints.remember(key, vec![run], now);
        for other in [
            (TenantId::generate(), key.1, key.2),
            (key.0, NamespaceId::generate(), key.2),
            (key.0, key.1, uuid::Uuid::new_v4()),
        ] {
            assert!(hints.take(other, now, ttl).is_empty());
        }
        assert_eq!(hints.take(key, now + ttl / 2, ttl), [run]);
        assert!(hints.take(key, now, ttl).is_empty());
        hints.remember(key, vec![run], now);
        assert!(hints.take(key, now + ttl, ttl).is_empty());
        hints.remember(key, vec![run; 65], now);
        assert!(hints.take(key, now, ttl).is_empty());
        for i in 0..=MAX_RECENT {
            hints.remember(
                (key.0, key.1, uuid::Uuid::from_u128(i as u128)),
                vec![run],
                now,
            );
        }
        assert_eq!(hints.entries.len(), MAX_RECENT);
        assert_eq!(hints.order.len(), MAX_RECENT);
        assert!(
            hints
                .take((key.0, key.1, uuid::Uuid::nil()), now, ttl)
                .is_empty()
        );
    }

    #[test]
    fn fast_retry_is_per_session_and_expires_after_one_idle_interval() {
        let log = FastRetries::default();
        let id = uuid::Uuid::new_v4();
        let now = std::time::Instant::now();
        let idle = std::time::Duration::from_millis(500);
        assert!(log.allow(id, now, idle));
        assert!(!log.allow(id, now + idle / 2, idle));
        assert!(log.allow(uuid::Uuid::new_v4(), now + idle / 2, idle));
        assert!(log.allow(id, now + idle, idle));
    }

    #[test]
    fn a_poll_alone_keeps_the_order_of_the_scan() {
        let mut candidates = [1, 2, 3, 4];
        start_past(&mut candidates, 0, 2);
        assert_eq!(candidates, [1, 2, 3, 4]);
    }

    #[test]
    fn a_poll_starts_past_what_the_polls_ahead_of_it_asked_for_and_removes_nothing() {
        let mut candidates = [1, 2, 3, 4, 5];
        start_past(&mut candidates, 1, 2);
        assert_eq!(candidates, [3, 4, 5, 1, 2]);
        let mut candidates = [1, 2, 3, 4, 5];
        start_past(&mut candidates, 3, 2);
        assert_eq!(candidates, [2, 3, 4, 5, 1], "wraps round the window");
        let mut empty: [u8; 0] = [];
        start_past(&mut empty, 4, 2);
    }

    #[test]
    fn turns_count_the_polls_in_flight_per_namespace_and_free_on_drop() {
        let polls = Arc::new(PollsInFlight::default());
        let tenant = TenantId::new(uuid::Uuid::new_v4());
        let (one, two) = (
            NamespaceId::new(uuid::Uuid::new_v4()),
            NamespaceId::new(uuid::Uuid::new_v4()),
        );
        let first = polls.enter(tenant, one);
        let second = polls.enter(tenant, one);
        let other = polls.enter(tenant, two);
        assert_eq!((first.ahead, second.ahead, other.ahead), (0, 1, 0));
        drop(first);
        drop(second);
        assert_eq!(
            polls.enter(tenant, one).ahead,
            0,
            "a namespace with nothing in flight starts at 0"
        );
        drop(other);
        assert!(
            polls.rounds.lock().unwrap().is_empty(),
            "nothing is kept for a namespace once its polls end"
        );
    }
    #[test]
    fn a_process_missing_from_the_registry_starts_at_offset_zero() {
        let now = Instant::now();
        let rank = PollRank::default();
        let engine = uuid::Uuid::from_u128(2);
        let peer = uuid::Uuid::from_u128(1);
        assert_eq!(rank.current(now), None);
        rank.update(now, engine, &[peer, engine]);
        assert_eq!(rank.current(now), Some((1, 2)));
        assert_eq!(rank.current(now + crate::instances::LIVENESS), None);
        rank.update(now, engine, &[peer]);
        assert_eq!(rank.current(now), None);
    }

    #[test]
    fn contention_expires_at_one_second_even_across_separate_rounds() {
        let start = Instant::now();
        let time = Arc::new(Mutex::new(start));
        let clock = Arc::clone(&time);
        let rank = Arc::new(PollRank::default());
        let ids = [1, 2].map(uuid::Uuid::from_u128);
        rank.update(start, ids[1], &ids);
        let polls = Arc::new(PollsInFlight::spread(rank, move || *clock.lock().unwrap()));
        let tenant = TenantId::generate();
        let namespace = NamespaceId::generate();
        let turn = polls.enter(tenant, namespace);
        assert_eq!(turn.position, None);
        let probe = start + Duration::from_secs(2);
        *time.lock().unwrap() = probe;
        turn.contended();
        drop(turn);

        *time.lock().unwrap() = probe + Duration::from_millis(999);
        assert_eq!(polls.enter(tenant, namespace).position, Some((1, 2)));
        *time.lock().unwrap() = probe + Duration::from_secs(1);
        assert_eq!(polls.enter(tenant, namespace).position, None);
    }

    #[test]
    fn polls_that_never_drain_decide_again_within_a_second() {
        let now = Instant::now();
        let rank = Arc::new(PollRank::default());
        let ids = [1, 2, 3].map(uuid::Uuid::from_u128);
        rank.update(now, ids[1], &ids);
        let polls = Arc::new(PollsInFlight::spread(rank, Instant::now));
        let key = (TenantId::generate(), NamespaceId::generate());
        let first = polls.enter_at(key, now);
        let recent = &polls.spread.as_ref().unwrap().recent;
        recent.lock().unwrap().record(key, now + RECENT / 2);
        let second = polls.enter_at(key, now + RECENT / 2);
        assert_eq!(second.position, None);
        let third = polls.enter_at(key, now + RECENT);
        assert_eq!(third.position, Some((1, 3)));
        let mut candidates = [0, 1, 2, 3, 4, 5, 6, 7];
        assert!(third.rotate(&mut candidates, 1));
        assert_eq!(candidates[0], 4, "two local turns plus floor(8/3)");
        assert_eq!(
            polls
                .enter_at((TenantId::generate(), key.1), now + RECENT)
                .position,
            None
        );
        assert_eq!(polls.enter_at(key, now + 2 * RECENT).position, None);
        drop((first, second, third));
        assert!(polls.rounds.lock().unwrap().is_empty());
    }

    #[test]
    fn the_contended_map_drops_its_oldest_entry_past_ten_thousand() {
        let now = Instant::now();
        let mut recent = Contention::default();
        let tenant = TenantId::generate();
        let key = |n| (tenant, NamespaceId::new(uuid::Uuid::from_u128(n)));
        for n in 0..10_000 {
            recent.record(
                key(n),
                now + Duration::from_nanos(u64::try_from(n).unwrap()),
            );
        }
        recent.record(key(0), now + RECENT / 4);
        recent.record(key(10_000), now + RECENT / 2);
        assert!(recent.latest.contains_key(&key(0)));
        assert!(!recent.latest.contains_key(&key(1)));
        assert_eq!(recent.order.len(), 10_000);
        recent.expire(now + 2 * RECENT);
        assert!(recent.latest.is_empty() && recent.order.is_empty());
    }
}
