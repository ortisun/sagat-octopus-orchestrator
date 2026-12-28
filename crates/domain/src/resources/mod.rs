//! Integration resources and their finite, provider-independent rules (feature 021).
//!
//! Provider clients, wire documents and schema parsing belong outside the domain. This module
//! owns the closed platform catalog, lifecycle, operation semantics and safe failure vocabulary.

pub mod catalog;
pub mod failure;
pub mod operations;

uuid_id!(
    /// Stable identity of a namespace-scoped integration resource.
    ResourceId
);

/// Hard limits for one resource revision. Deployment and namespace policy may only lower them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResourceLimits {
    concurrency: u16,
    deadline_ms: u32,
    connect_deadline_ms: u32,
}

impl ResourceLimits {
    pub const MAX_CONCURRENCY: u16 = 32;
    pub const MAX_DEADLINE_MS: u32 = 120_000;
    pub const MAX_CONNECT_DEADLINE_MS: u32 = 10_000;

    /// Builds validated limits.
    ///
    /// # Errors
    /// Returns [`ResourceError::InvalidLimits`] when a value is zero or above its hard ceiling.
    pub const fn new(
        concurrency: u16,
        deadline_ms: u32,
        connect_deadline_ms: u32,
    ) -> Result<Self, ResourceError> {
        if concurrency == 0
            || concurrency > Self::MAX_CONCURRENCY
            || deadline_ms == 0
            || deadline_ms > Self::MAX_DEADLINE_MS
            || connect_deadline_ms == 0
            || connect_deadline_ms > Self::MAX_CONNECT_DEADLINE_MS
        {
            return Err(ResourceError::InvalidLimits);
        }
        Ok(Self {
            concurrency,
            deadline_ms,
            connect_deadline_ms,
        })
    }

    #[must_use]
    pub const fn concurrency(self) -> u16 {
        self.concurrency
    }

    #[must_use]
    pub const fn deadline_ms(self) -> u32 {
        self.deadline_ms
    }

    #[must_use]
    pub const fn connect_deadline_ms(self) -> u32 {
        self.connect_deadline_ms
    }
}

impl Default for ResourceLimits {
    fn default() -> Self {
        Self {
            concurrency: 8,
            deadline_ms: 30_000,
            connect_deadline_ms: 5_000,
        }
    }
}

/// A resource's durable lifecycle. Deletion is a terminal tombstone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ResourceStatus {
    Active,
    Paused,
    Deleted,
}

impl ResourceStatus {
    /// Checks a requested lifecycle transition without performing persistence.
    ///
    /// # Errors
    /// Returns [`ResourceError::DeletedResourceIsTerminal`] when a tombstone would be revived.
    pub const fn transition_to(self, next: Self) -> Result<(), ResourceError> {
        if matches!(self, Self::Deleted) && !matches!(next, Self::Deleted) {
            Err(ResourceError::DeletedResourceIsTerminal)
        } else {
            Ok(())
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
}

/// Closed, value-free resource validation errors. API adapters map these to stable reasons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ResourceError {
    #[error("resource settings must not contain credentials")]
    CredentialInSettings,
    #[error("resource limits must be positive and within platform ceilings")]
    InvalidLimits,
    #[error("a deleted resource is a terminal tombstone")]
    DeletedResourceIsTerminal,
}
