//! TLS for the Directory's own listener.
//!
//! The Directory used to sit behind nginx-proxy-manager, which terminated
//! TLS and forwarded plain HTTP. That worked, but it meant the protocol's
//! rendezvous point could not stand up on its own — every deployment needed
//! a reverse proxy configured correctly beside it, and a missing proxy-host
//! entry presented as a bare 404 with no clue attached.
//!
//! Core already terminates its own TLS (`core/src/tls.rs`). This is the
//! same approach for the Directory, so the binary is self-sufficient: give
//! it a certificate and a key and it serves HTTPS.
//!
//! Certificate acquisition is deliberately out of scope here. Loading PEM
//! files keeps this module small and auditable, and works with a manually
//! issued certificate, a wildcard, or one an ACME client wrote to disk.

use rustls::ServerConfig;
use rustls_pki_types::{CertificateDer, PrivateKeyDer, pem::PemObject};
use std::{path::Path, sync::Arc};

pub struct DirectoryTls {
    pub server_config: Arc<ServerConfig>,
}

/// Loads a PEM certificate chain and private key.
///
/// Both must be present. A Directory configured with one and not the other
/// is a misconfiguration that would otherwise surface as a confusing runtime
/// failure, so it is refused at startup instead.
pub fn load(certificate_path: &Path, private_key_path: &Path) -> Result<DirectoryTls, String> {
    let certificates: Vec<CertificateDer<'static>> =
        CertificateDer::pem_file_iter(certificate_path)
            .map_err(|error| {
                format!(
                    "Could not read certificate {}: {error}",
                    certificate_path.display()
                )
            })?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| {
                format!(
                    "Invalid certificate in {}: {error}",
                    certificate_path.display()
                )
            })?;

    if certificates.is_empty() {
        return Err(format!(
            "{} contained no certificates",
            certificate_path.display()
        ));
    }

    let private_key = PrivateKeyDer::from_pem_file(private_key_path).map_err(|error| {
        format!(
            "Could not read private key {}: {error}",
            private_key_path.display()
        )
    })?;

    let server_config = ServerConfig::builder()
        .with_no_client_auth()
        .with_single_cert(certificates, private_key)
        .map_err(|error| format!("Certificate and private key do not match: {error}"))?;

    Ok(DirectoryTls {
        server_config: Arc::new(server_config),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn a_missing_certificate_is_refused_with_the_path_named() {
        // `DirectoryTls` holds a rustls ServerConfig, which is not Debug, so
        // unwrap the Result by hand rather than via expect_err.
        let error = match load(
            Path::new("/nonexistent/cert.pem"),
            Path::new("/nonexistent/key.pem"),
        ) {
            Ok(_) => panic!("a missing certificate must not start the Directory"),
            Err(error) => error,
        };

        assert!(
            error.contains("/nonexistent/cert.pem"),
            "the error must name the file so the operator can fix it: {error}"
        );
    }

    #[test]
    fn an_empty_certificate_file_is_refused() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let certificate = directory.path().join("cert.pem");
        let key = directory.path().join("key.pem");
        std::fs::File::create(&certificate)
            .expect("create")
            .write_all(b"")
            .expect("write");
        std::fs::File::create(&key)
            .expect("create")
            .write_all(b"")
            .expect("write");

        let error = match load(&certificate, &key) {
            Ok(_) => panic!("an empty certificate chain must be refused"),
            Err(error) => error,
        };

        assert!(
            error.contains("no certificates") || error.contains("private key"),
            "unexpected error: {error}"
        );
    }
}
