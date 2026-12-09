//! Deskflow trust seeding (INTEGRATION.md §4, §4.5 additions
//! 1, 3 and 4).
//!
//! Deskflow's trust is a SHA-256 fingerprint of its own RSA
//! self-signed certificate (DER encoding of the whole X.509
//! cert), kept as `v2:sha256:<hex>` lines in two plain-text
//! databases under `<settings>/tls/`: `trusted-servers` (read
//! by the client core) and `trusted-clients` (read by the
//! server core at PeerAuth). A Macksie device key cannot
//! *derive* that fingerprint (§4.0) — it *attests* it: the
//! device key signs the fingerprint, the attestation travels
//! over the already-authenticated B1 transport (§4.2), and a
//! verified fingerprint is appended to the local Deskflow DBs
//! (§4.3). Lines are never deleted automatically (§4.4); the
//! seeder keeps its own ledger so a founder-confirmed cleanup
//! can later name exactly the lines the seeder wrote (§4.5.4).

use crate::config::Peer;
use crate::keys::{decode_b64_lenient, verify_signature_b64};
use ring::digest::{Context, SHA256};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The domain string that opens every attestation (§4.1).
pub const ATTESTATION_DOMAIN: &str = "macksie-hands-fp-v1";

fn sha256_hex(bytes: &[u8]) -> String {
    let mut ctx = Context::new(&SHA256);
    ctx.update(bytes);
    ctx.finish().as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

/// The Core's device id for a device public key:
/// `dev-` + the first 12 hex chars of the SHA-256 of the SPKI
/// base64 string (`core/src/accounts.rs::device_id_for_key`,
/// mirrored — the Core is the authority for the shape).
pub fn device_id_for_spki(spki_b64: &str) -> String {
    format!("dev-{}", &sha256_hex(spki_b64.as_bytes())[..12])
}

// ---- Addition 1: fingerprint computation + DB handling ----

/// Extracts the certificate DER from a Deskflow PEM file.
/// The file holds the private key first, then the cert
/// (`Settings::Security::Certificate`, §3.1); the fingerprint
/// is over the cert's DER alone (§3.2).
pub fn cert_der_from_pem(pem_text: &str) -> Result<Vec<u8>, String> {
    let begin = pem_text
        .find("-----BEGIN CERTIFICATE-----")
        .ok_or_else(|| "That Deskflow certificate file has no certificate in it.".to_string())?;
    let rest = &pem_text[begin + "-----BEGIN CERTIFICATE-----".len()..];
    let end = rest
        .find("-----END CERTIFICATE-----")
        .ok_or_else(|| "That Deskflow certificate file does not read true.".to_string())?;
    let b64: String = rest[..end].chars().filter(|c| !c.is_whitespace()).collect();
    decode_b64_lenient(&b64)
        .ok_or_else(|| "That Deskflow certificate does not read true.".to_string())
}

/// The Deskflow fingerprint of a PEM file's certificate:
/// SHA-256 over the cert DER, lowercase hex (§3.2). Matches
/// `openssl x509 -fingerprint -sha256` over the same cert.
pub fn fingerprint_hex_from_pem(pem_text: &str) -> Result<String, String> {
    Ok(sha256_hex(&cert_der_from_pem(pem_text)?))
}

/// Reads this machine's Deskflow certificate at `pem_path`
/// and answers its fingerprint hex.
pub fn local_fingerprint(pem_path: &Path) -> Result<String, String> {
    let text = std::fs::read_to_string(pem_path).map_err(|e| {
        format!("Your Deskflow certificate at {} could not be read: {e}", pem_path.display())
    })?;
    fingerprint_hex_from_pem(&text)
}

/// Deskflow's settings directory for a user: `$XDG_CONFIG_HOME/
/// Deskflow`, falling back to `~/.config/Deskflow` (§3.3).
pub fn deskflow_settings_dir(config_home: Option<&Path>, home: Option<&Path>) -> PathBuf {
    let base = config_home
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| home.map(|h| h.join(".config")).unwrap_or_else(|| PathBuf::from("~/.config")));
    base.join("Deskflow")
}

/// The settings directory from this process's environment.
pub fn deskflow_settings_dir_from_env() -> PathBuf {
    let cfg = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute());
    let home = std::env::var_os("HOME").map(PathBuf::from);
    deskflow_settings_dir(cfg.as_deref(), home.as_deref())
}

pub fn tls_dir(settings_dir: &Path) -> PathBuf {
    settings_dir.join("tls")
}
pub fn cert_path(settings_dir: &Path) -> PathBuf {
    tls_dir(settings_dir).join("deskflow.pem")
}
pub fn trusted_servers_path(settings_dir: &Path) -> PathBuf {
    tls_dir(settings_dir).join("trusted-servers")
}
pub fn trusted_clients_path(settings_dir: &Path) -> PathBuf {
    tls_dir(settings_dir).join("trusted-clients")
}

/// The DB line for a fingerprint (§3.2): `v2:sha256:<hex>`.
pub fn db_line(fp_hex: &str) -> String {
    format!("v2:sha256:{}", fp_hex.to_lowercase())
}

fn is_valid_fp(fp_hex: &str) -> bool {
    fp_hex.len() == 64 && fp_hex.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Appends `fp_hex` to the fingerprint DB at `path` if its
/// line is not already there (§4.3): existing lines are
/// preserved verbatim and in order, the write is atomic
/// (temp file in the same directory + rename), and the file
/// is left at 0644 — fingerprints are public hashes, never
/// private material. Answers true when a line was added.
pub fn seed_fingerprint(path: &Path, fp_hex: &str) -> Result<bool, String> {
    if !is_valid_fp(fp_hex) {
        return Err("That Deskflow fingerprint does not read true.".to_string());
    }
    let line = db_line(fp_hex);
    let existing = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => {
            return Err(format!(
                "The Deskflow trust list at {} could not be read: {e}",
                path.display()
            ))
        }
    };
    if existing.lines().any(|l| l == line) {
        return Ok(false);
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("The Deskflow tls folder could not be made: {e}"))?;
    }
    let mut text = existing;
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    text.push_str(&line);
    text.push('\n');
    write_atomic_0644(path, text.as_bytes())?;
    Ok(true)
}

fn write_atomic_0644(path: &Path, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write;
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    let tmp = dir.join(format!(".hands-seed-{}", std::process::id()));
    {
        let mut f = std::fs::File::create(&tmp)
            .map_err(|e| format!("The Deskflow trust list could not be written: {e}"))?;
        f.write_all(bytes)
            .map_err(|e| format!("The Deskflow trust list could not be written: {e}"))?;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o644));
    }
    std::fs::rename(&tmp, path)
        .map_err(|e| format!("The Deskflow trust list could not be saved: {e}"))
}

/// Seeds a verified peer fingerprint into both local DBs
/// (§4.3: with the any-role layout, both files on every
/// machine). Answers (added_to_servers, added_to_clients).
pub fn seed_peer(settings_dir: &Path, fp_hex: &str) -> Result<(bool, bool), String> {
    let s = seed_fingerprint(&trusted_servers_path(settings_dir), fp_hex)?;
    let c = seed_fingerprint(&trusted_clients_path(settings_dir), fp_hex)?;
    Ok((s, c))
}

// ---- Addition 2 (helpers): the attestation (§4.1) ----

/// The exact bytes a device key signs to attest a Deskflow
/// fingerprint: `"macksie-hands-fp-v1\n" + device_id + "\n"
/// + fp_hex_lower`.
pub fn attestation_bytes(device_id: &str, fp_hex: &str) -> Vec<u8> {
    format!("{ATTESTATION_DOMAIN}\n{device_id}\n{}", fp_hex.to_lowercase()).into_bytes()
}

/// A Deskflow fingerprint attestation, as carried by
/// `Frame::DeskflowAttestation` (§4.5.2).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Attestation {
    pub device_id: String,
    pub fp_hex: String,
    pub signature: String,
}

impl Attestation {
    /// Forms this machine's attestation, signed by its
    /// device key.
    pub fn form(
        device_id: &str,
        fp_hex: &str,
        key: &dyn crate::keys::KeySource,
    ) -> Result<Self, String> {
        if !is_valid_fp(fp_hex) {
            return Err("That Deskflow fingerprint does not read true.".to_string());
        }
        let fp = fp_hex.to_lowercase();
        let signature = key.sign_b64(&attestation_bytes(device_id, &fp))?;
        Ok(Attestation { device_id: device_id.to_string(), fp_hex: fp, signature })
    }

    /// Accepts this attestation only if the signing key is
    /// exactly the SPKI the device list holds for its
    /// `device_id` and the signature verifies over the
    /// attested bytes (§4.1).
    pub fn verify(&self, expected_spki_b64: &str) -> bool {
        is_valid_fp(&self.fp_hex)
            && device_id_for_spki(expected_spki_b64) == self.device_id
            && verify_signature_b64(
                expected_spki_b64,
                &attestation_bytes(&self.device_id, &self.fp_hex),
                &self.signature,
            )
    }
}

// ---- Addition 4: the seeder ledger (§4.5.4) ----

/// One line the seeder wrote, recorded so a founder-confirmed
/// cleanup can name it later (§4.4). The Deskflow DB itself
/// is anonymous; this ledger is the seeder's own record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LedgerEntry {
    /// Which DB the line went into: "servers" or "clients".
    pub db: String,
    /// The full DB line written, `v2:sha256:<hex>`.
    pub line: String,
    /// The peer computer's name.
    pub peer_name: String,
    /// The device id whose key attested the fingerprint.
    pub device_id: String,
    /// When it was seeded, unix seconds.
    pub seeded_at_unix: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SeederLedger {
    #[serde(default)]
    pub entries: Vec<LedgerEntry>,
}

pub fn ledger_path(settings_dir: &Path) -> PathBuf {
    tls_dir(settings_dir).join("hands-seeded.json")
}

impl SeederLedger {
    pub fn load_from(path: &Path) -> Result<Self, String> {
        match std::fs::read_to_string(path) {
            Ok(t) => serde_json::from_str(&t).map_err(|e| {
                format!("Your Hands seeding record at {} does not read true: {e}", path.display())
            }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(format!(
                "Your Hands seeding record at {} could not be read: {e}",
                path.display()
            )),
        }
    }

    pub fn save_to(&self, path: &Path) -> Result<(), String> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)
                .map_err(|e| format!("The Deskflow tls folder could not be made: {e}"))?;
        }
        let text = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Your Hands seeding record could not be written down: {e}"))?;
        crate::config::write_0600(path, text.as_bytes()).map_err(|e| {
            format!("Your Hands seeding record at {} could not be saved: {e}", path.display())
        })
    }

    /// Records a seeded line; an identical (db, line) pair is
    /// recorded once.
    pub fn record(&mut self, entry: LedgerEntry) {
        if !self.entries.iter().any(|e| e.db == entry.db && e.line == entry.line) {
            self.entries.push(entry);
        }
    }
}

/// Seeds a verified peer into both DBs and records exactly
/// the lines this call added in the ledger (§4.3 + §4.5.4).
/// Answers (added_to_servers, added_to_clients).
pub fn seed_peer_with_ledger(
    settings_dir: &Path,
    peer_name: &str,
    att: &Attestation,
    now_unix: i64,
) -> Result<(bool, bool), String> {
    let (s, c) = seed_peer(settings_dir, &att.fp_hex)?;
    if s || c {
        let lp = ledger_path(settings_dir);
        let mut ledger = SeederLedger::load_from(&lp)?;
        let line = db_line(&att.fp_hex);
        if s {
            ledger.record(LedgerEntry {
                db: "servers".into(),
                line: line.clone(),
                peer_name: peer_name.to_string(),
                device_id: att.device_id.clone(),
                seeded_at_unix: now_unix,
            });
        }
        if c {
            ledger.record(LedgerEntry {
                db: "clients".into(),
                line,
                peer_name: peer_name.to_string(),
                device_id: att.device_id.clone(),
                seeded_at_unix: now_unix,
            });
        }
        ledger.save_to(&lp)?;
    }
    Ok((s, c))
}

// ---- Addition 3: the device-list adapter (§4.5.3) ----

/// Maps a Core `GET /api/v1/accounts/devices` response to
/// Hands peers: only `class == "desktop"` and not revoked
/// (§4.5.3). `key` is the SPKI base64, field-for-field what
/// `Peer.spki_b64` holds. The device record carries no
/// address, so the peer's address is its name (the tailnet /
/// LAN name the panel resolves) at the default Hands port;
/// the panel may overwrite addresses it knows better.
pub fn peers_from_device_list(json_text: &str) -> Result<Vec<Peer>, String> {
    let v: serde_json::Value = serde_json::from_str(json_text)
        .map_err(|e| format!("The computer list from your account does not read true: {e}"))?;
    let devices = v
        .get("devices")
        .and_then(|d| d.as_array())
        .ok_or_else(|| "The computer list from your account does not read true.".to_string())?;
    let mut peers = Vec::new();
    for d in devices {
        let class = d.get("class").and_then(|x| x.as_str()).unwrap_or("");
        let revoked = d.get("revoked").and_then(|x| x.as_bool()).unwrap_or(false);
        if class != "desktop" || revoked {
            continue;
        }
        let (Some(name), Some(key)) = (
            d.get("name").and_then(|x| x.as_str()),
            d.get("key").and_then(|x| x.as_str()),
        ) else {
            continue;
        };
        peers.push(Peer {
            address: name.to_string(),
            name: name.to_string(),
            port: 7339,
            spki_b64: key.to_string(),
            device_id: d
                .get("id")
                .and_then(|x| x.as_str())
                .map(|s| s.to_string())
                .or_else(|| Some(device_id_for_spki(key))),
        });
    }
    Ok(peers)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::{FileKey, KeySource};

    // A throwaway lab cert (generated for this test only,
    // 2026-12-02, minidesk openssl). Expected fingerprint is
    // `openssl x509 -fingerprint -sha256` over the same cert:
    // D5:64:01:89:C1:C9:5F:5D:C5:B7:5B:1B:8B:0E:EA:A3:E2:A0:
    // 0A:48:D5:63:21:A4:E7:25:34:D6:53:96:CF:30
    const FIXTURE_PEM: &str = include_str!("test_fixture_deskflow.pem");
    const FIXTURE_FP: &str =
        "d5640189c1c95f5dc5b75b1b8b0eeaa3e2a00a48d56321a4e72534d65396cf30";

    fn tmpdir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("hands-df-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn fingerprint_matches_openssl() {
        assert_eq!(fingerprint_hex_from_pem(FIXTURE_PEM).unwrap(), FIXTURE_FP);
        assert!(fingerprint_hex_from_pem("no cert here").is_err());
    }

    #[test]
    fn db_append_dedupes_and_preserves_unknown_lines() {
        let dir = tmpdir("db");
        let settings = dir.join("Deskflow");
        let servers = trusted_servers_path(&settings);
        std::fs::create_dir_all(servers.parent().unwrap()).unwrap();
        // A line he trusted by hand through the dialog: his, stays first.
        std::fs::write(&servers, "v2:sha256:aaaa\n").unwrap();
        assert!(seed_fingerprint(&servers, FIXTURE_FP).unwrap());
        assert!(!seed_fingerprint(&servers, FIXTURE_FP).unwrap());
        let text = std::fs::read_to_string(&servers).unwrap();
        assert_eq!(text, format!("v2:sha256:aaaa\n{}\n", db_line(FIXTURE_FP)));
        assert!(seed_fingerprint(&servers, "not-hex").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn path_discovery_uses_config_home_then_home() {
        assert_eq!(
            deskflow_settings_dir(Some(Path::new("/x/cfg")), Some(Path::new("/h"))),
            PathBuf::from("/x/cfg/Deskflow")
        );
        assert_eq!(
            deskflow_settings_dir(None, Some(Path::new("/h"))),
            PathBuf::from("/h/.config/Deskflow")
        );
        assert_eq!(
            cert_path(Path::new("/s")),
            PathBuf::from("/s/tls/deskflow.pem")
        );
    }

    #[test]
    fn attestation_verifies_only_for_the_right_key_and_fp() {
        let dir = tmpdir("att");
        let key = FileKey::new(dir.join("key.json"));
        let spki = key.spki_b64().unwrap();
        let device_id = device_id_for_spki(&spki);
        assert!(device_id.starts_with("dev-") && device_id.len() == 16);
        let att = Attestation::form(&device_id, FIXTURE_FP, &key).unwrap();
        assert!(att.verify(&spki));
        // Tampered fingerprint: refused.
        let mut bad = att.clone();
        bad.fp_hex = "0".repeat(64);
        assert!(!bad.verify(&spki));
        // Wrong key: refused.
        let other = FileKey::new(dir.join("other.json"));
        assert!(!att.verify(&other.spki_b64().unwrap()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ledger_records_only_what_the_seeder_wrote() {
        let dir = tmpdir("ledger");
        let settings = dir.join("Deskflow");
        let key = FileKey::new(dir.join("key.json"));
        let spki = key.spki_b64().unwrap();
        let att = Attestation::form(&device_id_for_spki(&spki), FIXTURE_FP, &key).unwrap();
        let (s, c) = seed_peer_with_ledger(&settings, "minidesk", &att, 123).unwrap();
        assert!(s && c);
        let ledger = SeederLedger::load_from(&ledger_path(&settings)).unwrap();
        assert_eq!(ledger.entries.len(), 2);
        assert!(ledger.entries.iter().all(|e| e.peer_name == "minidesk" && e.seeded_at_unix == 123));
        // Seeding again adds nothing and records nothing new.
        let (s2, c2) = seed_peer_with_ledger(&settings, "minidesk", &att, 456).unwrap();
        assert!(!s2 && !c2);
        assert_eq!(SeederLedger::load_from(&ledger_path(&settings)).unwrap().entries.len(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn device_list_adapter_keeps_only_live_desktops() {
        let json = r#"{"devices":[
            {"id":"dev-a","key":"SPKI-A","class":"desktop","name":"megadesk","revoked":false},
            {"id":"dev-b","key":"SPKI-B","class":"phone","name":"pixel","revoked":false},
            {"id":"dev-c","key":"SPKI-C","class":"desktop","name":"old-desk","revoked":true},
            {"id":"dev-d","key":"SPKI-D","class":"desktop","name":"tinydesk","revoked":false}
        ]}"#;
        let peers = peers_from_device_list(json).unwrap();
        assert_eq!(peers.len(), 2);
        assert_eq!(peers[0].name, "megadesk");
        assert_eq!(peers[0].spki_b64, "SPKI-A");
        assert_eq!(peers[0].device_id.as_deref(), Some("dev-a"));
        assert_eq!(peers[1].name, "tinydesk");
        assert!(peers_from_device_list("not json").is_err());
        assert!(peers_from_device_list("{}").is_err());
    }
}
