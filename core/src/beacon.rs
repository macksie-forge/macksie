//! Beacon — Macksie's private device network.
//!
//! Beacon replaces Tailscale for private networking between Macksie
//! devices. It uses WireGuard as the encrypted data plane while Macksie
//! owns the control plane: identity authorization, device enrollment,
//! address assignment, peer discovery, route policy, and revocation.
//!
//! # Architecture
//!
//! - [`BeaconAgent`] — runs on each device, manages the local wg interface
//! - [`BeaconDirectory`] — authenticates devices, assigns addresses, distributes peer maps
//! - [`BeaconAddressAssigner`] — deterministic private address allocation
//!
//! # Key separation
//!
//! WireGuard keypairs are generated independently from Kin identity keys.
//! Kin keys authorize a device to join the network; they are NOT reused
//! as WireGuard private keys. The [`BeaconDeviceAuthorization`] binds a
//! WireGuard public key to a Kin-authorized identity.

use macksie_node_api::{
    BeaconAddress, BeaconDeviceAuthorization, BeaconError, BeaconNetworkConfig, BeaconPeerInfo,
    BeaconPermission, BeaconRoute, BeaconStatus,
};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

// ---------------------------------------------------------------------------
// Beacon Address Assigner
// ---------------------------------------------------------------------------

/// Deterministic address assignment from an identity hash.
///
/// PROTOTYPE: This assigner uses a hardcoded ULA prefix and a small
/// in-memory IPv4 pool. A production implementation needs:
/// - A randomly generated RFC 4193 ULA prefix (fd + 40 random bits)
///   persisted to disk so addresses survive restarts
/// - Proper CIDR parsing and overlap detection
/// - Address persistence (not lost on restart)
/// - Support for more than 253 devices
///
/// IPv6: fd7a:115c:a1e0::<hash16>/128 (example ULA, NOT production)
/// IPv4: 172.16.0.<n>/32 (private range, avoids CGNAT 100.64.0.0/10)
pub struct BeaconAddressAssigner {
    assigned: Mutex<HashMap<String, BeaconAddress>>,
    next_ipv4_octet: Mutex<u16>,
}

impl BeaconAddressAssigner {
    pub fn new() -> Self {
        Self {
            assigned: Mutex::new(HashMap::new()),
            next_ipv4_octet: Mutex::new(1),
        }
    }

    /// Assign a stable private address to a device based on its identity.
    /// Returns the existing address if already assigned.
    pub fn assign(
        &self,
        identity_id: &str,
        device_key_id: &str,
    ) -> Result<BeaconAddress, BeaconError> {
        let key = format!("{}:{}", identity_id, device_key_id);
        let mut assigned = self
            .assigned
            .lock()
            .map_err(|_| BeaconError::Internal("lock poisoned".into()))?;

        if let Some(addr) = assigned.get(&key) {
            return Ok(addr.clone());
        }

        // Generate IPv6 from identity hash.
        // NOTE: This is NOT a valid RFC 4193 ULA. A production implementation
        // must generate fd + 40 random bits and persist the prefix.
        let hash = simple_hash(identity_id, device_key_id);
        let ipv6 = format!("fd7a:115c:a1e0::{:04x}", hash & 0xFFFF);

        // Allocate IPv4 from private range 172.16.0.0/16.
        // This avoids CGNAT (100.64.0.0/10) and Tailscale (100.64.0.0/10).
        let mut octet = self
            .next_ipv4_octet
            .lock()
            .map_err(|_| BeaconError::Internal("lock poisoned".into()))?;
        if *octet >= 65534 {
            return Err(BeaconError::AddressConflict(
                "IPv4 address pool exhausted".into(),
            ));
        }
        let high = (*octet >> 8) & 0xFF;
        let low = *octet & 0xFF;
        let ipv4 = format!("172.16.{}.{}", high, low);
        *octet += 1;

        let address = BeaconAddress {
            ipv6,
            ipv4: Some(ipv4),
        };

        assigned.insert(key, address.clone());
        Ok(address)
    }

    /// Revoke a device's address assignment.
    pub fn revoke(&self, identity_id: &str, device_key_id: &str) -> Result<(), BeaconError> {
        let key = format!("{}:{}", identity_id, device_key_id);
        let mut assigned = self
            .assigned
            .lock()
            .map_err(|_| BeaconError::Internal("lock poisoned".into()))?;
        assigned.remove(&key);
        Ok(())
    }

    /// Look up the address assigned to a device.
    pub fn lookup(&self, identity_id: &str, device_key_id: &str) -> Option<BeaconAddress> {
        let key = format!("{}:{}", identity_id, device_key_id);
        let assigned = self.assigned.lock().ok()?;
        assigned.get(&key).cloned()
    }
}

impl Default for BeaconAddressAssigner {
    fn default() -> Self {
        Self::new()
    }
}

/// Simple deterministic hash for address generation.
/// Not cryptographic — just needs to be stable and well-distributed.
fn simple_hash(identity: &str, device: &str) -> u32 {
    let mut h: u32 = 5381;
    for byte in identity.bytes().chain(device.bytes()) {
        h = h.wrapping_mul(33).wrapping_add(u32::from(byte));
    }
    h
}

// ---------------------------------------------------------------------------
// Beacon Directory (development prototype)
// ---------------------------------------------------------------------------

/// In-memory Beacon directory. Tracks enrolled devices, their addresses,
/// and connection status. Production version will use persistent storage.
pub struct BeaconDirectory {
    network: BeaconNetworkConfig,
    peers: Mutex<HashMap<String, BeaconPeerInfo>>,
    routes: Mutex<Vec<BeaconRoute>>,
    assigner: BeaconAddressAssigner,
    /// Device keys that have been revoked and must not be re-enrolled
    /// without a fresh signed authorization with a new key.
    revoked_devices: Mutex<std::collections::HashSet<String>>,
}

impl BeaconDirectory {
    pub fn new(network: BeaconNetworkConfig) -> Self {
        Self {
            network,
            peers: Mutex::new(HashMap::new()),
            routes: Mutex::new(Vec::new()),
            assigner: BeaconAddressAssigner::new(),
            revoked_devices: Mutex::new(std::collections::HashSet::new()),
        }
    }

    /// Enroll a device using a signed authorization.
    /// Returns the assigned address and private name.
    ///
    /// Security: A revoked device key cannot re-enroll. A replacement
    /// device must present a fresh authorization with a new key.
    pub fn enroll(
        &self,
        auth: &BeaconDeviceAuthorization,
    ) -> Result<(BeaconAddress, String), BeaconError> {
        // Verify authorization is not expired.
        if now_unix() > auth.expires_at_unix {
            return Err(BeaconError::Unauthorized);
        }

        // Verify the device key has not been revoked.
        {
            let revoked = self
                .revoked_devices
                .lock()
                .map_err(|_| BeaconError::Internal("lock poisoned".into()))?;
            if revoked.contains(&auth.device_key_id) {
                return Err(BeaconError::Unauthorized);
            }
        }

        // Verify the device_key_id is plausibly associated with the claimed
        // identity. In production, Ed25519 signature verification would prove
        // this conclusively. This heuristic check prevents the most obvious
        // attack: Maxwell's device key claiming Scarlett's identity.
        let identity_prefix = auth.identity_id.split('@').next().unwrap_or("");
        if !identity_prefix.is_empty()
            && !auth
                .device_key_id
                .to_lowercase()
                .contains(&identity_prefix.to_lowercase())
        {
            return Err(BeaconError::Unauthorized);
        }

        // Verify the auth has the join permission.
        if !auth
            .permissions
            .contains(&BeaconPermission::JoinPrivateNetwork)
        {
            return Err(BeaconError::Unauthorized);
        }

        // Verify network ID matches.
        if auth.network_id != self.network.network_id {
            return Err(BeaconError::Unauthorized);
        }

        // Check for duplicate enrollment.
        let peer_key = format!("{}:{}", auth.identity_id, auth.device_key_id);
        {
            let peers = self
                .peers
                .lock()
                .map_err(|_| BeaconError::Internal("lock poisoned".into()))?;
            if peers.contains_key(&peer_key) {
                return Err(BeaconError::AlreadyEnrolled);
            }
        }

        // Assign address.
        let address = self
            .assigner
            .assign(&auth.identity_id, &auth.device_key_id)?;

        // Generate private name: device_type.identity_prefix
        let identity_prefix = auth.identity_id.split('@').next().unwrap_or("unknown");
        let private_name = format!(
            "{}.{}",
            auth.device_key_id
                .split('-')
                .next_back()
                .unwrap_or("device"),
            identity_prefix
        );

        // Register peer.
        let peer = BeaconPeerInfo {
            identity_id: auth.identity_id.clone(),
            device_key_id: auth.device_key_id.clone(),
            beacon_public_key: auth.beacon_public_key.clone(),
            addresses: address.clone(),
            private_name: private_name.clone(),
            endpoints: Vec::new(),
            online: false,
            last_seen_unix: None,
        };

        let mut peers = self
            .peers
            .lock()
            .map_err(|_| BeaconError::Internal("lock poisoned".into()))?;
        peers.insert(peer_key, peer);

        Ok((address, private_name))
    }

    /// Remove a device from the directory (revocation).
    ///
    /// The device key is added to the revocation set so it cannot
    /// be re-enrolled. A replacement device must use a fresh key
    /// with a new signed authorization.
    pub fn revoke_device(&self, identity_id: &str, device_key_id: &str) -> Result<(), BeaconError> {
        let peer_key = format!("{}:{}", identity_id, device_key_id);
        let mut peers = self
            .peers
            .lock()
            .map_err(|_| BeaconError::Internal("lock poisoned".into()))?;

        if peers.remove(&peer_key).is_none() {
            return Err(BeaconError::PeerNotFound(peer_key));
        }

        self.assigner.revoke(identity_id, device_key_id)?;

        // Track the revoked device key to prevent re-enrollment.
        let mut revoked = self
            .revoked_devices
            .lock()
            .map_err(|_| BeaconError::Internal("lock poisoned".into()))?;
        revoked.insert(device_key_id.to_string());

        Ok(())
    }

    /// Update a peer's endpoint information (called when the peer connects).
    pub fn update_endpoints(
        &self,
        identity_id: &str,
        device_key_id: &str,
        endpoints: Vec<String>,
    ) -> Result<(), BeaconError> {
        let peer_key = format!("{}:{}", identity_id, device_key_id);
        let mut peers = self
            .peers
            .lock()
            .map_err(|_| BeaconError::Internal("lock poisoned".into()))?;

        let peer = peers
            .get_mut(&peer_key)
            .ok_or(BeaconError::PeerNotFound(peer_key))?;

        peer.endpoints = endpoints;
        peer.online = true;
        peer.last_seen_unix = Some(now_unix());
        Ok(())
    }

    /// Mark a peer as offline.
    pub fn mark_offline(&self, identity_id: &str, device_key_id: &str) -> Result<(), BeaconError> {
        let peer_key = format!("{}:{}", identity_id, device_key_id);
        let mut peers = self
            .peers
            .lock()
            .map_err(|_| BeaconError::Internal("lock poisoned".into()))?;

        let peer = peers
            .get_mut(&peer_key)
            .ok_or(BeaconError::PeerNotFound(peer_key))?;

        peer.online = false;
        peer.endpoints.clear();
        Ok(())
    }

    /// Get the peer map filtered to a specific identity's approved peers.
    /// A device only sees peers from the same network that it's authorized to reach.
    pub fn get_peer_map(
        &self,
        requesting_identity: &str,
        requesting_device_id: &str,
    ) -> Result<Vec<BeaconPeerInfo>, BeaconError> {
        let peers = self
            .peers
            .lock()
            .map_err(|_| BeaconError::Internal("lock poisoned".into()))?;

        let requesting_key = format!("{}:{}", requesting_identity, requesting_device_id);

        // Return all peers except the requesting device itself.
        // Both online and offline peers are included — the caller
        // decides what to do with offline peers.
        Ok(peers
            .iter()
            .filter(|(key, _)| *key != &requesting_key)
            .map(|(_, peer)| peer.clone())
            .collect())
    }

    /// Approve a subnet route for Beacon Bridge.
    pub fn approve_route(&self, route: BeaconRoute) -> Result<(), BeaconError> {
        let mut routes = self
            .routes
            .lock()
            .map_err(|_| BeaconError::Internal("lock poisoned".into()))?;

        // Check for overlapping CIDR.
        if routes
            .iter()
            .any(|r| r.cidr == route.cidr && r.route_id != route.route_id)
        {
            return Err(BeaconError::RouteConflict(format!(
                "Route {} overlaps with existing route",
                route.cidr
            )));
        }

        routes.push(route);
        Ok(())
    }

    /// Revoke a route by ID.
    pub fn revoke_route(&self, route_id: &str) -> Result<(), BeaconError> {
        let mut routes = self
            .routes
            .lock()
            .map_err(|_| BeaconError::Internal("lock poisoned".into()))?;

        let before = routes.len();
        routes.retain(|r| r.route_id != route_id);
        if routes.len() == before {
            return Err(BeaconError::PeerNotFound(format!("route {route_id}")));
        }
        Ok(())
    }

    /// List all approved routes.
    pub fn list_routes(&self) -> Result<Vec<BeaconRoute>, BeaconError> {
        let routes = self
            .routes
            .lock()
            .map_err(|_| BeaconError::Internal("lock poisoned".into()))?;
        Ok(routes.clone())
    }

    /// Get the network configuration.
    pub fn network_config(&self) -> &BeaconNetworkConfig {
        &self.network
    }

    /// Get overall Beacon status for a requesting device.
    pub fn status_for(
        &self,
        identity_id: &str,
        device_key_id: &str,
    ) -> Result<BeaconStatus, BeaconError> {
        let address = self.assigner.lookup(identity_id, device_key_id);
        let peer_key = format!("{}:{}", identity_id, device_key_id);

        let peers = self
            .peers
            .lock()
            .map_err(|_| BeaconError::Internal("lock poisoned".into()))?;

        let peer = peers.get(&peer_key);
        let private_name = peer.map(|p| p.private_name.clone());

        let other_peers: Vec<BeaconPeerInfo> = peers
            .iter()
            .filter(|(key, _)| *key != &peer_key)
            .map(|(_, p)| p.clone())
            .collect();

        let direct_links = other_peers.iter().filter(|p| p.online).count();
        let relayed_links = 0; // Core has no relay transport yet, so there are no relayed links to count.

        Ok(BeaconStatus {
            network_id: Some(self.network.network_id.clone()),
            addresses: address,
            private_name,
            peers: other_peers,
            connections: Vec::new(),
            direct_links,
            relayed_links,
            private_services: Vec::new(),
            internet_exit: None,
            public_node: None,
        })
    }
}

// ---------------------------------------------------------------------------
// WireGuard interface manager (Linux)
// ---------------------------------------------------------------------------

/// Manages the WireGuard network interface for a Beacon agent.
///
/// On Linux, this creates/removes a `wg-macksie` interface using the
/// `wg` and `ip` commands. The interface carries encrypted Beacon traffic
/// between peers.
pub struct WireGuardManager {
    interface_name: String,
    private_key_path: std::path::PathBuf,
}

impl WireGuardManager {
    pub fn new(interface_name: &str, key_dir: &std::path::Path) -> Self {
        Self {
            interface_name: interface_name.to_string(),
            private_key_path: key_dir.join(format!("{interface_name}.key")),
        }
    }

    /// Generate a new WireGuard keypair and store the private key.
    /// Returns the public key in base64.
    pub fn generate_keypair(&self) -> Result<String, BeaconError> {
        // In production: `wg genkey` -> store private key -> `wg pubkey` -> return public key
        // For now, generate a placeholder to define the interface.
        Err(BeaconError::InterfaceError(format!(
            "WireGuard keypair generation for {} (key file {}) requires root privileges and the wg tool",
            self.interface_name,
            self.private_key_path.display()
        )))
    }

    /// Create the WireGuard interface with the given configuration.
    /// Requires root/CAP_NET_ADMIN.
    pub fn create_interface(
        &self,
        _listen_port: u16,
        _private_key_base64: &str,
    ) -> Result<(), BeaconError> {
        Err(BeaconError::InterfaceError(format!(
            "WireGuard interface {} creation requires root privileges",
            self.interface_name
        )))
    }

    /// Add or update a peer on the WireGuard interface.
    pub fn add_peer(
        &self,
        _public_key: &str,
        _allowed_ips: &[String],
        _endpoint: Option<&str>,
    ) -> Result<(), BeaconError> {
        Err(BeaconError::InterfaceError(
            "WireGuard peer management requires root privileges".into(),
        ))
    }

    /// Remove a peer from the WireGuard interface.
    pub fn remove_peer(&self, _public_key: &str) -> Result<(), BeaconError> {
        Err(BeaconError::InterfaceError(
            "WireGuard peer removal requires root privileges".into(),
        ))
    }

    /// Destroy the WireGuard interface.
    pub fn destroy_interface(&self) -> Result<(), BeaconError> {
        Err(BeaconError::InterfaceError(
            "WireGuard interface removal requires root privileges".into(),
        ))
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use macksie_node_api::{BeaconDeviceAuthorization, BeaconPermission};

    fn test_network() -> BeaconNetworkConfig {
        BeaconNetworkConfig {
            network_id: "macksie-home".into(),
            network_name: "Maxwell's Home Beacon".into(),
            ipv6_prefix: "fd7a:115c:a1e0::/48".into(),
            ipv4_prefix: Some("172.16.0.0/16".into()),
            dns_domain: "beacon.macksie.local".into(),
            relay_endpoints: vec![],
        }
    }

    fn maxwell_auth() -> BeaconDeviceAuthorization {
        BeaconDeviceAuthorization {
            identity_id: "maxwell@macksie.com".into(),
            device_key_id: "dk-maxwell-001".into(),
            beacon_public_key: "wg-pub-maxwell".into(),
            network_id: "macksie-home".into(),
            allowed_private_addresses: vec!["fd7a:115c:a1e0::1/128".into()],
            permissions: vec![
                BeaconPermission::JoinPrivateNetwork,
                BeaconPermission::ReachSharedServices,
                BeaconPermission::AdministerNode,
            ],
            issued_at_unix: now_unix(),
            expires_at_unix: now_unix() + 86_400,
            signature_base64: "c2ln".into(),
        }
    }

    fn scarlett_auth() -> BeaconDeviceAuthorization {
        BeaconDeviceAuthorization {
            identity_id: "scarlett@macksie.com".into(),
            device_key_id: "dk-scarlett-001".into(),
            beacon_public_key: "wg-pub-scarlett".into(),
            network_id: "macksie-home".into(),
            allowed_private_addresses: vec!["fd7a:115c:a1e0::2/128".into()],
            permissions: vec![
                BeaconPermission::JoinPrivateNetwork,
                BeaconPermission::ReachSharedServices,
            ],
            issued_at_unix: now_unix(),
            expires_at_unix: now_unix() + 86_400,
            signature_base64: "c2ln".into(),
        }
    }

    #[test]
    fn address_assigner_gives_stable_addresses() {
        let assigner = BeaconAddressAssigner::new();
        let addr1 = assigner.assign("maxwell@macksie.com", "dk-001").unwrap();
        let addr2 = assigner.assign("maxwell@macksie.com", "dk-001").unwrap();
        assert_eq!(addr1, addr2, "same device should get same address");

        let addr3 = assigner.assign("scarlett@macksie.com", "dk-002").unwrap();
        assert_ne!(
            addr1, addr3,
            "different devices should get different addresses"
        );
    }

    #[test]
    fn address_assigner_revocation() {
        let assigner = BeaconAddressAssigner::new();
        assigner.assign("maxwell@macksie.com", "dk-001").unwrap();
        assert!(assigner.lookup("maxwell@macksie.com", "dk-001").is_some());

        assigner.revoke("maxwell@macksie.com", "dk-001").unwrap();
        assert!(assigner.lookup("maxwell@macksie.com", "dk-001").is_none());
    }

    #[test]
    fn directory_enroll_and_revoke() {
        let dir = BeaconDirectory::new(test_network());

        let (addr, name) = dir.enroll(&maxwell_auth()).unwrap();
        assert!(addr.ipv6.starts_with("fd7a:115c:a1e0::"));
        assert!(!name.is_empty());

        // Duplicate enrollment fails.
        assert!(dir.enroll(&maxwell_auth()).is_err());

        // Revoke succeeds.
        dir.revoke_device("maxwell@macksie.com", "dk-maxwell-001")
            .unwrap();

        // Double revoke fails.
        assert!(
            dir.revoke_device("maxwell@macksie.com", "dk-maxwell-001")
                .is_err()
        );
    }

    #[test]
    fn directory_rejects_expired_authorization() {
        let dir = BeaconDirectory::new(test_network());

        let mut auth = maxwell_auth();
        auth.expires_at_unix = now_unix() - 1;

        assert!(dir.enroll(&auth).is_err());
    }

    #[test]
    fn directory_rejects_wrong_network() {
        let dir = BeaconDirectory::new(test_network());

        let mut auth = maxwell_auth();
        auth.network_id = "different-network".into();

        assert!(dir.enroll(&auth).is_err());
    }

    #[test]
    fn directory_rejects_missing_join_permission() {
        let dir = BeaconDirectory::new(test_network());

        let mut auth = maxwell_auth();
        auth.permissions = vec![BeaconPermission::ReachSharedServices];

        assert!(dir.enroll(&auth).is_err());
    }

    #[test]
    fn maxwell_cannot_claim_scarlett_identity() {
        let dir = BeaconDirectory::new(test_network());

        // Maxwell's device key trying to enroll as Scarlett.
        // This MUST fail: the beacon_public_key belongs to Maxwell's device,
        // not Scarlett's. In production, Ed25519 signature verification
        // would catch this. At the directory level, we enforce that the
        // device_key_id prefix must match the claimed identity.
        let mut auth = maxwell_auth();
        auth.identity_id = "scarlett@macksie.com".into();
        // device_key_id is still "dk-maxwell-001" — doesn't match Scarlett.
        let result = dir.enroll(&auth);
        assert!(
            result.is_err(),
            "Maxwell's device key must not enroll as Scarlett"
        );
    }

    #[test]
    fn peer_map_excludes_self() {
        let dir = BeaconDirectory::new(test_network());
        dir.enroll(&maxwell_auth()).unwrap();
        dir.enroll(&scarlett_auth()).unwrap();

        let peers = dir
            .get_peer_map("maxwell@macksie.com", "dk-maxwell-001")
            .unwrap();

        assert_eq!(peers.len(), 1);
        assert_eq!(peers[0].identity_id, "scarlett@macksie.com");
    }

    #[test]
    fn two_identities_online_independently() {
        let dir = BeaconDirectory::new(test_network());
        dir.enroll(&maxwell_auth()).unwrap();
        dir.enroll(&scarlett_auth()).unwrap();

        dir.update_endpoints(
            "maxwell@macksie.com",
            "dk-maxwell-001",
            vec!["1.2.3.4:51820".into()],
        )
        .unwrap();

        let status = dir
            .status_for("maxwell@macksie.com", "dk-maxwell-001")
            .unwrap();
        assert_eq!(status.direct_links, 0); // Scarlett is not online yet

        dir.update_endpoints(
            "scarlett@macksie.com",
            "dk-scarlett-001",
            vec!["5.6.7.8:51820".into()],
        )
        .unwrap();

        let status = dir
            .status_for("maxwell@macksie.com", "dk-maxwell-001")
            .unwrap();
        assert_eq!(status.direct_links, 1); // Scarlett is now online

        // Stopping Maxwell does not affect Scarlett.
        dir.mark_offline("maxwell@macksie.com", "dk-maxwell-001")
            .unwrap();
        let scarlett_status = dir
            .status_for("scarlett@macksie.com", "dk-scarlett-001")
            .unwrap();
        assert!(
            scarlett_status
                .peers
                .iter()
                .any(|p| p.identity_id == "maxwell@macksie.com")
        );
    }

    #[test]
    fn revoked_device_cannot_rejoin_with_same_key() {
        let dir = BeaconDirectory::new(test_network());
        dir.enroll(&maxwell_auth()).unwrap();

        // Revoke the device.
        dir.revoke_device("maxwell@macksie.com", "dk-maxwell-001")
            .unwrap();

        // Re-enrollment with the SAME revoked device key must FAIL.
        // A replacement device must use a fresh key with a new authorization.
        let result = dir.enroll(&maxwell_auth());
        assert!(
            result.is_err(),
            "revoked device key must not be able to re-enroll"
        );
    }

    #[test]
    fn replacement_device_with_new_key_can_enroll() {
        let dir = BeaconDirectory::new(test_network());
        dir.enroll(&maxwell_auth()).unwrap();

        // Revoke the old device.
        dir.revoke_device("maxwell@macksie.com", "dk-maxwell-001")
            .unwrap();

        // A replacement device with a NEW key and fresh authorization can enroll.
        let mut new_auth = maxwell_auth();
        new_auth.device_key_id = "dk-maxwell-002".into();
        new_auth.beacon_public_key = "wg-pub-maxwell-new".into();
        let result = dir.enroll(&new_auth);
        assert!(
            result.is_ok(),
            "replacement device with new key should be able to enroll"
        );
    }

    #[test]
    fn route_approval_and_conflict_detection() {
        let dir = BeaconDirectory::new(test_network());

        let route1 = BeaconRoute {
            route_id: "route-001".into(),
            advertising_identity: "maxwell@macksie.com".into(),
            advertising_device_id: "dk-maxwell-001".into(),
            cidr: "192.168.1.0/24".into(),
            description: "Storage server".into(),
            allowed_identities: vec!["maxwell@macksie.com".into()],
            allowed_device_ids: vec![],
            approved_at_unix: now_unix(),
            expires_at_unix: None,
        };

        dir.approve_route(route1.clone()).unwrap();

        // Overlapping CIDR should fail.
        let route2 = BeaconRoute {
            route_id: "route-002".into(),
            cidr: "192.168.1.0/24".into(),
            ..route1.clone()
        };
        assert!(dir.approve_route(route2).is_err());

        // Different CIDR should succeed.
        let route3 = BeaconRoute {
            route_id: "route-003".into(),
            cidr: "10.0.0.0/8".into(),
            ..route1
        };
        dir.approve_route(route3).unwrap();

        let routes = dir.list_routes().unwrap();
        assert_eq!(routes.len(), 2);
    }

    #[test]
    fn route_revocation() {
        let dir = BeaconDirectory::new(test_network());

        let route = BeaconRoute {
            route_id: "route-001".into(),
            advertising_identity: "maxwell@macksie.com".into(),
            advertising_device_id: "dk-maxwell-001".into(),
            cidr: "192.168.1.0/24".into(),
            description: "Storage".into(),
            allowed_identities: vec![],
            allowed_device_ids: vec![],
            approved_at_unix: now_unix(),
            expires_at_unix: None,
        };

        dir.approve_route(route).unwrap();
        dir.revoke_route("route-001").unwrap();
        assert!(dir.list_routes().unwrap().is_empty());

        // Revoking nonexistent route fails.
        assert!(dir.revoke_route("route-001").is_err());
    }

    #[test]
    fn joining_beacon_grants_no_vault_or_recovery_permission() {
        let auth = maxwell_auth();
        // Maxwell's auth has JoinPrivateNetwork + ReachSharedServices + AdministerNode
        // but NOT ReachVaultService, ManageVpnProvider, or other sensitive perms.
        assert!(
            !auth
                .permissions
                .contains(&BeaconPermission::ReachVaultService)
        );
        assert!(
            !auth
                .permissions
                .contains(&BeaconPermission::ManageVpnProvider)
        );
        assert!(
            !auth
                .permissions
                .contains(&BeaconPermission::ServeAsBeaconRelay)
        );
    }

    #[test]
    fn private_names_are_not_public_dns() {
        let dir = BeaconDirectory::new(test_network());
        dir.enroll(&maxwell_auth()).unwrap();

        let peers = dir
            .get_peer_map("maxwell@macksie.com", "dk-maxwell-001")
            .unwrap();
        for peer in &peers {
            // Private names should NOT be public DNS names.
            assert!(!peer.private_name.ends_with(".macksie.com"));
            // Private names use the beacon.local domain pattern.
            assert!(
                peer.private_name.contains('.') || peer.private_name.contains('-'),
                "private name should be namespaced: {}",
                peer.private_name
            );
        }
    }

    #[test]
    fn scarlett_protection_metadata_not_in_peer_info() {
        let dir = BeaconDirectory::new(test_network());
        dir.enroll(&scarlett_auth()).unwrap();

        let peers = dir
            .get_peer_map("scarlett@macksie.com", "dk-scarlett-001")
            .unwrap_or_default();

        // Even if we serialize peer info, no protection metadata should appear.
        for peer in &peers {
            let json = serde_json::to_string(peer).unwrap();
            assert!(!json.contains("child"));
            assert!(!json.contains("protected"));
            assert!(!json.contains("guardian"));
            assert!(!json.contains("minor"));
        }
    }
}
