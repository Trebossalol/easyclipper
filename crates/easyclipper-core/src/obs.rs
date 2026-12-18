//! OBS WebSocket v5 session helpers (connect, replay save, last path).

use std::{path::PathBuf, time::Duration};

use futures_util::StreamExt;
use obws::{
    Client,
    client::{ConnectConfig, DEFAULT_BROADCAST_CAPACITY, DEFAULT_CONNECT_TIMEOUT},
    error::Error as ObwsError,
    events::Event,
    requests::EventSubscription,
};
use thiserror::Error;
use tokio::time::Instant;
use tracing::{debug, info, warn};

use crate::{DEFAULT_OBS_HOST, DEFAULT_OBS_PORT};

/// Connection settings for obs-websocket.
#[derive(Debug, Clone)]
pub struct ObsEndpoint {
    pub host: String,
    pub port: u16,
    pub password: Option<String>,
    pub connect_timeout: Duration,
}

impl Default for ObsEndpoint {
    fn default() -> Self {
        Self {
            host: DEFAULT_OBS_HOST.to_string(),
            port: DEFAULT_OBS_PORT,
            password: None,
            connect_timeout: Duration::from_secs(3),
        }
    }
}

#[derive(Debug, Error)]
pub enum ObsConnectError {
    #[error(
        "OBS WebSocket unavailable at {host}:{port} — is OBS running with WebSocket enabled? ({source})"
    )]
    Unavailable {
        host: String,
        port: u16,
        #[source]
        source: ObwsError,
    },
    #[error("OBS WebSocket error: {0}")]
    Protocol(#[from] ObwsError),
    #[error("replay buffer is not active — enable Replay Buffer in OBS before clipping")]
    ReplayInactive,
    #[error("OBS did not report a replay file path within {0:?}")]
    ReplayPathTimeout(Duration),
    #[error("OBS reported an empty replay file path")]
    EmptyReplayPath,
}

/// Lightweight live status for chrome / tray (not the clip hot path).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ObsLiveStatus {
    pub connected: bool,
    pub replay_active: Option<bool>,
    pub error: Option<String>,
}

impl ObsLiveStatus {
    pub fn disconnected(error: impl Into<String>) -> Self {
        Self {
            connected: false,
            replay_active: None,
            error: Some(error.into()),
        }
    }

    pub fn label(&self) -> String {
        if !self.connected {
            return "OBS getrennt".into();
        }
        match self.replay_active {
            Some(false) => "Puffer aus".into(),
            _ => "OBS verbunden".into(),
        }
    }
}

/// Probe OBS WebSocket connectivity + replay-buffer active flag.
pub async fn probe_obs_status(endpoint: ObsEndpoint) -> ObsLiveStatus {
    match ObsSession::connect(endpoint).await {
        Ok(session) => {
            let replay_active = session.replay_active().await.ok();
            ObsLiveStatus {
                connected: true,
                replay_active,
                error: None,
            }
        }
        Err(err) => ObsLiveStatus::disconnected(err.to_string()),
    }
}

/// Connected OBS session used by the clip pipeline.
pub struct ObsSession {
    client: Client,
    endpoint: ObsEndpoint,
}

impl ObsSession {
    /// Connect with OUTPUTS event subscription (for `ReplayBufferSaved`).
    pub async fn connect(endpoint: ObsEndpoint) -> Result<Self, ObsConnectError> {
        let password = endpoint.password.clone();
        let config = ConnectConfig {
            host: endpoint.host.as_str(),
            port: endpoint.port,
            password: password.as_deref(),
            event_subscriptions: Some(EventSubscription::OUTPUTS),
            broadcast_capacity: DEFAULT_BROADCAST_CAPACITY,
            connect_timeout: endpoint.connect_timeout.min(DEFAULT_CONNECT_TIMEOUT),
            dangerous: None,
        };

        let client = Client::connect_with_config(config)
            .await
            .map_err(|source| ObsConnectError::Unavailable {
                host: endpoint.host.clone(),
                port: endpoint.port,
                source,
            })?;

        info!(
            host = %endpoint.host,
            port = endpoint.port,
            "connected to OBS WebSocket"
        );

        Ok(Self { client, endpoint })
    }

    pub fn endpoint(&self) -> &ObsEndpoint {
        &self.endpoint
    }

    /// Whether the replay buffer output is currently active.
    pub async fn replay_active(&self) -> Result<bool, ObsConnectError> {
        Ok(self.client.replay_buffer().status().await?)
    }

    /// Switch the current program scene by name (no-op if empty / missing).
    pub async fn set_current_scene(&self, scene_name: &str) -> Result<(), ObsConnectError> {
        let name = scene_name.trim();
        if name.is_empty() {
            return Ok(());
        }
        use obws::requests::scenes::SceneId;
        self.client
            .scenes()
            .set_current_program_scene(SceneId::Name(name))
            .await?;
        Ok(())
    }

    /// Push OBS Replay Buffer max seconds (`RecRBTime`) when configured.
    pub async fn set_replay_seconds(&self, seconds: Option<u32>) -> Result<(), ObsConnectError> {
        let Some(seconds) = seconds else {
            return Ok(());
        };
        use obws::requests::profiles::SetParameter;
        let value = seconds.to_string();
        // OBS stores RecRBTime as a profile parameter (Simple/Advanced output).
        self.client
            .profiles()
            .set_parameter(SetParameter {
                category: "SimpleOutput",
                name: "RecRBTime",
                value: Some(&value),
            })
            .await?;
        Ok(())
    }

    /// Apply optional scene + replay duration from config after connect.
    pub async fn apply_config_hooks(
        &self,
        scene: &str,
        replay_seconds: Option<u32>,
    ) -> Result<(), ObsConnectError> {
        self.set_current_scene(scene).await?;
        self.set_replay_seconds(replay_seconds).await?;
        Ok(())
    }

    /// Ensure the replay buffer is running.
    pub async fn ensure_replay_active(&self) -> Result<(), ObsConnectError> {
        if self.replay_active().await? {
            return Ok(());
        }
        Err(ObsConnectError::ReplayInactive)
    }

    /// Trigger `SaveReplayBuffer` and resolve the saved file path.
    ///
    /// Prefers the `ReplayBufferSaved` event; falls back to polling
    /// `GetLastReplayBufferReplay`.
    pub async fn save_replay_and_get_path(
        &self,
        overall_timeout: Duration,
    ) -> Result<PathBuf, ObsConnectError> {
        self.ensure_replay_active().await?;

        let mut events = self.client.events()?;
        let before = Instant::now();

        // Snapshot previous path so polling can detect a change.
        let previous = self
            .client
            .replay_buffer()
            .last_replay()
            .await
            .unwrap_or_default();

        self.client.replay_buffer().save().await?;
        debug!("SaveReplayBuffer requested");

        let deadline = before + overall_timeout;
        let poll_every = Duration::from_millis(100);

        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(ObsConnectError::ReplayPathTimeout(overall_timeout));
            }

            let wait = remaining.min(poll_every);
            tokio::select! {
                biased;
                event = events.next() => {
                    match event {
                        Some(Event::ReplayBufferSaved { path }) => {
                            if path.as_os_str().is_empty() {
                                return Err(ObsConnectError::EmptyReplayPath);
                            }
                            info!(path = %path.display(), "ReplayBufferSaved event");
                            return Ok(path);
                        }
                        Some(_) => {
                            // Ignore non-save output events while waiting.
                        }
                        None => {
                            warn!("OBS event stream ended; continuing with poll fallback");
                        }
                    }
                }
                _ = tokio::time::sleep(wait) => {
                    match self.client.replay_buffer().last_replay().await {
                        Ok(path) if !path.is_empty() && path != previous => {
                            let pb = PathBuf::from(&path);
                            info!(path = %pb.display(), "GetLastReplayBufferReplay path changed");
                            return Ok(pb);
                        }
                        Ok(_) => {}
                        Err(err) => {
                            debug!(error = %err, "last_replay poll failed");
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod status_tests {
    use super::ObsLiveStatus;

    #[test]
    fn live_status_labels() {
        assert_eq!(ObsLiveStatus::default().label(), "OBS getrennt");
        assert_eq!(
            ObsLiveStatus {
                connected: true,
                replay_active: Some(true),
                error: None,
            }
            .label(),
            "OBS verbunden"
        );
        assert_eq!(
            ObsLiveStatus {
                connected: true,
                replay_active: Some(false),
                error: None,
            }
            .label(),
            "Puffer aus"
        );
    }
}

