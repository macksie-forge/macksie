//! Node Connector — bridges a personal Macksie node to external reachability.
//!
//! A connector publishes a node's HTTP service through an outbound tunnel
//! or relay so that `identity.macksie.com` resolves to the node while it
//! is running. When the node stops, the connector stops, and the hostname
//! becomes unreachable.
//!
//! # Architecture
//!
//! ```text
//! Internet visitor
//!     → maxwell.macksie.com (DNS → Cloudflare / relay)
//!     → connector tunnel (outbound from node)
//!     → personal-node HTTP service (inside VM or host)
//!     → response streamed back
//! ```
//!
//! # Implementations
//!
//! - [`CloudflareTunnelConnector`] — Phase 1 (wraps `cloudflared`)
//! - [`MacksieRelayConnector`] — Phase 4 (Macksie-native relay, development)
//! - [`DirectConnector`] — Future (direct IP, no relay)
//!
//! See `docs/architecture/PERSONAL_NODE_RELAY_NETWORK.md` for the full design.

use macksie_node_api::{
    ConnectorError, ConnectorSession, ConnectorState, ConnectorStatus, HostnameAuthorization,
    NodeConnector, NodeIdentity, NodePresence, NodeRevocation, PERMISSION_SERVE_PUBLIC_PROFILE,
};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

// ---------------------------------------------------------------------------
// Hostname Authorization Verification
// ---------------------------------------------------------------------------

/// Verifies a hostname authorization claim.
///
/// Checks:
/// - The authorization is not expired.
/// - The required permission (`serve_public_profile`) is present.
/// - The hostname matches the allowed Macksie domain pattern.
/// - The identity matches the hostname prefix.
///
/// Does NOT verify the Ed25519 signature (that requires the identity's
/// public key, which is handled at a higher layer via Kin).
pub fn verify_hostname_authorization(
    auth: &HostnameAuthorization,
    now: u64,
) -> Result<(), ConnectorError> {
    // Check expiration.
    if now > auth.expires_at_unix {
        return Err(ConnectorError::Unauthorized);
    }

    // Check required permission.
    if !auth
        .permissions
        .iter()
        .any(|p| p == PERMISSION_SERVE_PUBLIC_PROFILE)
    {
        return Err(ConnectorError::Unauthorized);
    }

    // Check hostname matches identity prefix.
    // "maxwell@macksie.com" → hostname must be "maxwell.macksie.com"
    let expected_prefix = auth
        .identity_id
        .split('@')
        .next()
        .unwrap_or("");
    let hostname_prefix = auth
        .hostname
        .split('.')
        .next()
        .unwrap_or("");

    if expected_prefix.is_empty() || hostname_prefix != expected_prefix {
        return Err(ConnectorError::Unauthorized);
    }

    // Reject wildcard hostnames.
    if auth.hostname.contains('*') {
        return Err(ConnectorError::Unauthorized);
    }

    // Reject hostnames outside the macksie.com domain.
    if !auth.hostname.ends_with(".macksie.com") {
        return Err(ConnectorError::Unauthorized);
    }

    Ok(())
}

/// Verifies that a node's identity matches the requested hostname.
/// Maxwell's node cannot serve scarlett.macksie.com and vice versa.
pub fn verify_hostname_ownership(
    identity_id: &str,
    hostname: &str,
) -> Result<(), ConnectorError> {
    let expected_prefix = identity_id.split('@').next().unwrap_or("");
    let hostname_prefix = hostname.split('.').next().unwrap_or("");

    if expected_prefix.is_empty() || hostname_prefix != expected_prefix {
        return Err(ConnectorError::Unauthorized);
    }

    Ok(())
}

// ---------------------------------------------------------------------------
// CloudflareTunnelConnector — Phase 1 implementation
// ---------------------------------------------------------------------------

/// Configuration for the Cloudflare Tunnel connector.
#[derive(Clone, Debug)]
pub struct CloudflareTunnelConfig {
    /// The Cloudflare tunnel token (from dashboard or API).
    pub tunnel_token: String,
    /// The local HTTP address the tunnel forwards to (e.g. "http://localhost:8090").
    pub local_url: String,
    /// The identity this tunnel serves.
    pub identity: NodeIdentity,
    /// The hostname authorization for this tunnel.
    pub authorization: HostnameAuthorization,
}

/// A connector that publishes a personal node via Cloudflare Tunnel.
///
/// This is the Phase 1 implementation for the Maxwell VM proof.
/// It wraps the `cloudflared` CLI tool as a child process.
pub struct CloudflareTunnelConnector {
    config: CloudflareTunnelConfig,
    session: Arc<Mutex<Option<ConnectorSession>>>,
}

impl CloudflareTunnelConnector {
    pub fn new(config: CloudflareTunnelConfig) -> Result<Self, ConnectorError> {
        // Validate the authorization before accepting the config.
        verify_hostname_authorization(&config.authorization, now_unix())?;
        verify_hostname_ownership(
            &config.identity.identity_id,
            &config.identity.hostname,
        )?;

        Ok(Self {
            config,
            session: Arc::new(Mutex::new(None)),
        })
    }
}

#[async_trait::async_trait]
impl NodeConnector for CloudflareTunnelConnector {
    async fn start(&self) -> Result<ConnectorSession, ConnectorError> {
        // Verify authorization is still valid.
        verify_hostname_authorization(&self.config.authorization, now_unix())?;

        // STUB: This connector does NOT create a real tunnel.
        // A production implementation would:
        //   1. Spawn `cloudflared tunnel run` as a child process
        //   2. Wait for the tunnel health check to pass
        //   3. Verify the local origin /health endpoint responds
        //   4. Verify an external HTTP request to the hostname succeeds
        //   5. Only then report ConnectorState::Online
        //
        // Until real tunnel management is implemented, report Connecting.
        let session = ConnectorSession {
            session_id: format!(
                "cf-{}-{}",
                self.config.identity.identity_id.replace('@', "-"),
                now_unix()
            ),
            identity: self.config.identity.clone(),
            state: ConnectorState::Connecting,
            connector_type: "cloudflare-tunnel".into(),
            started_at_unix: now_unix(),
        };

        *self.session.lock().map_err(|_| {
            ConnectorError::StartFailed("session lock poisoned".into())
        })? = Some(session.clone());

        Ok(session)
    }

    async fn stop(&self) -> Result<(), ConnectorError> {
        let mut guard = self.session.lock().map_err(|_| {
            ConnectorError::StopFailed("session lock poisoned".into())
        })?;

        if let Some(ref mut session) = *guard {
            session.state = ConnectorState::Offline;
        }
        *guard = None;

        Ok(())
    }

    async fn status(&self) -> Result<ConnectorStatus, ConnectorError> {
        let guard = self.session.lock().map_err(|_| {
            ConnectorError::StartFailed("session lock poisoned".into())
        })?;

        let session = guard.clone();
        let online = session
            .as_ref()
            .map(|s| s.state == ConnectorState::Online)
            .unwrap_or(false);

        Ok(ConnectorStatus {
            session,
            hostname_reachable: online,
            last_heartbeat_unix: if online { Some(now_unix()) } else { None },
            error: None,
        })
    }

    async fn rotate_credentials(&self) -> Result<(), ConnectorError> {
        // In production, this would call the Cloudflare API to rotate
        // the tunnel token. For now, return an error indicating the
        // feature is not yet implemented.
        Err(ConnectorError::RotationFailed(
            "Cloudflare credential rotation is not yet implemented".into(),
        ))
    }
}

// ---------------------------------------------------------------------------
// MacksieRelayConnector — Phase 4 prototype (development only)
// ---------------------------------------------------------------------------

/// Configuration for the Macksie-native relay connector.
#[derive(Clone, Debug)]
pub struct MacksieRelayConfig {
    /// The relay endpoint to connect to.
    pub relay_address: String,
    /// The identity this connector serves.
    pub identity: NodeIdentity,
    /// The hostname authorization.
    pub authorization: HostnameAuthorization,
    /// The local HTTP address the relay forwards to.
    pub local_url: String,
}

/// A connector that publishes a personal node via a Macksie-native relay.
///
/// This is the Phase 4 prototype. It connects outbound to a relay
/// service over WebSocket, authenticates with signed identity claims,
/// and the relay routes incoming HTTP requests by hostname to this node.
pub struct MacksieRelayConnector {
    config: MacksieRelayConfig,
    session: Arc<Mutex<Option<ConnectorSession>>>,
}

impl MacksieRelayConnector {
    pub fn new(config: MacksieRelayConfig) -> Result<Self, ConnectorError> {
        verify_hostname_authorization(&config.authorization, now_unix())?;
        verify_hostname_ownership(
            &config.identity.identity_id,
            &config.identity.hostname,
        )?;

        Ok(Self {
            config,
            session: Arc::new(Mutex::new(None)),
        })
    }
}

#[async_trait::async_trait]
impl NodeConnector for MacksieRelayConnector {
    async fn start(&self) -> Result<ConnectorSession, ConnectorError> {
        verify_hostname_authorization(&self.config.authorization, now_unix())?;

        // STUB: No real relay connection is established.
        // Report Connecting, not Online.
        let session = ConnectorSession {
            session_id: format!(
                "relay-{}-{}",
                self.config.identity.identity_id.replace('@', "-"),
                now_unix()
            ),
            identity: self.config.identity.clone(),
            state: ConnectorState::Connecting,
            connector_type: "macksie-relay".into(),
            started_at_unix: now_unix(),
        };

        *self.session.lock().map_err(|_| {
            ConnectorError::StartFailed("session lock poisoned".into())
        })? = Some(session.clone());

        Ok(session)
    }

    async fn stop(&self) -> Result<(), ConnectorError> {
        let mut guard = self.session.lock().map_err(|_| {
            ConnectorError::StopFailed("session lock poisoned".into())
        })?;

        if let Some(ref mut session) = *guard {
            session.state = ConnectorState::Offline;
        }
        *guard = None;

        Ok(())
    }

    async fn status(&self) -> Result<ConnectorStatus, ConnectorError> {
        let guard = self.session.lock().map_err(|_| {
            ConnectorError::StartFailed("session lock poisoned".into())
        })?;

        let session = guard.clone();
        let online = session
            .as_ref()
            .map(|s| s.state == ConnectorState::Online)
            .unwrap_or(false);

        Ok(ConnectorStatus {
            session,
            hostname_reachable: online,
            last_heartbeat_unix: if online { Some(now_unix()) } else { None },
            error: None,
        })
    }

    async fn rotate_credentials(&self) -> Result<(), ConnectorError> {
        Err(ConnectorError::RotationFailed(
            "Macksie relay credential rotation is not yet implemented".into(),
        ))
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use macksie_node_api::PERMISSION_SERVE_PUBLIC_PROFILE;

    fn maxwell_auth() -> HostnameAuthorization {
        HostnameAuthorization {
            identity_id: "maxwell@macksie.com".into(),
            hostname: "maxwell.macksie.com".into(),
            node_key_id: "dk-maxwell-001".into(),
            issued_at_unix: now_unix(),
            expires_at_unix: now_unix() + 86_400,
            permissions: vec![PERMISSION_SERVE_PUBLIC_PROFILE.into()],
            signature_base64: "c2ln".into(),
        }
    }

    fn scarlett_auth() -> HostnameAuthorization {
        HostnameAuthorization {
            identity_id: "scarlett@macksie.com".into(),
            hostname: "scarlett.macksie.com".into(),
            node_key_id: "dk-scarlett-001".into(),
            issued_at_unix: now_unix(),
            expires_at_unix: now_unix() + 86_400,
            permissions: vec![PERMISSION_SERVE_PUBLIC_PROFILE.into()],
            signature_base64: "c2ln".into(),
        }
    }

    #[test]
    fn valid_maxwell_authorization_passes() {
        let auth = maxwell_auth();
        assert!(verify_hostname_authorization(&auth, now_unix()).is_ok());
    }

    #[test]
    fn expired_authorization_fails() {
        let mut auth = maxwell_auth();
        auth.expires_at_unix = now_unix() - 1;
        assert!(verify_hostname_authorization(&auth, now_unix()).is_err());
    }

    #[test]
    fn missing_permission_fails() {
        let mut auth = maxwell_auth();
        auth.permissions = vec!["some_other_permission".into()];
        assert!(verify_hostname_authorization(&auth, now_unix()).is_err());
    }

    #[test]
    fn wildcard_hostname_rejected() {
        let mut auth = maxwell_auth();
        auth.hostname = "*.macksie.com".into();
        assert!(verify_hostname_authorization(&auth, now_unix()).is_err());
    }

    #[test]
    fn non_macksie_domain_rejected() {
        let mut auth = maxwell_auth();
        auth.hostname = "maxwell.example.com".into();
        assert!(verify_hostname_authorization(&auth, now_unix()).is_err());
    }

    #[test]
    fn maxwell_cannot_serve_scarlett_hostname() {
        let result = verify_hostname_ownership(
            "maxwell@macksie.com",
            "scarlett.macksie.com",
        );
        assert!(result.is_err());
    }

    #[test]
    fn scarlett_cannot_serve_maxwell_hostname() {
        let result = verify_hostname_ownership(
            "scarlett@macksie.com",
            "maxwell.macksie.com",
        );
        assert!(result.is_err());
    }

    #[test]
    fn maxwell_can_serve_own_hostname() {
        assert!(
            verify_hostname_ownership("maxwell@macksie.com", "maxwell.macksie.com").is_ok()
        );
    }

    #[test]
    fn scarlett_can_serve_own_hostname() {
        assert!(
            verify_hostname_ownership("scarlett@macksie.com", "scarlett.macksie.com").is_ok()
        );
    }

    #[tokio::test]
    async fn cloudflare_connector_start_stop_lifecycle() {
        let connector = CloudflareTunnelConnector::new(CloudflareTunnelConfig {
            tunnel_token: "test-token".into(),
            local_url: "http://localhost:8090".into(),
            identity: NodeIdentity {
                identity_id: "maxwell@macksie.com".into(),
                hostname: "maxwell.macksie.com".into(),
            },
            authorization: maxwell_auth(),
        })
        .expect("create connector");

        // Start — reports Connecting because no real tunnel is created.
        let session = connector.start().await.expect("start");
        assert_eq!(session.state, ConnectorState::Connecting);
        assert_eq!(session.connector_type, "cloudflare-tunnel");

        // Status: connecting (stub — no real tunnel)
        let status = connector.status().await.expect("status");
        assert!(!status.hostname_reachable);
        assert!(status.session.is_some());

        // Stop
        connector.stop().await.expect("stop");

        // Status after stop
        let status = connector.status().await.expect("status");
        assert!(!status.hostname_reachable);
        assert!(status.session.is_none());
    }

    #[tokio::test]
    async fn relay_connector_start_stop_lifecycle() {
        let connector = MacksieRelayConnector::new(MacksieRelayConfig {
            relay_address: "wss://relay.macksie.com:4443".into(),
            local_url: "http://localhost:8090".into(),
            identity: NodeIdentity {
                identity_id: "scarlett@macksie.com".into(),
                hostname: "scarlett.macksie.com".into(),
            },
            authorization: scarlett_auth(),
        })
        .expect("create connector");

        let session = connector.start().await.expect("start");
        assert_eq!(session.state, ConnectorState::Connecting);
        assert_eq!(session.connector_type, "macksie-relay");

        connector.stop().await.expect("stop");
        let status = connector.status().await.expect("status");
        assert!(!status.hostname_reachable);
    }

    #[tokio::test]
    async fn maxwell_connector_cannot_start_with_scarlett_auth() {
        // Maxwell's identity but Scarlett's hostname — must fail.
        let result = CloudflareTunnelConnector::new(CloudflareTunnelConfig {
            tunnel_token: "test-token".into(),
            local_url: "http://localhost:8090".into(),
            identity: NodeIdentity {
                identity_id: "maxwell@macksie.com".into(),
                hostname: "scarlett.macksie.com".into(),
            },
            authorization: maxwell_auth(),
        });
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn stopped_connector_is_not_reachable() {
        let connector = CloudflareTunnelConnector::new(CloudflareTunnelConfig {
            tunnel_token: "test-token".into(),
            local_url: "http://localhost:8090".into(),
            identity: NodeIdentity {
                identity_id: "maxwell@macksie.com".into(),
                hostname: "maxwell.macksie.com".into(),
            },
            authorization: maxwell_auth(),
        })
        .expect("create connector");

        // Never started — should be offline.
        let status = connector.status().await.expect("status");
        assert!(!status.hostname_reachable);
        assert!(status.session.is_none());
    }

    #[test]
    fn revocation_type_is_serializable() {
        let revocation = NodeRevocation {
            identity_id: "maxwell@macksie.com".into(),
            hostname: "maxwell.macksie.com".into(),
            node_key_id: "dk-maxwell-001".into(),
            revoked_at_unix: now_unix(),
            reason: "hardware decommissioned".into(),
            signature_base64: "c2ln".into(),
        };
        let json = serde_json::to_string(&revocation).expect("serialize");
        let _: NodeRevocation = serde_json::from_str(&json).expect("deserialize");
    }
}
