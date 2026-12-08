//! The desktop's own device key (LOG IN ONCE, completion
//! item (g), desktop half): an ECDSA P-256 keypair this
//! computer holds for itself, in exactly the Core's formats —
//! the public key is the X.509 SubjectPublicKeyInfo, base64
//! (the shape the phone registered at activation), and every
//! signature is ECDSA P-256 over SHA-256, ASN.1 DER, base64
//! (the shape `macksie_core::accounts::verify_device_signature`
//! verifies).
//!
//! The private key lives ONLY in the platform Secret Service,
//! through the same secret_store bridge the refresh token
//! uses. It is never written to a file this app writes, never
//! logged, and never leaves this module: the Tauri commands
//! below answer the public key, or a signature over bytes the
//! caller names — never the key itself.
//!
//! The crypto is factored into pure functions over key bytes
//! so it is unit-testable without a live Secret Service.

use base64::{Engine as _, engine::general_purpose::STANDARD};
use ring::{
    rand::SystemRandom,
    signature::{ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair, KeyPair},
};

/// The Secret Service name the device key rests under.
pub const DEVICE_KEY_SECRET_NAME: &str = "device-key-pkcs8";

/// The fixed 26-byte P-256 SPKI header (the Core's own
/// `ec_point_from_public_key` strips exactly these bytes).
const SPKI_P256_HEADER: [u8; 26] = [
    0x30, 0x59, 0x30, 0x13, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01, 0x06, 0x08, 0x2a,
    0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07, 0x03, 0x42, 0x00,
];

/// Generates a fresh device keypair. Answers
/// (pkcs8 base64, spki base64) — the private half is for the
/// Secret Service only; the caller keeps the public half.
pub fn generate_device_keypair() -> Result<(String, String), String> {
    let rng = SystemRandom::new();
    let pkcs8 = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &rng)
        .map_err(|error| format!("This computer could not make its device key: {error}"))?;
    let public = device_public_key_spki_b64(pkcs8.as_ref())?;
    Ok((STANDARD.encode(pkcs8.as_ref()), public))
}

/// The public key for a PKCS#8 device key, in the Core's
/// expected format: the SPKI (header + uncompressed point),
/// base64.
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

/// Signs exact bytes with the device key. Answers only the
/// signature: ECDSA P-256 over SHA-256, ASN.1 DER, base64 —
/// the Core's refresh and device-join grant shape.
pub fn device_sign_b64(pkcs8: &[u8], message: &[u8]) -> Result<String, String> {
    let rng = SystemRandom::new();
    let pair = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, pkcs8, &rng)
        .map_err(|_| "This computer's device key does not read true.".to_string())?;
    let signature = pair
        .sign(&rng, message)
        .map_err(|error| format!("This computer's device key could not sign: {error}"))?;
    Ok(STANDARD.encode(signature.as_ref()))
}

/// Decodes a base64 value the lenient way the Core does
/// (any alphabet, padding optional) — a refresh nonce arrives
/// as base64 and the signature must cover its raw bytes.
pub fn decode_b64_lenient(value: &str) -> Option<Vec<u8>> {
    let trimmed = value.trim();
    STANDARD
        .decode(trimmed)
        .or_else(|_| base64::engine::general_purpose::STANDARD_NO_PAD.decode(trimmed))
        .or_else(|_| base64::engine::general_purpose::URL_SAFE.decode(trimmed))
        .or_else(|_| base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(trimmed))
        .ok()
}

/// The exact bytes a device-join grant signs — a byte-for-byte
/// mirror of `macksie_core::accounts::device_join_signed_bytes`.
/// The grant binds one waiting join, one new device key, and
/// the spoken code together.
pub fn device_join_signed_bytes(join_id: &str, device_pubkey: &str, user_code: &str) -> Vec<u8> {
    format!("macksie-device-join-v1\n{join_id}\n{device_pubkey}\n{user_code}").into_bytes()
}

/// Loads this computer's PKCS#8 device key from the Secret
/// Service, making and storing one first if none stands. If
/// the Secret Service is unavailable the answer is a refusal
/// in plain words — a device key is never stored unprotected.
fn load_or_create_pkcs8() -> Result<Vec<u8>, String> {
    if let Some(stored) = crate::secret_lookup_sync(DEVICE_KEY_SECRET_NAME)? {
        return decode_b64_lenient(&stored)
            .ok_or_else(|| "This computer's device key does not read true.".to_string());
    }
    let (pkcs8_b64, _public) = generate_device_keypair()?;
    crate::secret_store_sync(DEVICE_KEY_SECRET_NAME, &pkcs8_b64).map_err(|_| {
        "This computer has no Secret Service to keep its device key in, so it cannot join or stay signed in. A device key is never kept unprotected.".to_string()
    })?;
    decode_b64_lenient(&pkcs8_b64)
        .ok_or_else(|| "This computer's device key does not read true.".to_string())
}

/// This computer's device public key, in the Core's format.
/// Creates the keypair on first need and keeps the private
/// half in the Secret Service only.
#[tauri::command]
pub async fn device_key_public() -> Result<String, String> {
    let pkcs8 = load_or_create_pkcs8()?;
    device_public_key_spki_b64(&pkcs8)
}

/// Signs a refresh challenge nonce with this computer's
/// device key. The nonce arrives base64 (the Core's shape);
/// the signature covers its raw bytes. Answers only the
/// signature.
#[tauri::command]
pub async fn device_sign_nonce(nonce: String) -> Result<String, String> {
    let nonce_bytes = decode_b64_lenient(&nonce)
        .ok_or_else(|| "That challenge does not read true.".to_string())?;
    let pkcs8 = load_or_create_pkcs8()?;
    device_sign_b64(&pkcs8, &nonce_bytes)
}

/// Signs a device-join grant with this computer's device key:
/// the exact bytes the Core binds (join, new device key,
/// spoken code). Answers only the signature.
#[tauri::command]
pub async fn device_sign_join(
    join_id: String,
    device_pubkey: String,
    user_code: String,
) -> Result<String, String> {
    let pkcs8 = load_or_create_pkcs8()?;
    device_sign_b64(
        &pkcs8,
        &device_join_signed_bytes(&join_id, &device_pubkey, &user_code),
    )
}

/// This computer's name, for the join's plain label — the
/// machine hostname, or a plain fallback.
#[tauri::command]
pub async fn device_name() -> Result<String, String> {
    if let Ok(name) = std::fs::read_to_string("/etc/hostname") {
        let name = name.trim();
        if !name.is_empty() {
            return Ok(name.to_string());
        }
    }
    if let Ok(name) = std::env::var("HOSTNAME") {
        if !name.trim().is_empty() {
            return Ok(name.trim().to_string());
        }
    }
    Ok("This computer".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::signature::{ECDSA_P256_SHA256_ASN1, UnparsedPublicKey};

    /// Verifies a signature the way the Core does: strip the
    /// SPKI header to the raw point, ring ECDSA verify.
    fn core_verify(spki_b64: &str, message: &[u8], signature_b64: &str) -> bool {
        let spki = decode_b64_lenient(spki_b64).expect("spki");
        assert_eq!(spki.len(), 91);
        assert_eq!(&spki[..26], &SPKI_P256_HEADER);
        let signature = decode_b64_lenient(signature_b64).expect("signature");
        let key = UnparsedPublicKey::new(&ECDSA_P256_SHA256_ASN1, &spki[26..]);
        key.verify(message, &signature).is_ok()
    }

    #[test]
    fn a_fresh_keypair_answers_the_cores_spki_shape() {
        let (pkcs8_b64, spki_b64) = generate_device_keypair().expect("generate");
        let pkcs8 = decode_b64_lenient(&pkcs8_b64).expect("pkcs8 bytes");
        assert_eq!(
            device_public_key_spki_b64(&pkcs8).expect("public"),
            spki_b64
        );
        // The Core's own test key answers the identical shape.
        let core_test_pkcs8 = STANDARD
            .decode("MIGHAgEAMBMGByqGSM49AgEGCCqGSM49AwEHBG0wawIBAQQg/H2+k0t1d9tmG8LocDQuHZWYmoDLElv2EwwPbiVH8lyhRANCAASkKYKVlAKKw0OR1wpBslgASon+JivFouppLqjf0IVAJjqFajuefGw0urLkPzJQXpxCiObmMuEz7nKI/F6FpdaL")
            .expect("core test pkcs8");
        assert_eq!(
            device_public_key_spki_b64(&core_test_pkcs8).expect("public"),
            "MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEpCmClZQCisNDkdcKQbJYAEqJ/iYrxaLqaS6o39CFQCY6hWo7nnxsNLqy5D8yUF6cQojm5jLhM+5yiPxehaXWiw=="
        );
    }

    #[test]
    fn signatures_verify_the_core_way_and_only_over_the_right_bytes() {
        let (pkcs8_b64, spki_b64) = generate_device_keypair().expect("generate");
        let pkcs8 = decode_b64_lenient(&pkcs8_b64).expect("pkcs8 bytes");
        let nonce: Vec<u8> = (0..32).collect();
        let signature = device_sign_b64(&pkcs8, &nonce).expect("sign");
        assert!(core_verify(&spki_b64, &nonce, &signature));
        assert!(!core_verify(&spki_b64, b"other bytes", &signature));
        let (_other_pkcs8, other_spki) = generate_device_keypair().expect("generate");
        assert!(!core_verify(&other_spki, &nonce, &signature));
    }

    #[test]
    fn the_join_grant_bytes_are_the_cores_exact_string() {
        assert_eq!(
            device_join_signed_bytes("join-1", "PUBKEY", "ABCD2345"),
            b"macksie-device-join-v1\njoin-1\nPUBKEY\nABCD2345".to_vec()
        );
        // And a grant signed here verifies against the Core's
        // own signed-bytes definition, mirrored in core tests.
        let (pkcs8_b64, spki_b64) = generate_device_keypair().expect("generate");
        let pkcs8 = decode_b64_lenient(&pkcs8_b64).expect("pkcs8 bytes");
        let bytes = device_join_signed_bytes("join-1", "NEWKEY", "ABCD2345");
        let signature = device_sign_b64(&pkcs8, &bytes).expect("sign");
        assert!(core_verify(&spki_b64, &bytes, &signature));
    }

    #[test]
    fn garbage_key_bytes_are_refused_in_plain_words() {
        assert!(device_public_key_spki_b64(b"not a key").is_err());
        assert!(device_sign_b64(b"not a key", b"nonce").is_err());
        assert!(decode_b64_lenient("!!!").is_none());
    }
}
