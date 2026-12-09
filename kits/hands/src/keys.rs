//! Device keys for Hands (DESIGN §3/§5).
//!
//! This mirrors `linux-app/src/device_key.rs` exactly: the same
//! Secret Service entry, the same formats. The secret rests
//! under secret-tool service `macksie-desktop`, account
//! `device-key-pkcs8` — the desktop app's own device key, so
//! Hands rides the identity the computer already has. The
//! public key is the X.509 SubjectPublicKeyInfo (a fixed 26-byte
//! header + the 65-byte uncompressed point), base64; signatures
//! are ECDSA P-256 over SHA-256, ASN.1 DER, base64.
//!
//! The pure crypto is factored over key bytes so it is
//! unit-testable without a live Secret Service, exactly the way
//! device_key.rs factors its own.

use base64::{Engine as _, engine::general_purpose::STANDARD};
use ring::{
    rand::SystemRandom,
    signature::{ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair, KeyPair},
};

/// The Secret Service service name (mirrors main.rs's
/// secret_store_sync / secret_lookup_sync: service
/// `macksie-desktop`).
pub const SECRET_SERVICE: &str = "macksie-desktop";

/// The Secret Service account name the device key rests under
/// (mirrors device_key.rs's DEVICE_KEY_SECRET_NAME).
pub const DEVICE_KEY_SECRET_NAME: &str = "device-key-pkcs8";

/// The fixed 26-byte P-256 SPKI header (same bytes as
/// device_key.rs).
pub const SPKI_P256_HEADER: [u8; 26] = [
    0x30, 0x59, 0x30, 0x13, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01, 0x06, 0x08, 0x2a,
    0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07, 0x03, 0x42, 0x00,
];

/// A source of this machine's device identity: its public key,
/// and signatures made with the matching private key. The
/// private key itself never leaves an implementation.
pub trait KeySource: Send + Sync {
    /// This machine's device public key, SPKI base64.
    fn spki_b64(&self) -> Result<String, String>;
    /// Signs exact bytes; answers the signature only, ECDSA
    /// P-256 / SHA-256, ASN.1 DER, base64.
    fn sign_b64(&self, msg: &[u8]) -> Result<String, String>;
}

// ---- Pure crypto over key bytes (mirrors device_key.rs) ----

/// Generates a fresh device keypair. Answers
/// (pkcs8 base64, spki base64).
pub fn generate_device_keypair() -> Result<(String, String), String> {
    let rng = SystemRandom::new();
    let pkcs8 = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &rng)
        .map_err(|error| format!("This computer could not make its device key: {error}"))?;
    let public = device_public_key_spki_b64(pkcs8.as_ref())?;
    Ok((STANDARD.encode(pkcs8.as_ref()), public))
}

/// The public key for a PKCS#8 device key: SPKI (26-byte header
/// + 65-byte uncompressed point), base64.
pub fn device_public_key_spki_b64(pkcs8: &[u8]) -> Result<String, String> {
    let rng = SystemRandom::new();
    let pair = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, pkcs8, &rng)
        .map_err(|_| "This computer's device key does not read true.".to_string())?;
    let point = pair.public_key().as_ref();
    if point.len() != 65 || point[0] != 0x04 {
        return Err("This computer's device key does not read true.".to_string());
    }
    let mut spki = Vec::with_capacity(SPKI_P256_HEADER.len() + point.len());
    spki.extend_from_slice(&SPKI_P256_HEADER);
    spki.extend_from_slice(point);
    Ok(STANDARD.encode(spki))
}

/// Signs exact bytes with a PKCS#8 device key; answers the
/// signature only (DER, base64).
pub fn device_sign_b64(pkcs8: &[u8], message: &[u8]) -> Result<String, String> {
    let rng = SystemRandom::new();
    let pair = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, pkcs8, &rng)
        .map_err(|_| "This computer's device key does not read true.".to_string())?;
    let signature = pair
        .sign(&rng, message)
        .map_err(|error| format!("This computer's device key could not sign: {error}"))?;
    Ok(STANDARD.encode(signature.as_ref()))
}

/// Decodes base64 the lenient way the Core does (any alphabet,
/// padding optional).
pub fn decode_b64_lenient(value: &str) -> Option<Vec<u8>> {
    let trimmed = value.trim();
    STANDARD
        .decode(trimmed)
        .or_else(|_| base64::engine::general_purpose::STANDARD_NO_PAD.decode(trimmed))
        .or_else(|_| base64::engine::general_purpose::URL_SAFE.decode(trimmed))
        .or_else(|_| base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(trimmed))
        .ok()
}

/// Verifies a signature the way the Core does: strip the SPKI
/// header to the raw point, then ring ECDSA verify.
pub fn verify_signature_b64(spki_b64: &str, message: &[u8], signature_b64: &str) -> bool {
    use ring::signature::{ECDSA_P256_SHA256_ASN1, UnparsedPublicKey};
    let (Some(spki), Some(signature)) = (
        decode_b64_lenient(spki_b64),
        decode_b64_lenient(signature_b64),
    ) else {
        return false;
    };
    if spki.len() != SPKI_P256_HEADER.len() + 65 || &spki[..26] != &SPKI_P256_HEADER[..] {
        return false;
    }
    UnparsedPublicKey::new(&ECDSA_P256_SHA256_ASN1, &spki[26..])
        .verify(message, &signature)
        .is_ok()
}

// ---- secret-tool bridge (mirrors main.rs, word for word in shape) ----

fn validate_secret_name(name: &str) -> Result<(), String> {
    if name.is_empty()
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err("Secret names use letters, digits, '-' and '_' only".to_string());
    }
    Ok(())
}

/// Mirrors `secret_store_sync` in linux-app/src/main.rs:
/// `secret-tool store --label "Macksie member session"
/// service macksie-desktop account <name>`, secret on stdin.
pub fn secret_store_sync(name: &str, value: &str) -> Result<(), String> {
    validate_secret_name(name)?;
    use std::io::Write;
    let mut child = std::process::Command::new("secret-tool")
        .args([
            "store",
            "--label",
            "Macksie member session",
            "service",
            SECRET_SERVICE,
            "account",
            name,
        ])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|error| format!("Secret Service is not available: {error}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(value.as_bytes())
            .map_err(|error| format!("Could not hand the secret to the Secret Service: {error}"))?;
    }
    let status = child
        .wait()
        .map_err(|error| format!("Secret Service call failed: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err("The Secret Service refused to store the session token".to_string())
    }
}

/// Mirrors `secret_lookup_sync` in linux-app/src/main.rs:
/// `secret-tool lookup service macksie-desktop account <name>`.
pub fn secret_lookup_sync(name: &str) -> Result<Option<String>, String> {
    validate_secret_name(name)?;
    let output = std::process::Command::new("secret-tool")
        .args(["lookup", "service", SECRET_SERVICE, "account", name])
        .output()
        .map_err(|error| format!("Secret Service is not available: {error}"))?;
    if !output.status.success() {
        return Ok(None);
    }
    let value = String::from_utf8_lossy(&output.stdout).trim().to_string();
    Ok(if value.is_empty() { None } else { Some(value) })
}

/// Loads this computer's PKCS#8 device key from the Secret
/// Service, making and storing one first if none stands —
/// the same load-or-create semantics as device_key.rs. If the
/// Secret Service is unavailable the answer is a refusal in
/// plain words; a device key is never stored unprotected.
fn load_or_create_pkcs8() -> Result<Vec<u8>, String> {
    if let Some(stored) = secret_lookup_sync(DEVICE_KEY_SECRET_NAME)? {
        return decode_b64_lenient(&stored)
            .ok_or_else(|| "This computer's device key does not read true.".to_string());
    }
    let (pkcs8_b64, _public) = generate_device_keypair()?;
    secret_store_sync(DEVICE_KEY_SECRET_NAME, &pkcs8_b64).map_err(|_| {
        "This computer has no Secret Service to keep its device key in, so Hands cannot run. A device key is never kept unprotected.".to_string()
    })?;
    decode_b64_lenient(&pkcs8_b64)
        .ok_or_else(|| "This computer's device key does not read true.".to_string())
}

/// The production key source: the machine's Macksie device key
/// from the Secret Service — the very same key the desktop app
/// holds (DESIGN §5: Hands rides the existing device trust).
pub struct SecretServiceKey;

impl KeySource for SecretServiceKey {
    fn spki_b64(&self) -> Result<String, String> {
        device_public_key_spki_b64(&load_or_create_pkcs8()?)
    }
    fn sign_b64(&self, msg: &[u8]) -> Result<String, String> {
        device_sign_b64(&load_or_create_pkcs8()?, msg)
    }
}

/// A key source backed by a plain file holding
/// `{"pkcs8_b64": ..., "spki_b64": ...}` (mode 0600), created
/// on first use.
///
/// THIS IS THE LAB / TEST-HARNESS DOOR from DESIGN §5 — a
/// pinned-key file with the same shape, for proving Hands on
/// machines that have not joined a Macksie account yet. It is
/// NOT a product face: a real install uses SecretServiceKey,
/// and a private key in a file is weaker than the Secret
/// Service. Never point production code at this.
pub struct FileKey {
    path: std::path::PathBuf,
}

impl FileKey {
    pub fn new(path: impl Into<std::path::PathBuf>) -> Self {
        FileKey { path: path.into() }
    }

    fn load_or_create_pkcs8(&self) -> Result<Vec<u8>, String> {
        if let Ok(text) = std::fs::read_to_string(&self.path) {
            let v: serde_json::Value = serde_json::from_str(&text)
                .map_err(|e| format!("The lab key file does not read true: {e}"))?;
            let b64 = v
                .get("pkcs8_b64")
                .and_then(|x| x.as_str())
                .ok_or_else(|| "The lab key file does not read true.".to_string())?;
            return decode_b64_lenient(b64)
                .ok_or_else(|| "The lab key file does not read true.".to_string());
        }
        let (pkcs8_b64, spki_b64) = generate_device_keypair()?;
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir)
                .map_err(|e| format!("The lab key folder could not be made: {e}"))?;
        }
        let text = serde_json::json!({"pkcs8_b64": pkcs8_b64, "spki_b64": spki_b64}).to_string();
        crate::config::write_0600(&self.path, text.as_bytes())
            .map_err(|e| format!("The lab key file could not be saved: {e}"))?;
        decode_b64_lenient(&pkcs8_b64)
            .ok_or_else(|| "The lab key does not read true.".to_string())
    }
}

impl KeySource for FileKey {
    fn spki_b64(&self) -> Result<String, String> {
        device_public_key_spki_b64(&self.load_or_create_pkcs8()?)
    }
    fn sign_b64(&self, msg: &[u8]) -> Result<String, String> {
        device_sign_b64(&self.load_or_create_pkcs8()?, msg)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fresh_keypair_answers_the_cores_spki_shape() {
        let (pkcs8_b64, spki_b64) = generate_device_keypair().expect("generate");
        let pkcs8 = decode_b64_lenient(&pkcs8_b64).expect("pkcs8 bytes");
        assert_eq!(device_public_key_spki_b64(&pkcs8).expect("public"), spki_b64);
        let spki = decode_b64_lenient(&spki_b64).expect("spki bytes");
        assert_eq!(spki.len(), 91);
        assert_eq!(&spki[..26], &SPKI_P256_HEADER[..]);
        // The Core's own test key answers the identical shape
        // (same pinned vector as device_key.rs's tests).
        let core_test_pkcs8 = STANDARD
            .decode("MIGHAgEAMBMGByqGSM49AgEGCCqGSM49AwEHBG0wawIBAQQg/H2+k0t1d9tmG8LocDQuHZWYmoDLElv2EwwPbiVH8lyhRANCAASkKYKVlAKKw0OR1wpBslgASon+JivFouppLqjf0IVAJjqFajuefGw0urLkPzJQXpxCiObmMuEz7nKI/F6FpdaL")
            .expect("core test pkcs8");
        assert_eq!(
            device_public_key_spki_b64(&core_test_pkcs8).expect("public"),
            "MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEpCmClZQCisNDkdcKQbJYAEqJ/iYrxaLqaS6o39CFQCY6hWo7nnxsNLqy5D8yUF6cQojm5jLhM+5yiPxehaXWiw=="
        );
    }

    #[test]
    fn signatures_verify_and_only_over_the_right_bytes_and_key() {
        let (pkcs8_b64, spki_b64) = generate_device_keypair().expect("generate");
        let pkcs8 = decode_b64_lenient(&pkcs8_b64).expect("pkcs8 bytes");
        let msg: Vec<u8> = (0..32).collect();
        let sig = device_sign_b64(&pkcs8, &msg).expect("sign");
        assert!(verify_signature_b64(&spki_b64, &msg, &sig));
        assert!(!verify_signature_b64(&spki_b64, b"other bytes", &sig));
        let (_o, other_spki) = generate_device_keypair().expect("generate");
        assert!(!verify_signature_b64(&other_spki, &msg, &sig));
    }

    #[test]
    fn garbage_key_bytes_are_refused_in_plain_words() {
        assert!(device_public_key_spki_b64(b"not a key").is_err());
        assert!(device_sign_b64(b"not a key", b"nonce").is_err());
        assert!(decode_b64_lenient("!!!").is_none());
        assert!(!verify_signature_b64("!!!", b"x", "!!!"));
    }

    #[test]
    fn file_key_round_trips_and_is_stable() {
        let dir = std::env::temp_dir().join(format!("hands-filekey-{}", std::process::id()));
        let path = dir.join("key.json");
        let k = FileKey::new(path.clone());
        let spki = k.spki_b64().expect("spki");
        assert_eq!(spki, k.spki_b64().expect("spki again"));
        let sig = k.sign_b64(b"hello").expect("sign");
        assert!(verify_signature_b64(&spki, b"hello", &sig));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
