//! The Hands runner service (DESIGN §9): loads config, builds
//! the trust set, listens and/or connects, and exchanges
//! Geometry with a peer. No screen backend is compiled in yet
//! (later lanes add them), so crossings are logged as plain
//! status lines instead of performed — the skeleton every
//! later lane builds on.

use crate::config::{HandsConfig, Role};
use crate::deskflow::Attestation;
use crate::keys::{KeySource, SecretServiceKey};
use crate::proto::Frame;
use crate::transport::{SecureStream, TrustSet};
use tokio::net::TcpListener;

/// Builds the trust set from config peers, merging the lab
/// door when `MACKSIE_HANDS_TRUST_FILE` points at a JSON file
/// of `{name: spki_b64}` (DESIGN §5's test-harness door).
pub fn build_trust(config: &HandsConfig) -> Result<TrustSet, String> {
    let mut trust = TrustSet::from_peers(&config.peers);
    if let Ok(path) = std::env::var("MACKSIE_HANDS_TRUST_FILE") {
        if !path.is_empty() {
            let text = std::fs::read_to_string(&path)
                .map_err(|e| format!("The Hands lab trust file could not be read: {e}"))?;
            let extra: std::collections::HashMap<String, String> = serde_json::from_str(&text)
                .map_err(|e| format!("The Hands lab trust file does not read true: {e}"))?;
            trust.merge_extra(extra);
        }
    }
    Ok(trust)
}

/// The neighbour this machine would cross to, per the config
/// row — used for the skeleton's "would cross" status line.
fn neighbour_name(config: &HandsConfig) -> Option<String> {
    let idx = config.screens.iter().position(|n| n == &config.name)?;
    // Host crosses right first, then left; a guest is crossed
    // to from its neighbour, so report the host-side neighbour.
    config
        .screens
        .get(idx + 1)
        .or_else(|| idx.checked_sub(1).and_then(|i| config.screens.get(i)))
        .cloned()
}

/// Runs one established connection: sends our Geometry,
/// answers Ping with Pong, logs what the peer tells us, and
/// logs the crossing this skeleton would perform.
async fn run_connection(
    config: &HandsConfig,
    size: (u32, u32),
    key: &dyn KeySource,
    mut conn: SecureStream,
) -> Result<(), String> {
    let peer = conn.peer_name().to_string();
    println!("hands: connected to {peer}");
    conn.send(&Frame::Geometry { w: size.0, h: size.1 }).await?;
    // INTEGRATION §4.2 carrier 1: after the authenticated
    // handshake, attest our own Deskflow fingerprint so the
    // peer can seed it without a dialog. Only when a local
    // Deskflow cert already exists — the seeder never makes
    // or overwrites one (§4.3).
    {
        let settings = crate::deskflow::deskflow_settings_dir_from_env();
        let pem = crate::deskflow::cert_path(&settings);
        if pem.exists() {
            match crate::deskflow::local_fingerprint(&pem) {
                Ok(fp) => {
                    let spki = key.spki_b64()?;
                    let device_id = crate::deskflow::device_id_for_spki(&spki);
                    match Attestation::form(&device_id, &fp, key) {
                        Ok(att) => {
                            let _ = conn
                                .send(&Frame::DeskflowAttestation {
                                    device_id: att.device_id,
                                    fp_hex: att.fp_hex,
                                    signature: att.signature,
                                })
                                .await;
                        }
                        Err(e) => println!("hands: {e}"),
                    }
                }
                Err(e) => println!("hands: {e}"),
            }
        }
    }
    if config.role == Role::Host {
        if let Some(next) = neighbour_name(config) {
            println!("hands: mouse would cross to {next} (no screen backend yet)");
        }
    }
    loop {
        match conn.recv().await {
            Ok(Frame::Geometry { w, h }) => {
                println!("hands: {peer} screen is {w}x{h}");
            }
            Ok(Frame::Ping) => {
                conn.send(&Frame::Pong).await?;
            }
            Ok(Frame::Pong) => {}
            Ok(Frame::DeskflowAttestation { device_id, fp_hex, signature }) => {
                // Verify against the SPKI the config/trust set
                // holds for this peer (§4.1), then seed both
                // local DBs + ledger (§4.3/§4.5.4). Anything
                // unverified writes nothing (§4.4).
                let att = Attestation { device_id, fp_hex, signature };
                let peer_spki = config.peer(&peer).map(|p| p.spki_b64.clone());
                match peer_spki {
                    Some(spki) if att.verify(&spki) => {
                        let settings = crate::deskflow::deskflow_settings_dir_from_env();
                        let now = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map(|d| d.as_secs() as i64)
                            .unwrap_or(0);
                        match crate::deskflow::seed_peer_with_ledger(&settings, &peer, &att, now) {
                            Ok((s, c)) if s || c => println!(
                                "hands: {peer}'s Deskflow key is now trusted here"
                            ),
                            Ok(_) => println!(
                                "hands: {peer}'s Deskflow key was already trusted here"
                            ),
                            Err(e) => println!("hands: {e}"),
                        }
                    }
                    _ => println!(
                        "hands: {peer} offered a Deskflow key that did not check out — nothing was trusted"
                    ),
                }
            }
            Ok(Frame::Enter { x, y }) => {
                println!("hands: mouse would enter {peer} at {x},{y} (no screen backend yet)");
            }
            Ok(Frame::Bye) => {
                println!("hands: {peer} said goodbye");
                break;
            }
            Ok(other) => {
                println!("hands: {peer} sent {other:?} (no screen backend yet)");
            }
            Err(e) => {
                println!("hands: connection to {peer} ended: {e}");
                break;
            }
        }
    }
    Ok(())
}

/// Runs the service until the process is stopped. `size` is
/// this machine's logical desktop size (from `--size` or
/// config); it is only reported to peers in this skeleton.
pub async fn run(
    config: HandsConfig,
    size: (u32, u32),
    key: &dyn KeySource,
) -> Result<(), String> {
    let trust = build_trust(&config)?;
    match config.role {
        Role::Off => {
            println!("hands: off on {} — set a role in the Hands settings to start", config.name);
            Ok(())
        }
        Role::Guest => {
            let port = config
                .peers
                .first()
                .map(|p| p.port)
                .unwrap_or(7339);
            let listener = TcpListener::bind(("0.0.0.0", port))
                .await
                .map_err(|e| format!("Hands could not listen on port {port}: {e}"))?;
            println!("hands: {} is ready to be driven — listening on port {port}", config.name);
            loop {
                let conn = crate::transport::accept(
                    &listener,
                    &config.name,
                    None,
                    key,
                    &trust,
                )
                .await?;
                run_connection(&config, size, key, conn).await?;
            }
        }
        Role::Host => {
            // Connect to every peer in the row that is not us.
            let peers: Vec<_> = config
                .peers
                .iter()
                .filter(|p| p.name != config.name)
                .cloned()
                .collect();
            if peers.is_empty() {
                println!("hands: {} is the host but has no other computers in its settings yet", config.name);
                return Ok(());
            }
            for peer in peers {
                match crate::transport::connect(&peer, &config.name, None, key, &trust).await {
                    Ok(conn) => {
                        let _ = run_connection(&config, size, key, conn).await;
                    }
                    Err(e) => println!("hands: {e}"),
                }
            }
            Ok(())
        }
    }
}

/// Convenience for the runner binary: production key source
/// (the machine's Secret Service device key).
pub fn production_key() -> SecretServiceKey {
    SecretServiceKey
}
