//! One bounded password-derivation policy for encrypted Core state.

use crate::error::AppResult;
use argon2::{Algorithm, Argon2, Params, Version};
use zeroize::Zeroizing;

pub(crate) const MEMORY_KIB: u32 = 19_456;
pub(crate) const ITERATIONS: u32 = 3;
pub(crate) const PARALLELISM: u32 = 1;

pub(crate) fn derive_argon2id(
    passphrase: &str,
    salt: &[u8],
    memory_kib: u32,
    iterations: u32,
    parallelism: u32,
) -> AppResult<Zeroizing<[u8; 32]>> {
    if passphrase.is_empty() {
        return Err("Encryption passphrase must not be empty".to_string());
    }
    if memory_kib != MEMORY_KIB || iterations != ITERATIONS || parallelism != PARALLELISM {
        return Err("Unsupported Argon2id parameters".to_string());
    }
    let params = Params::new(memory_kib, iterations, parallelism, Some(32))
        .map_err(|error| format!("Invalid Argon2id parameters: {error}"))?;
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut key = Zeroizing::new([0_u8; 32]);
    argon2
        .hash_password_into(passphrase.as_bytes(), salt, key.as_mut())
        .map_err(|error| format!("Argon2id key derivation failed: {error}"))?;
    Ok(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derivation_is_deterministic_and_domain_inputs_change_it() {
        let first = derive_argon2id(
            "secret",
            b"0123456789abcdef",
            MEMORY_KIB,
            ITERATIONS,
            PARALLELISM,
        )
        .unwrap();
        let same = derive_argon2id(
            "secret",
            b"0123456789abcdef",
            MEMORY_KIB,
            ITERATIONS,
            PARALLELISM,
        )
        .unwrap();
        let other = derive_argon2id(
            "secret",
            b"fedcba9876543210",
            MEMORY_KIB,
            ITERATIONS,
            PARALLELISM,
        )
        .unwrap();
        assert_eq!(first.as_ref(), same.as_ref());
        assert_ne!(first.as_ref(), other.as_ref());
    }

    #[test]
    fn empty_password_and_changed_costs_fail_closed() {
        assert!(
            derive_argon2id("", b"0123456789abcdef", MEMORY_KIB, ITERATIONS, PARALLELISM).is_err()
        );
        assert!(
            derive_argon2id(
                "secret",
                b"0123456789abcdef",
                u32::MAX,
                ITERATIONS,
                PARALLELISM
            )
            .is_err()
        );
    }
}
