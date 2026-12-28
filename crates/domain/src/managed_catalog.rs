//! Revision and pin rules shared by database connections and integration resources.
//! The store locks the head and scopes a receipt by tenant, namespace, actor and request id.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CatalogStatus {
    Active,
    Paused,
    Deleted,
}

impl CatalogStatus {
    /// A tombstone is final. Replays use their receipt instead of applying a transition.
    pub const fn transition_to(self, requested: Self) -> Result<(), CatalogError> {
        match (self, requested) {
            (Self::Deleted, _) => Err(CatalogError::Missing),
            (Self::Active | Self::Paused, Self::Active | Self::Paused | Self::Deleted) => Ok(()),
        }
    }

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Active => "ACTIVE",
            Self::Paused => "PAUSED",
            Self::Deleted => "DELETED",
        }
    }

    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "ACTIVE" => Some(Self::Active),
            "PAUSED" => Some(Self::Paused),
            "DELETED" => Some(Self::Deleted),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum CatalogError {
    #[error("catalog entry is unavailable")]
    Missing,
    #[error("catalog revision changed")]
    Stale(u32),
    #[error("catalog revision limit reached")]
    Limit,
    #[error("request id was used by a different write")]
    Reused,
}

/// Compute the next immutable revision. A tombstone cannot be written over, even by another
/// delete. Deletion of a live entry remains possible at the normal revision ceiling.
pub fn next_revision(
    head: Option<(u32, CatalogStatus)>,
    expected: u32,
    requested: CatalogStatus,
) -> Result<u32, CatalogError> {
    let revision = match head {
        Some((revision, status)) => {
            status.transition_to(requested)?;
            revision
        }
        None => 0,
    };
    if revision != expected {
        return Err(CatalogError::Stale(revision));
    }
    if head.is_none() && requested == CatalogStatus::Deleted {
        return Err(CatalogError::Missing);
    }
    if revision >= 1_000 && requested != CatalogStatus::Deleted {
        return Err(CatalogError::Limit);
    }
    revision.checked_add(1).ok_or(CatalogError::Limit)
}

/// A replay compares the original predecessor and the entire canonical body (name, settings
/// and requested status) before consulting current visibility. The head may have advanced.
pub fn replay_revision(
    stored: u32,
    expected: u32,
    same_body: bool,
    current: CatalogStatus,
) -> Result<u32, CatalogError> {
    if !same_body || expected.checked_add(1) != Some(stored) {
        return Err(CatalogError::Reused);
    }
    if current == CatalogStatus::Deleted {
        return Err(CatalogError::Missing);
    }
    Ok(stored)
}

/// An explicit revision and a run's durable pin are independent constraints on resolution.
pub fn matches_pin<Id: Eq>(
    admitted: Option<(Id, i32)>,
    requested: Option<u32>,
    resolved: (Id, i32),
) -> bool {
    resolved.1 > 0
        && admitted.is_none_or(|pin| pin == resolved)
        && requested.is_none_or(|revision| u32::try_from(resolved.1) == Ok(revision))
}
