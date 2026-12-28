//! Shared wake configuration for the API and the execution engine.
use crate::config::{ConfigError, Environment, Lookup, flag, flag_or};
use sagat_application::worker::wake::{CommitWake, WakePublisher, WakeRegistry};
use sagat_infra_nats::{NatsWake, NatsWakeAuth, NatsWakeConfig};
use sagat_infra_postgres::PgRunStore;
use std::sync::Arc;
use uuid::Uuid;

#[derive(Clone, Debug, Default)]
pub struct Settings {
    pub enabled: bool,
    remote: Option<NatsWakeConfig>,
}

impl Settings {
    /// Read the separate credentials only for an explicitly selected NATS transport.
    ///
    /// # Errors
    /// Reject invalid flags and sharing the outbox identity.
    pub fn read(get: Lookup<'_>, env: Environment) -> Result<Self, ConfigError> {
        let enabled = flag(get, "SAGAT_WAKE")?;
        let local = Self {
            enabled,
            remote: None,
        };
        let value = |name| {
            get(name)
                .map(|v| v.trim().to_owned())
                .filter(|v| !v.is_empty())
        };
        if !enabled || value("SAGAT_EVENT_TRANSPORT").as_deref() != Some("nats") {
            return Ok(local);
        }
        let Some(url) = value("SAGAT_NATS_URL") else {
            return Ok(local);
        };
        let dev = env == Environment::Dev;
        let auth = if let Some(path) = value("SAGAT_NATS_WAKE_CREDENTIALS_FILE") {
            if value("SAGAT_NATS_CREDENTIALS_FILE").as_ref() == Some(&path) {
                return Err(ConfigError::Invalid {
                    name: "SAGAT_NATS_WAKE_CREDENTIALS_FILE",
                    reason: "use a dedicated wake identity".into(),
                });
            }
            NatsWakeAuth::CredentialsFile(path)
        } else if dev {
            let (Some(username), Some(password)) = (
                value("SAGAT_NATS_WAKE_USER"),
                get("SAGAT_NATS_WAKE_PASSWORD"),
            ) else {
                return Ok(local);
            };
            NatsWakeAuth::UserPassword { username, password }
        } else {
            return Ok(local);
        };
        let mut remote = NatsWakeConfig::new(url, auth, [0; 16]);
        remote.require_tls = flag_or(get, "SAGAT_NATS_REQUIRE_TLS", !dev)?;
        remote.verify_anonymous_auth = !dev;
        Ok(Self {
            enabled,
            remote: Some(remote),
        })
    }

    /// Attach the same post-commit sink to every clone of the process store.
    ///
    /// # Errors
    /// Reject invalid local configuration before starting any network work.
    pub fn attach(
        &self,
        store: PgRunStore,
        instance: Uuid,
        registry: Arc<WakeRegistry>,
        subscribe: bool,
    ) -> Result<(PgRunStore, Option<Arc<NatsWake>>), crate::RunError> {
        if !self.enabled {
            return Ok((store, None));
        }
        let transport = if let Some(mut config) = self.remote.clone() {
            config.instance_id = *instance.as_bytes();
            Some(
                NatsWake::connect(config, registry.clone(), subscribe)
                    .map_err(|_| crate::RunError::Refused("invalid NATS wake configuration"))?,
            )
        } else {
            metrics::counter!("worker_wake_transport_total", "outcome"=>"local_only").increment(1);
            tracing::info!("worker wake is local only, no dedicated NATS transport configured");
            None
        };
        let publisher = transport.clone().map(|p| p as Arc<dyn WakePublisher>);
        let store = store.with_wake_sink(Arc::new(CommitWake {
            registry,
            publisher,
        }));
        Ok((store, transport))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_dedicated_nats_identity_can_leave_the_process() {
        let get = |k: &str| match k {
            "SAGAT_WAKE" => Some("true".into()),
            "SAGAT_EVENT_TRANSPORT" => Some("nats".into()),
            "SAGAT_NATS_URL" => Some("nats://broker:4222".into()),
            "SAGAT_NATS_CREDENTIALS_FILE" => Some("outbox.creds".into()),
            _ => None,
        };
        assert!(
            Settings::read(&get, Environment::Prod)
                .expect("local")
                .remote
                .is_none()
        );
        for transport in ["redis", "none"] {
            let other = |k: &str| match k {
                "SAGAT_EVENT_TRANSPORT" => Some(transport.to_owned()),
                "SAGAT_NATS_WAKE_CREDENTIALS_FILE" => Some("wake.creds".into()),
                _ => get(k),
            };
            assert!(
                Settings::read(&other, Environment::Prod)
                    .expect("other")
                    .remote
                    .is_none()
            );
        }
        let authenticated = |k: &str| match k {
            "SAGAT_NATS_WAKE_CREDENTIALS_FILE" => Some("wake.creds".into()),
            _ => get(k),
        };
        let remote = Settings::read(&authenticated, Environment::Prod)
            .expect("valid")
            .remote
            .expect("cross-process");
        assert!(remote.verify_anonymous_auth && remote.require_tls);
        assert!(!format!("{remote:?}").contains("wake.creds"));
        let same = |k: &str| match k {
            "SAGAT_NATS_WAKE_CREDENTIALS_FILE" => Some("outbox.creds".into()),
            _ => get(k),
        };
        assert!(Settings::read(&same, Environment::Prod).is_err());
    }
}
