//! Local network peer discovery — the piece that lets two Macksie Cores on
//! the same LAN find and message each other with **no Directory involved at
//! all**. This is what makes Beacon (offline/emergency communion) and
//! "phone-as-host" actually work when there is no wider internet to reach a
//! Directory through: a festival with no signal, a disaster with the
//! internet down, or a network an authoritarian government has cut off or
//! is watching. See `protocol/FEDERATION.md` for the Directory-based path
//! this complements rather than replaces.
//!
//! Each Core periodically broadcasts a signed [`MeshAnnouncement`] over UDP
//! on the local subnet and listens for the same from others. Anything heard
//! is verified (Ed25519, same proof-signing pattern as `federation.rs`) and
//! kept in a [`MeshPeerTable`] keyed by identity, with a last-seen timestamp
//! so stale entries (a phone that walked out of range) can be pruned.
//! Message delivery to a known mesh peer reuses `federation::deliver_to_address`
//! directly against the peer's LAN address — no Directory lookup needed.

use crate::{
    crypto::DeviceKeys, error::AppResult, paths::write_private_file, protocol::MacksieEnvelope,
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use socket2::{Domain, Protocol, Socket, Type};
use std::{
    collections::HashMap,
    fs,
    net::SocketAddr,
    path::PathBuf,
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};
use tokio::{net::UdpSocket, sync::mpsc::UnboundedSender};

/// UDP port used for mesh presence announcements. Distinct from the HTTP
/// `listen_port`/`lan_port` in `config.rs` — this is datagram broadcast
/// traffic, not a request/response HTTP port.
///
/// This is the default only. The effective value is `mesh_announce_port` in
/// `config.rs`, so several independent Cores on one host can run their own
/// isolated mesh instead of colliding on the well-known port.
pub const MESH_ANNOUNCE_PORT: u16 = 47331;

/// Default IPv4 broadcast address for Beacon announcements: the local subnet.
/// The kernel sends this out the default interface and does not loop it back,
/// so Cores sharing a host do not see each other's announcements on it. The
/// effective value is `mesh_announce_address` in `config.rs`; a single-host
/// lab sets `127.255.255.255` to exercise real discovery on loopback.
pub const MESH_ANNOUNCE_ADDRESS: &str = "255.255.255.255";

/// Where Beacon announcements are broadcast to and listened for. Every Core
/// that should discover the others must share both halves, so they travel
/// together rather than as two loose arguments.
#[derive(Debug, Clone)]
pub struct BeaconEndpoint {
    pub address: String,
    pub port: u16,
}

impl Default for BeaconEndpoint {
    fn default() -> Self {
        Self {
            address: MESH_ANNOUNCE_ADDRESS.to_string(),
            port: MESH_ANNOUNCE_PORT,
        }
    }
}

/// UDP port used for actual `MacksieEnvelope` relay traffic — kept
/// separate from [`MESH_ANNOUNCE_PORT`] so presence broadcast (one small,
/// fixed-shape struct) and envelope relay (arbitrary, protocol-versioned
/// payloads) can evolve independently without a tagged wire format on the
/// hot broadcast path.
pub const MESH_RELAY_PORT: u16 = 47332;

const ANNOUNCE_INTERVAL_SECS: u64 = 15;
const STALE_AFTER_SECS: u64 = 90;
const MAX_ANNOUNCEMENT_BYTES: usize = 2048;
/// Generous enough for a relay-wrapped Message/Plaza/Kin envelope, not
/// meant for Vault file bytes — those stay on the HTTP path. A datagram
/// over this size is dropped rather than attempted, since UDP delivery
/// gets unreliable well before this (fragmentation, NAT/firewall MTU
/// quirks) — the caller falls back to HTTP relay in that case instead.
const MAX_ENVELOPE_DATAGRAM_BYTES: usize = 16 * 1024;
const PEER_CACHE_FILENAME: &str = "mesh_peers.json";

#[derive(Clone, Debug, Deserialize, Serialize)]
struct MeshAnnouncement {
    protocol_version: u8,
    identity: String,
    device_id: String,
    public_key: String,
    exchange_public_key: String,
    http_port: u16,
    #[serde(default)]
    relay_port: u16,
    #[serde(default)]
    tls_certificate_sha256: Option<String>,
    announced_at_unix: u64,
    signature: String,
}

#[derive(Serialize)]
struct MeshAnnouncementProofV1<'a> {
    protocol_version: u8,
    identity: &'a str,
    device_id: &'a str,
    public_key: &'a str,
    exchange_public_key: &'a str,
    http_port: u16,
    announced_at_unix: u64,
}

#[derive(Serialize)]
struct MeshAnnouncementProofV2<'a> {
    protocol_version: u8,
    identity: &'a str,
    device_id: &'a str,
    public_key: &'a str,
    exchange_public_key: &'a str,
    http_port: u16,
    tls_certificate_sha256: &'a str,
    announced_at_unix: u64,
}

#[derive(Serialize)]
struct MeshAnnouncementProofV3<'a> {
    protocol_version: u8,
    identity: &'a str,
    device_id: &'a str,
    public_key: &'a str,
    exchange_public_key: &'a str,
    http_port: u16,
    relay_port: u16,
    tls_certificate_sha256: Option<&'a str>,
    announced_at_unix: u64,
}

impl MeshAnnouncement {
    fn verify(&self) -> AppResult<()> {
        if !matches!(self.protocol_version, 1..=3) {
            return Err("Unsupported mesh protocol version".to_string());
        }
        match (
            self.protocol_version,
            self.tls_certificate_sha256.as_deref(),
        ) {
            (1, None) => {}
            (2, Some(value)) if valid_fingerprint(value) => {}
            (3, value) if self.relay_port != 0 && value.is_none_or(valid_fingerprint) => {}
            (3, _) => return Err("Invalid Beacon v3 relay port or TLS fingerprint".to_string()),
            (2, Some(_)) => return Err("Invalid mesh TLS certificate fingerprint".to_string()),
            (1, Some(_)) | (2, None) => {
                return Err("Mesh TLS fingerprint/version combination is invalid".to_string());
            }
            _ => unreachable!("protocol version checked above"),
        }

        let public_key_data = STANDARD
            .decode(&self.public_key)
            .map_err(|error| format!("Invalid mesh peer public key encoding: {error}"))?;

        let public_key_bytes: [u8; 32] = public_key_data
            .try_into()
            .map_err(|_| "Mesh peer public key must contain 32 bytes".to_string())?;

        let verifying_key = VerifyingKey::from_bytes(&public_key_bytes)
            .map_err(|error| format!("Invalid mesh peer Ed25519 key: {error}"))?;

        let signature_data = STANDARD
            .decode(&self.signature)
            .map_err(|error| format!("Invalid mesh announcement signature encoding: {error}"))?;

        let signature = Signature::from_slice(&signature_data)
            .map_err(|error| format!("Invalid mesh announcement signature: {error}"))?;

        let proof = announcement_proof(self)?;

        verifying_key
            .verify_strict(&proof, &signature)
            .map_err(|_| "Mesh announcement signature verification failed".to_string())
    }
}

/// A nearby Core discovered via a verified local network announcement —
/// distinct from [`crate::federation::SiblingDevice`] (same identity, learned
/// from the Directory) and [`crate::pairing::TrustedDevice`] (paired by this
/// identity's own owner). A mesh peer is a *different* identity's device,
/// found with no Directory involved.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct MeshPeer {
    pub identity: String,
    pub device_id: String,
    pub address: String,
    pub public_key: String,
    pub exchange_public_key: String,
    #[serde(default)]
    pub tls_certificate_sha256: Option<String>,
    #[serde(default = "default_relay_port")]
    pub relay_port: u16,
    pub last_seen_unix: u64,
}

/// The set of nearby identities currently reachable over the local network,
/// refreshed continuously by [`spawn_mesh_listener`] and periodically culled
/// of entries that have gone quiet (see [`MeshPeerTable::prune_stale`]).
pub struct MeshPeerTable {
    own_device_id: String,
    cache_path: PathBuf,
    peers: Mutex<HashMap<String, MeshPeer>>,
}

impl MeshPeerTable {
    pub fn new(own_device_id: String, base_dir: PathBuf) -> Self {
        let cache_path = base_dir.join(PEER_CACHE_FILENAME);
        let peers = if let Ok(data) = crate::state_seal::read_to_string(&cache_path) {
            serde_json::from_str(&data).unwrap_or_else(|_| HashMap::new())
        } else {
            HashMap::new()
        };

        Self {
            own_device_id,
            cache_path,
            peers: Mutex::new(peers),
        }
    }

    fn persist(&self) {
        if let Some(parent) = self.cache_path.parent()
            && fs::create_dir_all(parent).is_err()
        {
            return;
        }

        if let Ok(peers) = self.peers.lock()
            && let Ok(data) = serde_json::to_string(&*peers)
        {
            let _ = write_private_file(&self.cache_path, data);
        }
    }

    fn upsert(&self, peer: MeshPeer) {
        if peer.device_id == self.own_device_id {
            return;
        }

        self.peers
            .lock()
            .expect("mesh peer table lock")
            .insert(peer.identity.clone(), peer);

        self.persist();
    }

    /// The address of a specific identity, if it's been heard from
    /// recently — the local-mesh equivalent of `FederationClient::resolve`,
    /// used to skip the Directory entirely when a peer is right there.
    pub fn resolve(&self, identity: &str) -> Option<MeshPeer> {
        self.peers
            .lock()
            .expect("mesh peer table lock")
            .get(identity)
            .cloned()
    }

    pub fn snapshot(&self) -> Vec<MeshPeer> {
        let mut peers: Vec<MeshPeer> = self
            .peers
            .lock()
            .expect("mesh peer table lock")
            .values()
            .cloned()
            .collect();

        peers.sort_by(|a, b| a.identity.cmp(&b.identity));
        peers
    }

    /// Drops any peer not heard from within `max_age_secs` — a phone that
    /// left the room, or a festival-goer who walked out of range.
    pub fn prune_stale(&self, max_age_secs: u64) {
        let cutoff = now_unix().saturating_sub(max_age_secs);
        let mut peers = self.peers.lock().expect("mesh peer table lock");
        let before = peers.len();
        peers.retain(|_, peer| peer.last_seen_unix >= cutoff);
        let changed = peers.len() != before;
        drop(peers);

        if changed {
            self.persist();
        }
    }
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

fn valid_fingerprint(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn default_relay_port() -> u16 {
    MESH_RELAY_PORT
}

fn announcement_proof(announcement: &MeshAnnouncement) -> AppResult<Vec<u8>> {
    match (
        announcement.protocol_version,
        announcement.tls_certificate_sha256.as_deref(),
    ) {
        (1, None) => serde_json::to_vec(&MeshAnnouncementProofV1 {
            protocol_version: announcement.protocol_version,
            identity: &announcement.identity,
            device_id: &announcement.device_id,
            public_key: &announcement.public_key,
            exchange_public_key: &announcement.exchange_public_key,
            http_port: announcement.http_port,
            announced_at_unix: announcement.announced_at_unix,
        }),
        (2, Some(fingerprint)) => serde_json::to_vec(&MeshAnnouncementProofV2 {
            protocol_version: announcement.protocol_version,
            identity: &announcement.identity,
            device_id: &announcement.device_id,
            public_key: &announcement.public_key,
            exchange_public_key: &announcement.exchange_public_key,
            http_port: announcement.http_port,
            tls_certificate_sha256: fingerprint,
            announced_at_unix: announcement.announced_at_unix,
        }),
        (3, fingerprint) => serde_json::to_vec(&MeshAnnouncementProofV3 {
            protocol_version: announcement.protocol_version,
            identity: &announcement.identity,
            device_id: &announcement.device_id,
            public_key: &announcement.public_key,
            exchange_public_key: &announcement.exchange_public_key,
            http_port: announcement.http_port,
            relay_port: announcement.relay_port,
            tls_certificate_sha256: fingerprint,
            announced_at_unix: announcement.announced_at_unix,
        }),
        _ => return Err("Mesh TLS fingerprint/version combination is invalid".to_string()),
    }
    .map_err(|error| format!("Could not serialize mesh announcement proof: {error}"))
}

fn build_announcement(
    identity: &str,
    device_id: &str,
    http_port: u16,
    relay_port: u16,
    tls_certificate_sha256: Option<&str>,
    keys: &DeviceKeys,
) -> AppResult<MeshAnnouncement> {
    let public_key = keys.public_key_base64();
    let exchange_public_key = keys.exchange_public_key_base64();
    let announced_at_unix = now_unix();

    let mut announcement = MeshAnnouncement {
        protocol_version: 3,
        identity: identity.to_string(),
        device_id: device_id.to_string(),
        public_key,
        exchange_public_key,
        http_port,
        relay_port,
        tls_certificate_sha256: tls_certificate_sha256.map(str::to_string),
        announced_at_unix,
        signature: String::new(),
    };
    let proof = announcement_proof(&announcement)?;
    announcement.signature = keys.sign_base64(&proof);
    Ok(announcement)
}

// Each announcement is a synapse firing. The mesh is the brain remembering
// which other brains are nearby. The neon hums through every node.
/// Periodically broadcasts this device's signed presence on the local
/// subnet. A bind or broadcast failure (e.g. no IPv4 network at all) is
/// logged and retried rather than treated as fatal — mesh discovery is a
/// nice-to-have layered on top of a working Core, not a startup requirement.
pub fn spawn_mesh_announcer(
    identity: String,
    device_id: String,
    http_port: u16,
    relay_port: u16,
    tls_certificate_sha256: Option<String>,
    keys: DeviceKeys,
    endpoint: BeaconEndpoint,
) {
    tokio::spawn(async move {
        loop {
            if let Err(error) = announce_once(
                &identity,
                &device_id,
                http_port,
                relay_port,
                tls_certificate_sha256.as_deref(),
                &keys,
                &endpoint,
            )
            .await
            {
                eprintln!("Mesh announcement failed: {error}");
            }

            tokio::time::sleep(std::time::Duration::from_secs(ANNOUNCE_INTERVAL_SECS)).await;
        }
    });
}

async fn announce_once(
    identity: &str,
    device_id: &str,
    http_port: u16,
    relay_port: u16,
    tls_certificate_sha256: Option<&str>,
    keys: &DeviceKeys,
    endpoint: &BeaconEndpoint,
) -> AppResult<()> {
    let announcement = build_announcement(
        identity,
        device_id,
        http_port,
        relay_port,
        tls_certificate_sha256,
        keys,
    )?;
    let payload = serde_json::to_vec(&announcement)
        .map_err(|error| format!("Could not serialize mesh announcement: {error}"))?;

    let socket = UdpSocket::bind("0.0.0.0:0")
        .await
        .map_err(|error| format!("Could not open a socket to announce on: {error}"))?;

    socket
        .set_broadcast(true)
        .map_err(|error| format!("Could not enable broadcast: {error}"))?;

    socket
        .send_to(&payload, (endpoint.address.as_str(), endpoint.port))
        .await
        .map_err(|error| format!("Could not send mesh announcement: {error}"))?;

    Ok(())
}

fn reusable_announcement_socket(announce_port: u16) -> AppResult<UdpSocket> {
    let socket = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))
        .map_err(|error| format!("Could not create Beacon listener socket: {error}"))?;
    socket
        .set_reuse_address(true)
        .map_err(|error| format!("Could not enable Beacon address reuse: {error}"))?;
    #[cfg(unix)]
    socket
        .set_reuse_port(true)
        .map_err(|error| format!("Could not enable Beacon port reuse: {error}"))?;
    socket
        .set_nonblocking(true)
        .map_err(|error| format!("Could not make Beacon listener nonblocking: {error}"))?;
    socket
        .bind(&SocketAddr::from(([0, 0, 0, 0], announce_port)).into())
        .map_err(|error| format!("Could not bind Beacon announcement port: {error}"))?;
    let std_socket: std::net::UdpSocket = socket.into();
    UdpSocket::from_std(std_socket)
        .map_err(|error| format!("Could not adopt Beacon listener socket: {error}"))
}

/// Listens for other Cores' announcements and keeps `table` up to date.
/// Runs for the lifetime of the process; a single malformed or unverifiable
/// datagram (whether corrupt, foreign, or an attempted forgery) is dropped
/// and logged, never allowed to take the listener down.
// Every brain on the subnet is listening. No agenda — just presence.
pub fn spawn_mesh_listener(table: std::sync::Arc<MeshPeerTable>, announce_port: u16) {
    tokio::spawn(async move {
        let socket = match reusable_announcement_socket(announce_port) {
            Ok(socket) => socket,
            Err(error) => {
                eprintln!("Mesh listener could not bind: {error}");
                return;
            }
        };

        let mut buffer = vec![0u8; MAX_ANNOUNCEMENT_BYTES];

        loop {
            let (length, sender) = match socket.recv_from(&mut buffer).await {
                Ok(received) => received,
                Err(error) => {
                    eprintln!("Mesh listener read failed: {error}");
                    continue;
                }
            };

            if let Err(error) = handle_datagram(&table, &buffer[..length], sender) {
                eprintln!("Ignored mesh announcement from {sender}: {error}");
            }
        }
    });
}

fn handle_datagram(table: &MeshPeerTable, datagram: &[u8], sender: SocketAddr) -> AppResult<()> {
    let announcement: MeshAnnouncement = serde_json::from_slice(datagram)
        .map_err(|error| format!("Malformed mesh announcement: {error}"))?;

    announcement.verify()?;

    table.upsert(MeshPeer {
        identity: announcement.identity,
        device_id: announcement.device_id,
        address: format!(
            "{}://{}:{}",
            if announcement.tls_certificate_sha256.is_some() {
                "https"
            } else {
                "http"
            },
            sender.ip(),
            announcement.http_port
        ),
        public_key: announcement.public_key,
        exchange_public_key: announcement.exchange_public_key,
        tls_certificate_sha256: announcement.tls_certificate_sha256,
        relay_port: if announcement.relay_port == 0 {
            MESH_RELAY_PORT
        } else {
            announcement.relay_port
        },
        last_seen_unix: now_unix(),
    });

    Ok(())
}

/// Extracts the bare IP from a [`MeshPeer::address`] (stored as an HTTP(S)
/// URL by [`handle_datagram`]) — the envelope relay path
/// talks to the peer's [`MESH_RELAY_PORT`], not its HTTP port, so the
/// scheme/port half of the stored address isn't what we want here.
fn peer_ip(address: &str) -> Option<std::net::IpAddr> {
    address
        .strip_prefix("http://")
        .or_else(|| address.strip_prefix("https://"))?
        .rsplit_once(':')
        .and_then(|(host, _port)| host.parse().ok())
}

/// Sends a `MacksieEnvelope` (already wrapped for relay via
/// `protocol::build_relay`) directly over UDP to a known mesh peer's
/// [`MESH_RELAY_PORT`] — this is what makes relay actually flow over the
/// mesh instead of only ever falling back to HTTP. Best-effort and
/// fire-and-forget, matching the rest of mesh transport: a successful
/// return means the datagram was handed to the local socket, not that the
/// peer received or acted on it.
pub async fn send_envelope_via_mesh(peer: &MeshPeer, envelope: &MacksieEnvelope) -> AppResult<()> {
    let ip = peer_ip(&peer.address)
        .ok_or_else(|| format!("Could not parse mesh peer address: {}", peer.address))?;

    send_envelope_to(ip, peer.relay_port, envelope).await
}

/// The actual send, parameterized over the destination port so tests can
/// target an ephemeral port instead of the real, well-known
/// [`MESH_RELAY_PORT`] — binding that fixed port in a test would collide
/// with an actually-running Core on the same machine.
async fn send_envelope_to(
    ip: std::net::IpAddr,
    port: u16,
    envelope: &MacksieEnvelope,
) -> AppResult<()> {
    let payload = serde_json::to_vec(envelope)
        .map_err(|error| format!("Could not serialize relay envelope: {error}"))?;

    if payload.len() > MAX_ENVELOPE_DATAGRAM_BYTES {
        return Err(format!(
            "Relay envelope ({} bytes) exceeds the {MAX_ENVELOPE_DATAGRAM_BYTES} byte mesh \
             datagram limit — falls back to HTTP relay instead",
            payload.len()
        ));
    }

    let socket = UdpSocket::bind("0.0.0.0:0")
        .await
        .map_err(|error| format!("Could not open a socket to relay on: {error}"))?;

    socket
        .send_to(&payload, (ip, port))
        .await
        .map_err(|error| format!("Could not send relay envelope over mesh: {error}"))?;

    Ok(())
}

/// Listens for `MacksieEnvelope`s relayed by other Cores over the mesh and
/// forwards each successfully-decoded one to `envelope_tx` for processing
/// (real processing — continuing the relay, or recognizing delivery —
/// lives with `AppState` in `server.rs`, which this lower-level transport
/// module deliberately doesn't depend on). Mirrors `spawn_mesh_listener`'s
/// posture: a malformed or oversized datagram is dropped and logged, never
/// allowed to take the listener down.
pub fn spawn_mesh_relay_listener(relay_port: u16, envelope_tx: UnboundedSender<MacksieEnvelope>) {
    tokio::spawn(async move {
        let socket = match UdpSocket::bind(("0.0.0.0", relay_port)).await {
            Ok(socket) => socket,
            Err(error) => {
                eprintln!("Mesh relay listener could not bind: {error}");
                return;
            }
        };

        run_relay_listener(socket, envelope_tx).await;
    });
}

/// The listener's actual receive loop, split out from [`spawn_mesh_relay_listener`]
/// so tests can drive it against a socket bound to an ephemeral port rather
/// than the real [`MESH_RELAY_PORT`].
async fn run_relay_listener(socket: UdpSocket, envelope_tx: UnboundedSender<MacksieEnvelope>) {
    let mut buffer = vec![0u8; MAX_ENVELOPE_DATAGRAM_BYTES];

    loop {
        let (length, sender) = match socket.recv_from(&mut buffer).await {
            Ok(received) => received,
            Err(error) => {
                eprintln!("Mesh relay listener read failed: {error}");
                continue;
            }
        };

        match serde_json::from_slice::<MacksieEnvelope>(&buffer[..length]) {
            Ok(envelope) => {
                if envelope_tx.send(envelope).is_err() {
                    // Receiver dropped (Core shutting down) — nothing
                    // left to hand envelopes to.
                    return;
                }
            }
            Err(error) => {
                eprintln!("Ignored malformed relay envelope from {sender}: {error}");
            }
        }
    }
}

/// Periodically drops mesh peers that have gone quiet, so a peer table
/// never grows to reflect devices that left hours ago.
pub fn spawn_mesh_pruner(table: std::sync::Arc<MeshPeerTable>) {
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(STALE_AFTER_SECS / 3)).await;
            table.prune_stale(STALE_AFTER_SECS);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};
    use getrandom::{SysRng, rand_core::UnwrapErr};
    use tempfile::tempdir;

    fn generate_key() -> SigningKey {
        let mut random = UnwrapErr(SysRng);
        SigningKey::generate(&mut random)
    }

    fn signed_announcement(signing_key: &SigningKey, device_id: &str) -> MeshAnnouncement {
        let public_key = STANDARD.encode(signing_key.verifying_key().to_bytes());
        let exchange_public_key = "irrelevant-for-this-test".to_string();

        let mut announcement = MeshAnnouncement {
            protocol_version: 1,
            identity: "scarlett.macksie.com".to_string(),
            device_id: device_id.to_string(),
            public_key,
            exchange_public_key,
            http_port: 7332,
            relay_port: MESH_RELAY_PORT,
            tls_certificate_sha256: None,
            announced_at_unix: 1,
            signature: String::new(),
        };

        let proof = announcement_proof(&announcement).expect("serialize proof");

        let signature: Signature = signing_key.sign(&proof);
        announcement.signature = STANDARD.encode(signature.to_bytes());
        announcement
    }

    #[test]
    fn verifies_correctly_signed_announcement() {
        let key = generate_key();
        let announcement = signed_announcement(&key, "device-a");
        announcement.verify().expect("valid signature must verify");
    }

    #[test]
    fn rejects_tampered_announcement() {
        let key = generate_key();
        let mut announcement = signed_announcement(&key, "device-a");
        announcement.identity = "attacker.macksie.com".to_string();

        let error = announcement
            .verify()
            .expect_err("tampered announcement must fail");
        assert!(error.contains("signature verification failed"));
    }

    #[test]
    fn tls_announcement_binds_pin_and_resolves_as_https() {
        let directory = tempdir().expect("temporary directory");
        let table = MeshPeerTable::new("own-device".to_string(), directory.path().to_path_buf());
        let keys = test_device_keys();
        let fingerprint = "ab".repeat(32);
        let announcement = build_announcement(
            "scarlett.macksie.com",
            "device-s",
            7332,
            MESH_RELAY_PORT,
            Some(&fingerprint),
            &keys,
        )
        .expect("build TLS announcement");
        announcement.verify().expect("verify TLS announcement");
        assert_eq!(announcement.protocol_version, 3);
        assert_eq!(announcement.relay_port, MESH_RELAY_PORT);
        let payload = serde_json::to_vec(&announcement).expect("serialize announcement");
        let sender: SocketAddr = "192.0.2.50:9999".parse().expect("sender address");
        handle_datagram(&table, &payload, sender).expect("accept TLS announcement");

        let peer = table
            .resolve("scarlett.macksie.com")
            .expect("resolved peer");
        assert_eq!(peer.address, "https://192.0.2.50:7332");
        assert_eq!(
            peer.tls_certificate_sha256.as_deref(),
            Some(fingerprint.as_str())
        );

        let mut tampered = announcement.clone();
        tampered.tls_certificate_sha256 = Some("cd".repeat(32));
        assert!(
            tampered
                .verify()
                .unwrap_err()
                .contains("signature verification")
        );

        let mut relay_tamper = announcement;
        relay_tamper.relay_port = relay_tamper.relay_port.saturating_add(1);
        assert!(
            relay_tamper
                .verify()
                .unwrap_err()
                .contains("signature verification")
        );
    }

    #[test]
    fn table_ignores_own_device() {
        let directory = tempdir().expect("temporary directory");
        let table = MeshPeerTable::new("own-device".to_string(), directory.path().to_path_buf());
        table.upsert(MeshPeer {
            identity: "maxwell.macksie.com".to_string(),
            device_id: "own-device".to_string(),
            address: "http://127.0.0.1:7332".to_string(),
            public_key: "k".to_string(),
            exchange_public_key: "x".to_string(),
            tls_certificate_sha256: None,
            relay_port: MESH_RELAY_PORT,
            last_seen_unix: now_unix(),
        });

        assert!(table.resolve("maxwell.macksie.com").is_none());
        assert!(table.snapshot().is_empty());
    }

    #[test]
    fn table_resolves_and_prunes_peers() {
        let directory = tempdir().expect("temporary directory");
        let table = MeshPeerTable::new("own-device".to_string(), directory.path().to_path_buf());
        table.upsert(MeshPeer {
            identity: "scarlett.macksie.com".to_string(),
            device_id: "device-a".to_string(),
            address: "http://192.168.1.42:7332".to_string(),
            public_key: "k".to_string(),
            exchange_public_key: "x".to_string(),
            tls_certificate_sha256: None,
            relay_port: MESH_RELAY_PORT,
            last_seen_unix: now_unix(),
        });

        assert!(table.resolve("scarlett.macksie.com").is_some());
        assert_eq!(table.snapshot().len(), 1);

        // A peer last seen far in the past is pruned.
        table.upsert(MeshPeer {
            identity: "stale.macksie.com".to_string(),
            device_id: "device-b".to_string(),
            address: "http://192.168.1.43:7332".to_string(),
            public_key: "k".to_string(),
            exchange_public_key: "x".to_string(),
            tls_certificate_sha256: None,
            relay_port: MESH_RELAY_PORT,
            last_seen_unix: 1,
        });

        table.prune_stale(STALE_AFTER_SECS);
        assert!(table.resolve("stale.macksie.com").is_none());
        assert!(table.resolve("scarlett.macksie.com").is_some());
    }

    #[test]
    fn handle_datagram_rejects_malformed_payload() {
        let directory = tempdir().expect("temporary directory");
        let table = MeshPeerTable::new("own-device".to_string(), directory.path().to_path_buf());
        let sender: SocketAddr = "192.168.1.99:9999".parse().expect("valid socket address");

        let error = handle_datagram(&table, b"not json", sender)
            .expect_err("malformed payload must be rejected");
        assert!(error.contains("Malformed mesh announcement"));
    }

    #[test]
    fn handle_datagram_accepts_valid_announcement_and_derives_address() {
        let directory = tempdir().expect("temporary directory");
        let table = MeshPeerTable::new("own-device".to_string(), directory.path().to_path_buf());
        let key = generate_key();
        let announcement = signed_announcement(&key, "device-a");
        let payload = serde_json::to_vec(&announcement).expect("serialize");
        let sender: SocketAddr = "192.168.1.50:9999".parse().expect("valid socket address");

        handle_datagram(&table, &payload, sender).expect("valid datagram must be accepted");

        let peer = table
            .resolve("scarlett.macksie.com")
            .expect("peer must be resolvable");
        assert_eq!(peer.address, "http://192.168.1.50:7332");
    }

    fn test_envelope(keys: &DeviceKeys) -> MacksieEnvelope {
        MacksieEnvelope::signed(
            crate::protocol::MessageType::Heartbeat,
            "maxwell.macksie.com".to_string(),
            "device-m".to_string(),
            None,
            serde_json::json!({"alive": true}),
            keys,
        )
        .expect("sign test envelope")
    }

    fn test_device_keys() -> DeviceKeys {
        let dir = tempdir().expect("temp dir");
        crate::crypto::load_or_create_device_keys(&dir.path().join("keys.json")).expect("keys")
    }

    #[test]
    fn peer_ip_parses_stored_http_address() {
        assert_eq!(
            peer_ip("http://192.168.1.50:7332"),
            Some("192.168.1.50".parse().unwrap())
        );
    }

    #[test]
    fn peer_ip_rejects_addresses_without_the_expected_scheme() {
        assert!(peer_ip("192.168.1.50:7332").is_none());
        assert!(peer_ip("not an address").is_none());
    }

    #[tokio::test]
    async fn send_envelope_via_mesh_rejects_unparseable_peer_address() {
        let keys = test_device_keys();
        let envelope = test_envelope(&keys);

        let peer = MeshPeer {
            identity: "scarlett.macksie.com".to_string(),
            device_id: "device-s".to_string(),
            address: "not-a-real-address".to_string(),
            public_key: "k".to_string(),
            exchange_public_key: "x".to_string(),
            tls_certificate_sha256: None,
            relay_port: MESH_RELAY_PORT,
            last_seen_unix: now_unix(),
        };

        let error = send_envelope_via_mesh(&peer, &envelope)
            .await
            .expect_err("unparseable address must fail");
        assert!(error.contains("Could not parse mesh peer address"));
    }

    #[tokio::test]
    async fn send_envelope_via_mesh_rejects_oversized_envelope() {
        let keys = test_device_keys();
        let mut envelope = test_envelope(&keys);
        // Not a validly-signed oversized envelope (that would need
        // MAX_PAYLOAD_BYTES-sized signing, far larger than needed here) —
        // just large enough post-serialization to trip the datagram-size
        // guard, which runs before any signature is checked on send.
        envelope.payload = serde_json::json!({"padding": "x".repeat(MAX_ENVELOPE_DATAGRAM_BYTES)});

        let peer = MeshPeer {
            identity: "scarlett.macksie.com".to_string(),
            device_id: "device-s".to_string(),
            address: "http://127.0.0.1:7332".to_string(),
            public_key: "k".to_string(),
            exchange_public_key: "x".to_string(),
            tls_certificate_sha256: None,
            relay_port: MESH_RELAY_PORT,
            last_seen_unix: now_unix(),
        };

        let error = send_envelope_via_mesh(&peer, &envelope)
            .await
            .expect_err("oversized envelope must be rejected");
        assert!(error.contains("exceeds"));
    }

    #[tokio::test]
    async fn spawn_mesh_relay_listener_forwards_decoded_envelopes() {
        let keys = test_device_keys();
        let envelope = test_envelope(&keys);

        // Bind an ephemeral port directly rather than going through
        // spawn_mesh_relay_listener/send_envelope_via_mesh, which both
        // hard-code the real MESH_RELAY_PORT — binding that fixed port in
        // a test would collide with an actually-running Core on this
        // machine (this is a real, not hypothetical, failure mode: it
        // broke this test the first time a Core was redeployed with this
        // feature while the test suite ran).
        let socket = UdpSocket::bind("127.0.0.1:0")
            .await
            .expect("bind ephemeral test socket");
        let port = socket.local_addr().expect("local addr").port();

        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        tokio::spawn(run_relay_listener(socket, tx));

        send_envelope_to("127.0.0.1".parse().unwrap(), port, &envelope)
            .await
            .expect("send must succeed");

        let received = tokio::time::timeout(std::time::Duration::from_secs(2), rx.recv())
            .await
            .expect("must receive before timeout")
            .expect("channel must yield an envelope");
        assert_eq!(received.envelope_id, envelope.envelope_id);
    }

    #[tokio::test]
    async fn peer_advertised_relay_port_drives_udp_delivery() {
        let keys = test_device_keys();
        let envelope = test_envelope(&keys);
        let socket = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let relay_port = socket.local_addr().unwrap().port();
        let peer = MeshPeer {
            identity: "scarlett.macksie.com".to_string(),
            device_id: "device-s".to_string(),
            address: "http://127.0.0.1:7332".to_string(),
            public_key: "k".to_string(),
            exchange_public_key: "x".to_string(),
            tls_certificate_sha256: None,
            relay_port,
            last_seen_unix: now_unix(),
        };

        send_envelope_via_mesh(&peer, &envelope).await.unwrap();
        let mut buffer = vec![0_u8; MAX_ENVELOPE_DATAGRAM_BYTES];
        let (length, _) = tokio::time::timeout(
            std::time::Duration::from_secs(2),
            socket.recv_from(&mut buffer),
        )
        .await
        .unwrap()
        .unwrap();
        let received: MacksieEnvelope = serde_json::from_slice(&buffer[..length]).unwrap();
        assert_eq!(received.envelope_id, envelope.envelope_id);
    }
}
