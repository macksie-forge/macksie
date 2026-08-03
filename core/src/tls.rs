//! TLS material loading for the Core's LAN listener.

use crate::error::AppResult;
use rustls::{
    ClientConfig, DigitallySignedStruct, Error as TlsError, ServerConfig, SignatureScheme,
    client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
    crypto::{WebPkiSupportedAlgorithms, verify_tls12_signature, verify_tls13_signature},
};
use rustls_pki_types::{CertificateDer, PrivateKeyDer, ServerName, UnixTime, pem::PemObject};
use sha2::{Digest, Sha256};
use std::{path::Path, sync::Arc};

#[derive(Clone)]
pub struct LanTls {
    pub server_config: Arc<ServerConfig>,
    pub certificate_sha256: String,
}

pub fn load(certificate_path: &Path, private_key_path: &Path) -> AppResult<LanTls> {
    let certificates = CertificateDer::pem_file_iter(certificate_path)
        .map_err(|error| {
            format!(
                "Could not read TLS certificate {}: {error}",
                certificate_path.display()
            )
        })?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| {
            format!(
                "Invalid TLS certificate {}: {error}",
                certificate_path.display()
            )
        })?;
    let leaf = certificates.first().ok_or_else(|| {
        format!(
            "TLS certificate chain is empty: {}",
            certificate_path.display()
        )
    })?;
    let private_key = PrivateKeyDer::from_pem_file(private_key_path).map_err(|error| {
        format!(
            "Could not read TLS private key {}: {error}",
            private_key_path.display()
        )
    })?;

    let fingerprint = Sha256::digest(leaf.as_ref());
    let certificate_sha256 = fingerprint
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let mut server_config = ServerConfig::builder()
        .with_no_client_auth()
        .with_single_cert(certificates, private_key)
        .map_err(|error| format!("TLS certificate/private key mismatch: {error}"))?;
    server_config.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];

    Ok(LanTls {
        server_config: Arc::new(server_config),
        certificate_sha256,
    })
}

#[derive(Clone)]
struct PinnedCertificateVerifier {
    expected_sha256: [u8; 32],
    algorithms: WebPkiSupportedAlgorithms,
}

impl std::fmt::Debug for PinnedCertificateVerifier {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("PinnedCertificateVerifier")
            .field("expected_sha256", &"[redacted public fingerprint]")
            .finish()
    }
}

impl ServerCertVerifier for PinnedCertificateVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, TlsError> {
        let actual: [u8; 32] = Sha256::digest(end_entity.as_ref()).into();
        if actual != self.expected_sha256 {
            return Err(TlsError::General(
                "Macksie peer TLS certificate fingerprint mismatch".to_string(),
            ));
        }
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        certificate: &CertificateDer<'_>,
        signature: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        verify_tls12_signature(message, certificate, signature, &self.algorithms)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        certificate: &CertificateDer<'_>,
        signature: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        verify_tls13_signature(message, certificate, signature, &self.algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.algorithms.supported_schemes()
    }
}

fn decode_fingerprint(value: &str) -> AppResult<[u8; 32]> {
    if value.len() != 64
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err(
            "TLS certificate fingerprint must contain 64 hexadecimal characters".to_string(),
        );
    }
    let mut output = [0_u8; 32];
    for (index, chunk) in value.as_bytes().chunks_exact(2).enumerate() {
        let text = std::str::from_utf8(chunk).expect("hex input is ASCII");
        output[index] = u8::from_str_radix(text, 16)
            .map_err(|_| "TLS certificate fingerprint is invalid".to_string())?;
    }
    Ok(output)
}

pub fn pinned_http_client(certificate_sha256: &str) -> AppResult<reqwest::Client> {
    let provider = rustls::crypto::aws_lc_rs::default_provider();
    let verifier = PinnedCertificateVerifier {
        expected_sha256: decode_fingerprint(certificate_sha256)?,
        algorithms: provider.signature_verification_algorithms,
    };
    let config = ClientConfig::builder_with_provider(Arc::new(provider))
        .with_safe_default_protocol_versions()
        .map_err(|error| format!("Could not configure TLS protocol versions: {error}"))?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(verifier))
        .with_no_client_auth();

    reqwest::Client::builder()
        .https_only(true)
        .tls_backend_preconfigured(config)
        .build()
        .map_err(|error| format!("Could not build pinned TLS client: {error}"))
}

pub fn client_for_peer(
    default_client: &reqwest::Client,
    address: &str,
    certificate_sha256: Option<&str>,
) -> AppResult<reqwest::Client> {
    let url =
        reqwest::Url::parse(address).map_err(|error| format!("Invalid peer address: {error}"))?;
    let loopback = url.host_str().is_some_and(|host| {
        host == "localhost"
            || host
                .parse::<std::net::IpAddr>()
                .is_ok_and(|address| address.is_loopback())
    });
    match (url.scheme(), certificate_sha256) {
        ("https", Some(fingerprint)) => pinned_http_client(fingerprint),
        ("https", None) => {
            Err("HTTPS peer has no identity-signed certificate fingerprint".to_string())
        }
        ("http", None) if loopback => Ok(default_client.clone()),
        ("http", None) => Err("plaintext peer transport is allowed only on loopback".to_string()),
        ("http", Some(_)) => Err("Pinned peer address must use HTTPS".to_string()),
        _ => Err("Peer address must use HTTP or HTTPS".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name)
    }

    #[test]
    #[ignore = "requires TLS fixture files in core/tests/fixtures/"]
    fn loads_matching_material_and_derives_stable_lowercase_fingerprint() {
        let first = load(&fixture("tls-test-cert.pem"), &fixture("tls-test-key.pem"))
            .expect("load TLS fixture");
        let second = load(&fixture("tls-test-cert.pem"), &fixture("tls-test-key.pem"))
            .expect("reload TLS fixture");

        assert_eq!(first.certificate_sha256, second.certificate_sha256);
        assert_eq!(first.certificate_sha256.len(), 64);
        assert!(
            first
                .certificate_sha256
                .bytes()
                .all(|byte| { byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte) })
        );
    }

    #[test]
    #[ignore = "requires TLS fixture files in core/tests/fixtures/"]
    fn invalid_private_key_fails_closed() {
        let error = load(&fixture("tls-test-cert.pem"), &fixture("tls-test-cert.pem"))
            .err()
            .expect("certificate is not a private key");
        assert!(error.contains("private key"));
    }

    #[test]
    #[ignore = "requires TLS fixture files in core/tests/fixtures/"]
    fn peer_client_requires_consistent_scheme_and_signed_pin() {
        let ordinary = reqwest::Client::new();
        let fingerprint = load(&fixture("tls-test-cert.pem"), &fixture("tls-test-key.pem"))
            .expect("load TLS fixture")
            .certificate_sha256;

        assert!(client_for_peer(&ordinary, "https://peer.invalid", Some(&fingerprint)).is_ok());
        assert!(client_for_peer(&ordinary, "https://peer.invalid", None).is_err());
        assert!(client_for_peer(&ordinary, "http://peer.invalid", Some(&fingerprint)).is_err());
        assert!(client_for_peer(&ordinary, "http://127.0.0.1:7332", None).is_ok());
        assert!(client_for_peer(&ordinary, "http://192.0.2.10:7332", None).is_err());
        assert!(pinned_http_client(&"AB".repeat(32)).is_err());
    }

    #[test]
    #[ignore = "requires TLS fixture files in core/tests/fixtures/"]
    fn certificate_verifier_accepts_only_the_exact_leaf_fingerprint() {
        let certificates = CertificateDer::pem_file_iter(fixture("tls-test-cert.pem"))
            .expect("open certificate")
            .collect::<Result<Vec<_>, _>>()
            .expect("parse certificate");
        let leaf = certificates.first().expect("leaf certificate");
        let actual: [u8; 32] = Sha256::digest(leaf.as_ref()).into();
        let algorithms =
            rustls::crypto::aws_lc_rs::default_provider().signature_verification_algorithms;
        let name = ServerName::try_from("peer.invalid").expect("server name");
        let now = UnixTime::since_unix_epoch(std::time::Duration::from_secs(1));

        let exact = PinnedCertificateVerifier {
            expected_sha256: actual,
            algorithms,
        };
        assert!(exact.verify_server_cert(leaf, &[], &name, &[], now).is_ok());

        let wrong = PinnedCertificateVerifier {
            expected_sha256: [0_u8; 32],
            algorithms,
        };
        assert!(
            wrong
                .verify_server_cert(leaf, &[], &name, &[], now)
                .is_err()
        );
    }
}
