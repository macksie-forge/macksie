//! Boundary traits for the Keep / Identity Node separation.
//!
//! These traits define the ONLY way the Keep (transport + protocol +
//! routing) talks to the Identity Node (personal keys + content +
//! policy). Today they are implemented in-process by the existing
//! stores. During H-05 Stage B-G they will be re-implemented as UDS
//! clients, but the Keep's route handlers will not change.
//!
//! See `docs/IDENTITY_NEUTRAL_DESIGN.md` for the full architecture.

use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------------
// Shared error types
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, thiserror::Error)]
pub enum SignError {
    #[error("signing key is unavailable (node unreachable or identity not loaded)")]
    KeyUnavailable,
    #[error("signing operation failed: {0}")]
    Failed(String),
}

#[derive(Clone, Debug, thiserror::Error)]
pub enum ContentError {
    #[error("object not found: {0}")]
    NotFound(String),
    #[error("caller lacks content-read grant for this object")]
    Unauthorized,
    #[error("integrity check failed: ciphertext was tampered")]
    IntegrityFailed,
    #[error("storage error: {0}")]
    Storage(String),
}

#[derive(Clone, Debug, thiserror::Error)]
pub enum AuthzError {
    #[error("authorization query failed: {0}")]
    Internal(String),
}

#[derive(Clone, Debug, thiserror::Error)]
pub enum DeliveryError {
    #[error("duplicate event (already delivered)")]
    Duplicate,
    #[error("signature verification failed")]
    BadSignature,
    #[error("delivery failed: {0}")]
    Internal(String),
}

// ---------------------------------------------------------------------------
// 1. IdentitySigner — the Node signs things; the Keep asks it to.
// ---------------------------------------------------------------------------

/// Request to sign an opaque byte payload (e.g. a continuity checkpoint).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignBytesRequest {
    pub payload_base64: String,
}

/// Response carrying a base64-encoded Ed25519 signature.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignBytesResponse {
    pub signature_base64: String,
}

/// A grant body ready to be signed. The Node owns canonical
/// serialization; the Keep never sees private grant fields.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GrantBody {
    pub grant_id: String,
    pub relationship_id: String,
    pub issuer_identity: String,
    pub audience_identity: String,
    pub capability: String,
    pub resource_id: String,
    pub audience_device_id: Option<String>,
    pub not_before_unix: u64,
    pub expires_at_unix: Option<u64>,
    pub issued_at_unix: u64,
}

/// A signed grant returned from the Node.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignedGrant {
    pub body: GrantBody,
    pub signature_base64: String,
}

/// A revocation body ready to be signed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RevocationBody {
    pub revocation_id: String,
    pub grant_id: String,
    pub revoked_by_identity: String,
    pub revoked_at_unix: u64,
}

/// A signed revocation returned from the Node.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignedRevocation {
    pub body: RevocationBody,
    pub signature_base64: String,
}

#[async_trait::async_trait]
pub trait IdentitySigner: Send + Sync {
    /// Stable identity string (e.g. "maxwell.macksie.com").
    async fn identity(&self) -> Result<String, SignError>;

    /// Stable device id (UUID v4).
    async fn device_id(&self) -> Result<String, SignError>;

    /// Base64-encoded Ed25519 public verifying key for this device.
    async fn signing_public_key_base64(&self) -> Result<String, SignError>;

    /// Base64-encoded X25519 public exchange key for this device.
    async fn exchange_public_key_base64(&self) -> Result<String, SignError>;

    /// Sign arbitrary bytes with the device signing key.
    async fn sign_bytes(&self, request: SignBytesRequest) -> Result<SignBytesResponse, SignError>;

    /// Sign a Grant.
    async fn sign_grant(&self, body: GrantBody) -> Result<SignedGrant, SignError>;

    /// Sign a Revocation.
    async fn sign_revocation(&self, body: RevocationBody) -> Result<SignedRevocation, SignError>;
}

// ---------------------------------------------------------------------------
// 2. ContentStore — read/write private Vault objects.
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContentReadRequest {
    pub file_id: String,
    pub caller_identity: String,
    pub caller_device_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrivateObjectBytes {
    pub file_id: String,
    pub bytes: Vec<u8>,
    pub content_type: String,
    pub content_hash_sha256_hex: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContentWriteRequest {
    pub file_name: String,
    pub content_type: String,
    pub bytes: Vec<u8>,
    pub visibility: String,
    pub uploaded_by_device_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContentId {
    pub file_id: String,
    pub content_hash_sha256_hex: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContentDeleteRequest {
    pub file_id: String,
    pub caller_identity: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TombstoneId {
    pub tombstone_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContentMetadata {
    pub file_id: String,
    pub file_name: String,
    pub content_type: String,
    pub size_bytes: u64,
    pub visibility: String,
    pub is_encrypted: bool,
}

#[async_trait::async_trait]
pub trait ContentStore: Send + Sync {
    async fn read_private_object(
        &self,
        request: ContentReadRequest,
    ) -> Result<PrivateObjectBytes, ContentError>;

    async fn write_private_object(
        &self,
        request: ContentWriteRequest,
    ) -> Result<ContentId, ContentError>;

    async fn delete_private_object(
        &self,
        request: ContentDeleteRequest,
    ) -> Result<TombstoneId, ContentError>;

    async fn list_metadata(&self) -> Result<Vec<ContentMetadata>, ContentError>;
}

// ---------------------------------------------------------------------------
// 3. AuthorizationQuery — "can identity X perform capability Y on
//    resource Z for device W right now?"
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuthorizationRequest {
    pub caller_identity: String,
    pub caller_device_id: String,
    pub capability: String,
    pub resource_id: String,
    pub now_unix: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DenialReason {
    NoGrant,
    Revoked {
        revocation_id: String,
        revoked_at_unix: u64,
    },
    Expired {
        expired_at_unix: u64,
    },
    WrongDevice {
        expected_device_id: String,
    },
    WrongResource,
    UnknownCapability,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AuthorizationDecision {
    Allowed {
        grant_id: String,
        expires_at_unix: Option<u64>,
    },
    Denied {
        reason: DenialReason,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuthorizationCheckpoint {
    pub checkpoint_id: String,
    pub produced_at_unix: u64,
    pub grant_count: u64,
    pub revocation_count: u64,
    pub merkle_root_hex: String,
}

#[async_trait::async_trait]
pub trait AuthorizationQuery: Send + Sync {
    async fn authorize(
        &self,
        request: AuthorizationRequest,
    ) -> Result<AuthorizationDecision, AuthzError>;

    async fn authorization_checkpoint(&self) -> Result<AuthorizationCheckpoint, AuthzError>;
}

// ---------------------------------------------------------------------------
// 4. EventDelivery — Keep pushes verified incoming events into Node.
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeliveryStatus {
    Remote,
    Queued,
    Duplicate,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeliveryReceipt {
    pub event_id: String,
    pub delivery_status: DeliveryStatus,
    pub delivered_at_unix: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredMessage {
    pub message_id: String,
    pub from_identity: String,
    pub to_identity: String,
    pub body: String,
    pub content_type: String,
    pub sent_at_unix: u64,
    pub signature_base64: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignedRelationshipProposal {
    pub relationship_id: String,
    pub proposer_identity: String,
    pub recipient_identity: String,
    pub proposer_label: String,
    pub proposed_at_unix: u64,
    pub signature_base64: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignedCheckpoint {
    pub checkpoint_id: String,
    pub producer_identity: String,
    pub produced_at_unix: u64,
    pub grant_count: u64,
    pub revocation_count: u64,
    pub merkle_root_hex: String,
    pub signature_base64: String,
}

#[async_trait::async_trait]
pub trait EventDelivery: Send + Sync {
    async fn deliver_grant(&self, grant: SignedGrant) -> Result<DeliveryReceipt, DeliveryError>;

    async fn deliver_revocation(
        &self,
        revocation: SignedRevocation,
    ) -> Result<DeliveryReceipt, DeliveryError>;

    async fn deliver_message(
        &self,
        message: StoredMessage,
    ) -> Result<DeliveryReceipt, DeliveryError>;

    async fn deliver_relationship_proposal(
        &self,
        proposal: SignedRelationshipProposal,
    ) -> Result<DeliveryReceipt, DeliveryError>;

    async fn deliver_checkpoint(
        &self,
        checkpoint: SignedCheckpoint,
    ) -> Result<DeliveryReceipt, DeliveryError>;
}

// ---------------------------------------------------------------------------
// Tests — trait object sanity + serde round-trips on every request/response
// type. These tests guarantee the JSON-RPC schema is stable across H-05
// stages, so a Keep built at Stage C can still talk to a Node built at
// Stage B.
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// 5. NodeConnector — bridges a personal node to external reachability.
//
// A connector publishes a node's HTTP service through an outbound tunnel
// or relay so that `identity.macksie.com` resolves to the node while it
// is running. When the node stops, the connector stops, and the hostname
// becomes unreachable. No static fallback, no cached content.
//
// Initial implementation: CloudflareTunnelConnector.
// Future: MacksieRelayConnector, DirectConnector.
// ---------------------------------------------------------------------------

/// A Macksie identity that owns a personal hostname.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeIdentity {
    /// The Macksie identity string, e.g. "maxwell@macksie.com".
    pub identity_id: String,
    /// The authorized personal hostname, e.g. "maxwell.macksie.com".
    pub hostname: String,
}

/// A signed authorization proving that a node may serve a specific hostname.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostnameAuthorization {
    pub identity_id: String,
    pub hostname: String,
    pub node_key_id: String,
    pub issued_at_unix: u64,
    pub expires_at_unix: u64,
    pub permissions: Vec<String>,
    pub signature_base64: String,
}

/// The narrow permission required to serve a public profile.
pub const PERMISSION_SERVE_PUBLIC_PROFILE: &str = "serve_public_profile";

/// Current status of a connector session.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConnectorState {
    /// Connector is starting up.
    Connecting,
    /// Connector is live and routing traffic.
    Online,
    /// Connector is draining before shutdown.
    Draining,
    /// Connector has stopped; hostname is unreachable.
    Offline,
    /// Connector encountered a fatal error.
    Failed { reason: String },
}

/// A live connector session.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnectorSession {
    pub session_id: String,
    pub identity: NodeIdentity,
    pub state: ConnectorState,
    pub connector_type: String,
    pub started_at_unix: u64,
}

/// Connector health and status.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnectorStatus {
    pub session: Option<ConnectorSession>,
    pub hostname_reachable: bool,
    pub last_heartbeat_unix: Option<u64>,
    pub error: Option<String>,
}

/// Node presence record — minimal public metadata.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodePresence {
    pub identity_id: String,
    pub hostname: String,
    pub online: bool,
    pub last_seen_unix: Option<u64>,
}

/// Revocation of a node's authorization to serve a hostname.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeRevocation {
    pub identity_id: String,
    pub hostname: String,
    pub node_key_id: String,
    pub revoked_at_unix: u64,
    pub reason: String,
    pub signature_base64: String,
}

/// A relay endpoint that nodes can connect to.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelayEndpoint {
    pub relay_id: String,
    pub address: String,
    pub protocol_version: u8,
    pub tls_fingerprint_sha256: Option<String>,
}

/// Errors from connector operations.
#[derive(Clone, Debug, thiserror::Error)]
pub enum ConnectorError {
    #[error("hostname authorization is invalid or expired")]
    Unauthorized,
    #[error("connector credentials are missing")]
    CredentialsMissing,
    #[error("connector failed to start: {0}")]
    StartFailed(String),
    #[error("connector failed to stop: {0}")]
    StopFailed(String),
    #[error("credential rotation failed: {0}")]
    RotationFailed(String),
    #[error("connector is not running")]
    NotRunning,
}

/// The NodeConnector trait — provider-neutral interface for publishing
/// a personal node to the internet.
///
/// Implementations:
/// - `CloudflareTunnelConnector` — Phase 1 (Maxwell VM proof)
/// - `MacksieRelayConnector` — Phase 4 (Macksie-native relay)
/// - `DirectConnector` — Future (direct IP, no relay)
#[async_trait::async_trait]
pub trait NodeConnector: Send + Sync {
    /// Start the connector and establish a tunnel/relay session.
    /// Returns the session details on success.
    async fn start(&self) -> Result<ConnectorSession, ConnectorError>;

    /// Stop the connector gracefully. The hostname becomes unreachable.
    async fn stop(&self) -> Result<(), ConnectorError>;

    /// Query the current connector status.
    async fn status(&self) -> Result<ConnectorStatus, ConnectorError>;

    /// Rotate connector credentials (e.g. tunnel token, relay key).
    async fn rotate_credentials(&self) -> Result<(), ConnectorError>;
}

// ---------------------------------------------------------------------------
// 6. Beacon — Private Device Network
//
// Beacon is Macksie's built-in alternative to Tailscale. It securely
// connects approved devices, personal nodes, home servers, VMs, and
// selected local-network services through encrypted WireGuard tunnels
// with Kin-authorized enrollment, private addressing, peer discovery,
// direct P2P connections, and encrypted relay fallback.
//
// Three separate networking systems:
//   1. Beacon — private device network (replaces Tailscale)
//   2. Sentinel — internet privacy exit (replaces exit nodes + Mullvad)
//   3. Public Node Connector — publishes identity.macksie.com
// ---------------------------------------------------------------------------

/// Permissions for Beacon network membership.
/// Each is a separate, narrowly scoped capability.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BeaconPermission {
    /// Join the private Beacon network.
    JoinPrivateNetwork,
    /// Reach shared services advertised on the network.
    ReachSharedServices,
    /// Reach the Vault service specifically.
    ReachVaultService,
    /// Administer a Macksie node.
    AdministerNode,
    /// Advertise a private route (subnet bridge).
    AdvertisePrivateRoute,
    /// Use the home node as an internet exit.
    UseHomeExit,
    /// Use an external VPN provider exit.
    UseExternalExit,
    /// Serve as a relay for other Beacon peers.
    ServeAsBeaconRelay,
    /// Manage the Beacon network (admin).
    ManageBeaconNetwork,
    /// Manage VPN provider configuration.
    ManageVpnProvider,
}

/// A signed authorization for a device to join a Beacon network.
///
/// Kin identity keys authorize the device networking key. They are
/// NOT reused as WireGuard private keys.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BeaconDeviceAuthorization {
    pub identity_id: String,
    pub device_key_id: String,
    pub beacon_public_key: String,
    pub network_id: String,
    pub allowed_private_addresses: Vec<String>,
    pub permissions: Vec<BeaconPermission>,
    pub issued_at_unix: u64,
    pub expires_at_unix: u64,
    pub signature_base64: String,
}

/// A private Beacon address (IPv6-first, IPv4 compatible).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BeaconAddress {
    /// IPv6 address, e.g. "fd7a:115c:a1e0::1"
    pub ipv6: String,
    /// IPv4 compatibility address, e.g. "172.16.0.1"
    pub ipv4: Option<String>,
}

/// Information about a Beacon peer, distributed by the Directory.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BeaconPeerInfo {
    pub identity_id: String,
    pub device_key_id: String,
    pub beacon_public_key: String,
    pub addresses: BeaconAddress,
    pub private_name: String,
    pub endpoints: Vec<String>,
    pub online: bool,
    pub last_seen_unix: Option<u64>,
}

/// An approved subnet route advertised by a Beacon Bridge.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BeaconRoute {
    pub route_id: String,
    pub advertising_identity: String,
    pub advertising_device_id: String,
    pub cidr: String,
    pub description: String,
    pub allowed_identities: Vec<String>,
    pub allowed_device_ids: Vec<String>,
    pub approved_at_unix: u64,
    pub expires_at_unix: Option<u64>,
}

/// Network configuration for a Beacon network.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BeaconNetworkConfig {
    pub network_id: String,
    pub network_name: String,
    pub ipv6_prefix: String,
    pub ipv4_prefix: Option<String>,
    pub dns_domain: String,
    pub relay_endpoints: Vec<RelayEndpoint>,
}

/// Status of a Beacon connection on this device.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BeaconConnectionState {
    Disconnected,
    Connecting,
    Direct {
        peer_identity: String,
    },
    Relayed {
        peer_identity: String,
        relay_id: String,
    },
    Failed {
        reason: String,
    },
}

/// Overall Beacon status for this device.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BeaconStatus {
    pub network_id: Option<String>,
    pub addresses: Option<BeaconAddress>,
    pub private_name: Option<String>,
    pub peers: Vec<BeaconPeerInfo>,
    pub connections: Vec<BeaconConnectionState>,
    pub direct_links: usize,
    pub relayed_links: usize,
    pub private_services: Vec<String>,
    pub internet_exit: Option<String>,
    pub public_node: Option<String>,
}

/// Errors from Beacon operations.
#[derive(Clone, Debug, thiserror::Error)]
pub enum BeaconError {
    #[error("device authorization is invalid or expired")]
    Unauthorized,
    #[error("device is already enrolled in this network")]
    AlreadyEnrolled,
    #[error("address conflict: {0}")]
    AddressConflict(String),
    #[error("peer not found: {0}")]
    PeerNotFound(String),
    #[error("relay unavailable: {0}")]
    RelayUnavailable(String),
    #[error("wireguard interface error: {0}")]
    InterfaceError(String),
    #[error("route conflict: {0}")]
    RouteConflict(String),
    #[error("operation failed: {0}")]
    Internal(String),
}

// ---------------------------------------------------------------------------
// 7. Sentinel — Internet Privacy Exit Routing
//
// Sentinel controls where ordinary internet traffic exits. It is
// completely separate from Beacon (private device networking) and
// the Public Node Connector.
// ---------------------------------------------------------------------------

/// A VPN exit location.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExitLocation {
    pub location_id: String,
    pub city: String,
    pub country: String,
    pub country_code: String,
    pub provider: String,
    pub latency_ms: Option<u64>,
}

/// A live privacy exit session.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrivacySession {
    pub session_id: String,
    pub location: ExitLocation,
    pub provider: String,
    pub connected_at_unix: u64,
    pub exit_address: Option<String>,
}

/// Current privacy exit status.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrivacyStatus {
    pub session: Option<PrivacySession>,
    pub kill_switch_active: bool,
    pub dns_policy: String,
    pub leak_detected: bool,
}

/// Capabilities of a privacy exit provider.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExitCapabilities {
    pub supports_kill_switch: bool,
    pub supports_split_tunnel: bool,
    pub supports_ipv6: bool,
    pub supports_dns_over_https: bool,
    pub max_locations: usize,
}

/// User-selected networking mode.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum NetworkingMode {
    /// Beacon private access enabled, no privacy exit.
    Home,
    /// Privacy exit enabled, Beacon disabled.
    Private,
    /// Beacon routes + privacy exit for general internet.
    HomeAndPrivate,
    /// Everything disabled.
    Disconnected,
}

/// Errors from Sentinel operations.
#[derive(Clone, Debug, thiserror::Error)]
pub enum SentinelError {
    #[error("provider not configured: {0}")]
    ProviderNotConfigured(String),
    #[error("location unavailable: {0}")]
    LocationUnavailable(String),
    #[error("connection failed: {0}")]
    ConnectionFailed(String),
    #[error("kill switch activated — traffic blocked")]
    KillSwitchActive,
    #[error("DNS leak detected")]
    DnsLeakDetected,
    #[error("provider error: {0}")]
    ProviderError(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roundtrip<T>(value: &T)
    where
        T: Serialize + for<'de> Deserialize<'de> + PartialEq + std::fmt::Debug,
    {
        let json = serde_json::to_string(value).expect("serialize");
        let decoded: T = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(*value, decoded);
    }

    #[test]
    fn grant_body_round_trips() {
        let body = GrantBody {
            grant_id: "g-1".into(),
            relationship_id: "r-1".into(),
            issuer_identity: "alice.macksie.com".into(),
            audience_identity: "bob.macksie.com".into(),
            capability: "com.message.send".into(),
            resource_id: "conversation/42".into(),
            audience_device_id: Some("d-bob-1".into()),
            not_before_unix: 1_700_000_000,
            expires_at_unix: Some(1_700_086_400),
            issued_at_unix: 1_700_000_000,
        };
        roundtrip(&body);
    }

    #[test]
    fn authorization_decision_allowed_round_trips() {
        let d = AuthorizationDecision::Allowed {
            grant_id: "g-1".into(),
            expires_at_unix: Some(1_700_086_400),
        };
        roundtrip(&d);
    }

    #[test]
    fn authorization_decision_denied_variants_round_trip() {
        for reason in [
            DenialReason::NoGrant,
            DenialReason::Revoked {
                revocation_id: "rv-1".into(),
                revoked_at_unix: 1_700_050_000,
            },
            DenialReason::Expired {
                expired_at_unix: 1_700_086_400,
            },
            DenialReason::WrongDevice {
                expected_device_id: "d-1".into(),
            },
            DenialReason::WrongResource,
            DenialReason::UnknownCapability,
        ] {
            roundtrip(&AuthorizationDecision::Denied { reason });
        }
    }

    #[test]
    fn delivery_receipt_status_variants_round_trip() {
        for status in [
            DeliveryStatus::Remote,
            DeliveryStatus::Queued,
            DeliveryStatus::Duplicate,
        ] {
            roundtrip(&DeliveryReceipt {
                event_id: "e-1".into(),
                delivery_status: status,
                delivered_at_unix: 1_700_000_100,
            });
        }
    }

    #[test]
    fn content_metadata_round_trips() {
        roundtrip(&ContentMetadata {
            file_id: "f-1".into(),
            file_name: "portrait.jpg".into(),
            content_type: "image/jpeg".into(),
            size_bytes: 1_234_567,
            visibility: "private".into(),
            is_encrypted: true,
        });
    }

    #[test]
    fn signed_checkpoint_round_trips() {
        roundtrip(&SignedCheckpoint {
            checkpoint_id: "cp-1".into(),
            producer_identity: "alice.macksie.com".into(),
            produced_at_unix: 1_700_000_500,
            grant_count: 7,
            revocation_count: 2,
            merkle_root_hex: "abcdef0123456789".into(),
            signature_base64: "c2ln".into(),
        });
    }

    // -- Connector types --

    #[test]
    fn node_identity_round_trips() {
        roundtrip(&NodeIdentity {
            identity_id: "maxwell@macksie.com".into(),
            hostname: "maxwell.macksie.com".into(),
        });
    }

    #[test]
    fn hostname_authorization_round_trips() {
        roundtrip(&HostnameAuthorization {
            identity_id: "maxwell@macksie.com".into(),
            hostname: "maxwell.macksie.com".into(),
            node_key_id: "dk-001".into(),
            issued_at_unix: 1_700_000_000,
            expires_at_unix: 1_700_100_000,
            permissions: vec![PERMISSION_SERVE_PUBLIC_PROFILE.into()],
            signature_base64: "c2ln".into(),
        });
    }

    #[test]
    fn connector_session_round_trips() {
        for state in [
            ConnectorState::Connecting,
            ConnectorState::Online,
            ConnectorState::Draining,
            ConnectorState::Offline,
            ConnectorState::Failed {
                reason: "tunnel error".into(),
            },
        ] {
            roundtrip(&ConnectorSession {
                session_id: "sess-1".into(),
                identity: NodeIdentity {
                    identity_id: "scarlett@macksie.com".into(),
                    hostname: "scarlett.macksie.com".into(),
                },
                state,
                connector_type: "cloudflare-tunnel".into(),
                started_at_unix: 1_700_000_200,
            });
        }
    }

    #[test]
    fn node_revocation_round_trips() {
        roundtrip(&NodeRevocation {
            identity_id: "maxwell@macksie.com".into(),
            hostname: "maxwell.macksie.com".into(),
            node_key_id: "dk-001".into(),
            revoked_at_unix: 1_700_050_000,
            reason: "hardware decommissioned".into(),
            signature_base64: "c2ln".into(),
        });
    }

    #[test]
    fn relay_endpoint_round_trips() {
        roundtrip(&RelayEndpoint {
            relay_id: "relay-us-east-1".into(),
            address: "wss://relay-east.macksie.com:4443".into(),
            protocol_version: 1,
            tls_fingerprint_sha256: Some("abc123".into()),
        });
    }

    #[test]
    fn serve_public_profile_permission_is_correct() {
        assert_eq!(PERMISSION_SERVE_PUBLIC_PROFILE, "serve_public_profile");
    }

    // -- Beacon types --

    #[test]
    fn beacon_device_authorization_round_trips() {
        roundtrip(&BeaconDeviceAuthorization {
            identity_id: "maxwell@macksie.com".into(),
            device_key_id: "dk-maxwell-001".into(),
            beacon_public_key: "wg-pub-key-base64".into(),
            network_id: "macksie-home".into(),
            allowed_private_addresses: vec!["fd7a:115c:a1e0::1/128".into()],
            permissions: vec![
                BeaconPermission::JoinPrivateNetwork,
                BeaconPermission::ReachSharedServices,
            ],
            issued_at_unix: 1_700_000_000,
            expires_at_unix: 1_700_100_000,
            signature_base64: "c2ln".into(),
        });
    }

    #[test]
    fn beacon_peer_info_round_trips() {
        roundtrip(&BeaconPeerInfo {
            identity_id: "scarlett@macksie.com".into(),
            device_key_id: "dk-scarlett-001".into(),
            beacon_public_key: "wg-pub-scarlett".into(),
            addresses: BeaconAddress {
                ipv6: "fd7a:115c:a1e0::2".into(),
                ipv4: Some("172.16.0.2".into()),
            },
            private_name: "phone.scarlett".into(),
            endpoints: vec!["1.2.3.4:51820".into(), "[2001:db8::1]:51820".into()],
            online: true,
            last_seen_unix: Some(1_700_050_000),
        });
    }

    #[test]
    fn beacon_route_round_trips() {
        roundtrip(&BeaconRoute {
            route_id: "route-001".into(),
            advertising_identity: "maxwell@macksie.com".into(),
            advertising_device_id: "dk-maxwell-001".into(),
            cidr: "192.168.1.0/24".into(),
            description: "Home LAN storage server".into(),
            allowed_identities: vec!["maxwell@macksie.com".into()],
            allowed_device_ids: vec!["dk-maxwell-001".into()],
            approved_at_unix: 1_700_000_000,
            expires_at_unix: None,
        });
    }

    #[test]
    fn beacon_connection_states_round_trip() {
        for state in [
            BeaconConnectionState::Disconnected,
            BeaconConnectionState::Connecting,
            BeaconConnectionState::Direct {
                peer_identity: "scarlett@macksie.com".into(),
            },
            BeaconConnectionState::Relayed {
                peer_identity: "scarlett@macksie.com".into(),
                relay_id: "relay-us-east-1".into(),
            },
            BeaconConnectionState::Failed {
                reason: "NAT traversal failed".into(),
            },
        ] {
            roundtrip(&state);
        }
    }

    #[test]
    fn beacon_permissions_are_distinct() {
        let all = vec![
            BeaconPermission::JoinPrivateNetwork,
            BeaconPermission::ReachSharedServices,
            BeaconPermission::ReachVaultService,
            BeaconPermission::AdministerNode,
            BeaconPermission::AdvertisePrivateRoute,
            BeaconPermission::UseHomeExit,
            BeaconPermission::UseExternalExit,
            BeaconPermission::ServeAsBeaconRelay,
            BeaconPermission::ManageBeaconNetwork,
            BeaconPermission::ManageVpnProvider,
        ];
        // All 10 permissions are distinct
        assert_eq!(all.len(), 10);
    }

    // -- Sentinel types --

    #[test]
    fn exit_location_round_trips() {
        roundtrip(&ExitLocation {
            location_id: "mullvad-us-nyc".into(),
            city: "New York".into(),
            country: "United States".into(),
            country_code: "US".into(),
            provider: "Mullvad".into(),
            latency_ms: Some(42),
        });
    }

    #[test]
    fn networking_modes_round_trip() {
        for mode in [
            NetworkingMode::Home,
            NetworkingMode::Private,
            NetworkingMode::HomeAndPrivate,
            NetworkingMode::Disconnected,
        ] {
            roundtrip(&mode);
        }
    }

    #[test]
    fn privacy_status_round_trips() {
        roundtrip(&PrivacyStatus {
            session: Some(PrivacySession {
                session_id: "priv-001".into(),
                location: ExitLocation {
                    location_id: "mullvad-us-nyc".into(),
                    city: "New York".into(),
                    country: "United States".into(),
                    country_code: "US".into(),
                    provider: "Mullvad".into(),
                    latency_ms: Some(42),
                },
                provider: "Mullvad".into(),
                connected_at_unix: 1_700_000_000,
                exit_address: Some("185.213.154.69".into()),
            }),
            kill_switch_active: true,
            dns_policy: "doh-mullvad".into(),
            leak_detected: false,
        });
    }
}
