//! In-process implementation of [`IdentitySigner`] + UDS fake tests.
//!
//! The [`InProcessIdentitySigner`] wraps the existing `Identity`, `Device`,
//! and `DeviceKeys` structs and delegates signing to `DeviceKeys`. This is
//! the v0 adapter — identical behavior to today's direct access, but behind
//! the trait boundary so Stage C-G can swap in a UDS client without touching
//! route handlers.
//!
//! The UDS fake tests prove that a signer running as a separate process
//! (simulated via a UDS server in a background task) can sign for the Keep.

use crate::crypto::DeviceKeys;
use crate::device::Device;
use crate::identity::Identity;
use macksie_node_api::{
    GrantBody, IdentitySigner, RevocationBody, SignBytesRequest, SignBytesResponse,
    SignedGrant, SignedRevocation, SignError,
};


// ---------------------------------------------------------------------------
// InProcessIdentitySigner
// ---------------------------------------------------------------------------

/// An [`IdentitySigner`] backed by in-process `Identity` + `Device` + `DeviceKeys`.
///
/// All signing operations delegate to `DeviceKeys::sign_base64`. The identity
/// and device metadata are served from the owned `Identity` and `Device` structs.
pub struct InProcessIdentitySigner {
    identity: Identity,
    device: Device,
    keys: DeviceKeys,
}

impl InProcessIdentitySigner {
    pub fn new(identity: Identity, device: Device, keys: DeviceKeys) -> Self {
        Self { identity, device, keys }
    }

    /// Expose the underlying keys for code that still needs direct access
    /// (mesh announcer, federation registration, envelope signing) during
    /// the migration window. Will be removed as those call sites migrate
    /// to the trait.
    pub fn keys(&self) -> &DeviceKeys {
        &self.keys
    }

    pub fn identity_string(&self) -> &str {
        &self.identity.identity
    }

    pub fn display_name(&self) -> &str {
        &self.identity.display_name
    }

    pub fn node_name(&self) -> &str {
        &self.identity.node_name
    }

    pub fn device_name(&self) -> &str {
        &self.device.device_name
    }

    pub fn device_type(&self) -> &str {
        &self.device.device_type
    }
}

#[async_trait::async_trait]
impl IdentitySigner for InProcessIdentitySigner {
    async fn identity(&self) -> Result<String, SignError> {
        Ok(self.identity.identity.clone())
    }

    async fn device_id(&self) -> Result<String, SignError> {
        Ok(self.device.device_id.to_string())
    }

    async fn signing_public_key_base64(&self) -> Result<String, SignError> {
        Ok(self.keys.public_key_base64())
    }

    async fn exchange_public_key_base64(&self) -> Result<String, SignError> {
        Ok(self.keys.exchange_public_key_base64())
    }

    async fn sign_bytes(&self, request: SignBytesRequest) -> Result<SignBytesResponse, SignError> {
        use base64::{Engine as _, engine::general_purpose::STANDARD};
        let payload = STANDARD
            .decode(&request.payload_base64)
            .map_err(|e| SignError::Failed(format!("invalid base64 payload: {e}")))?;
        let signature = self.keys.sign_base64(&payload);
        Ok(SignBytesResponse { signature_base64: signature })
    }

    async fn sign_grant(&self, body: GrantBody) -> Result<SignedGrant, SignError> {
        let body_json = serde_json::to_vec(&body)
            .map_err(|e| SignError::Failed(format!("grant serialization: {e}")))?;
        let signature = self.keys.sign_base64(&body_json);
        Ok(SignedGrant { body, signature_base64: signature })
    }

    async fn sign_revocation(&self, body: RevocationBody) -> Result<SignedRevocation, SignError> {
        let body_json = serde_json::to_vec(&body)
            .map_err(|e| SignError::Failed(format!("revocation serialization: {e}")))?;
        let signature = self.keys.sign_base64(&body_json);
        Ok(SignedRevocation { body, signature_base64: signature })
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use macksie_node_api::SignBytesRequest;
    use std::sync::Arc;

    #[tokio::test]
    async fn in_process_signer_returns_identity() {
        let identity = Identity {
            identity: "alice.macksie.com".into(),
            node_name: "host-a".into(),
            display_name: "Alice".into(),
        };
        let device = Device {
            device_id: uuid::Uuid::nil(),
            device_name: "laptop".into(),
            device_type: "linux-desktop".into(),
        };
        let keys = crate::crypto::load_or_create_device_keys(
            &std::env::temp_dir().join(format!(
                "macksie-signer-test-{}.json",
                uuid::Uuid::new_v4()
            )),
        )
        .expect("test keys");

        let signer = Arc::new(InProcessIdentitySigner::new(identity, device, keys))
            as Arc<dyn IdentitySigner>;

        assert_eq!(signer.identity().await.unwrap(), "alice.macksie.com");
        assert_eq!(signer.device_id().await.unwrap(), uuid::Uuid::nil().to_string());
        assert!(!signer.signing_public_key_base64().await.unwrap().is_empty());
        assert!(!signer.exchange_public_key_base64().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn in_process_signer_signs_bytes_round_trip() {
        let identity = Identity {
            identity: "bob.macksie.com".into(),
            node_name: "host-b".into(),
            display_name: "Bob".into(),
        };
        let device = Device {
            device_id: uuid::Uuid::new_v4(),
            device_name: "phone".into(),
            device_type: "android".into(),
        };
        let keys = crate::crypto::load_or_create_device_keys(
            &std::env::temp_dir().join(format!(
                "macksie-signer-test-{}.json",
                uuid::Uuid::new_v4()
            )),
        )
        .expect("test keys");

        let signer = Arc::new(InProcessIdentitySigner::new(identity, device, keys))
            as Arc<dyn IdentitySigner>;

        use base64::{Engine as _, engine::general_purpose::STANDARD};
        let payload = b"hello macksie";
        let request = SignBytesRequest {
            payload_base64: STANDARD.encode(payload),
        };

        let response = signer.sign_bytes(request).await.expect("sign bytes");
        assert!(!response.signature_base64.is_empty());

        // Verify the signature against the public key.
        let sig_bytes = STANDARD.decode(&response.signature_base64).expect("decode sig");
        let pk_b64 = signer.signing_public_key_base64().await.expect("pubkey");
        let pk_bytes = STANDARD.decode(&pk_b64).expect("decode pk");
        let pk_array: [u8; 32] = pk_bytes.try_into().expect("32-byte pk");
        let verifying_key = ed25519_dalek::VerifyingKey::from_bytes(&pk_array).expect("valid key");
        let sig = ed25519_dalek::Signature::from_slice(&sig_bytes).expect("valid sig");
        verifying_key.verify_strict(payload, &sig).expect("signature verifies");
    }

    // -----------------------------------------------------------------------
    // UDS fake: proves a signer running as a separate process (simulated via
    // a UDS server in a background task) can sign for the Keep.
    // -----------------------------------------------------------------------

    /// A minimal UDS client that implements [`IdentitySigner`] by talking to
    /// a JSON-line server over a Unix domain socket.
    struct UdsSignerClient {
        path: std::path::PathBuf,
    }

    impl UdsSignerClient {
        fn new(path: std::path::PathBuf) -> Self {
            Self { path }
        }

        async fn send_request(&self, request: &str) -> Result<String, String> {
            use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

            let stream = tokio::net::UnixStream::connect(&self.path)
                .await
                .map_err(|e| format!("connect: {e}"))?;

            let (reader, mut writer) = stream.into_split();

            writer
                .write_all(request.as_bytes())
                .await
                .map_err(|e| format!("write: {e}"))?;
            writer
                .write_all(b"\n")
                .await
                .map_err(|e| format!("write newline: {e}"))?;

            let mut buf_reader = BufReader::new(reader);
            let mut response = String::new();
            buf_reader
                .read_line(&mut response)
                .await
                .map_err(|e| format!("read: {e}"))?;

            Ok(response.trim().to_string())
        }
    }

    #[async_trait::async_trait]
    impl IdentitySigner for UdsSignerClient {
        async fn identity(&self) -> Result<String, SignError> {
            let resp = self
                .send_request(r#"{"method":"identity"}"#)
                .await
                .map_err(SignError::Failed)?;
            let v: serde_json::Value =
                serde_json::from_str(&resp).map_err(|e| SignError::Failed(e.to_string()))?;
            v["identity"]
                .as_str()
                .map(String::from)
                .ok_or_else(|| SignError::Failed("missing identity".into()))
        }

        async fn device_id(&self) -> Result<String, SignError> {
            let resp = self
                .send_request(r#"{"method":"device_id"}"#)
                .await
                .map_err(SignError::Failed)?;
            let v: serde_json::Value =
                serde_json::from_str(&resp).map_err(|e| SignError::Failed(e.to_string()))?;
            v["device_id"]
                .as_str()
                .map(String::from)
                .ok_or_else(|| SignError::Failed("missing device_id".into()))
        }

        async fn signing_public_key_base64(&self) -> Result<String, SignError> {
            let resp = self
                .send_request(r#"{"method":"signing_public_key_base64"}"#)
                .await
                .map_err(SignError::Failed)?;
            let v: serde_json::Value =
                serde_json::from_str(&resp).map_err(|e| SignError::Failed(e.to_string()))?;
            v["signing_public_key_base64"]
                .as_str()
                .map(String::from)
                .ok_or_else(|| SignError::Failed("missing key".into()))
        }

        async fn exchange_public_key_base64(&self) -> Result<String, SignError> {
            let resp = self
                .send_request(r#"{"method":"exchange_public_key_base64"}"#)
                .await
                .map_err(SignError::Failed)?;
            let v: serde_json::Value =
                serde_json::from_str(&resp).map_err(|e| SignError::Failed(e.to_string()))?;
            v["exchange_public_key_base64"]
                .as_str()
                .map(String::from)
                .ok_or_else(|| SignError::Failed("missing key".into()))
        }

        async fn sign_bytes(
            &self,
            request: SignBytesRequest,
        ) -> Result<SignBytesResponse, SignError> {
            let msg = serde_json::json!({
                "method": "sign_bytes",
                "request": request,
            });
            let resp = self
                .send_request(&msg.to_string())
                .await
                .map_err(SignError::Failed)?;
            serde_json::from_str(&resp).map_err(|e| SignError::Failed(e.to_string()))
        }

        async fn sign_grant(
            &self,
            body: GrantBody,
        ) -> Result<SignedGrant, SignError> {
            let msg = serde_json::json!({
                "method": "sign_grant",
                "body": body,
            });
            let resp = self
                .send_request(&msg.to_string())
                .await
                .map_err(SignError::Failed)?;
            serde_json::from_str(&resp).map_err(|e| SignError::Failed(e.to_string()))
        }

        async fn sign_revocation(
            &self,
            body: RevocationBody,
        ) -> Result<SignedRevocation, SignError> {
            let msg = serde_json::json!({
                "method": "sign_revocation",
                "body": body,
            });
            let resp = self
                .send_request(&msg.to_string())
                .await
                .map_err(SignError::Failed)?;
            serde_json::from_str(&resp).map_err(|e| SignError::Failed(e.to_string()))
        }
    }

    /// Spawn a minimal UDS server that handles `identity`, `device_id`,
    /// `sign_bytes`, and `signing_public_key_base64` requests.
    async fn spawn_uds_fake_server(
        identity: &str,
        device_id: &str,
        keys: &DeviceKeys,
    ) -> std::path::PathBuf {
        use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

        let sock_path = std::env::temp_dir().join(format!(
            "macksie-uds-fake-{}.sock",
            uuid::Uuid::new_v4()
        ));
        let listener = tokio::net::UnixListener::bind(&sock_path).expect("bind UDS");

        let pk = keys.public_key_base64();
        let epk = keys.exchange_public_key_base64();
        let identity = identity.to_string();
        let device_id = device_id.to_string();
        let keys_clone = keys.clone();

        tokio::spawn(async move {
            loop {
                let (stream, _) = listener.accept().await.expect("accept");
                let keys = keys_clone.clone();
                let pk = pk.clone();
                let epk = epk.clone();
                let identity = identity.clone();
                let device_id = device_id.clone();

                tokio::spawn(async move {
            let (mut reader, mut writer) = stream.into_split();
                    let mut buf_reader = BufReader::new(&mut reader);
                    let mut line = String::new();

                    loop {
                        line.clear();
                        match buf_reader.read_line(&mut line).await {
                            Ok(0) | Err(_) => break,
                            Ok(_) => {}
                        }

                        let request: serde_json::Value =
                            match serde_json::from_str(line.trim()) {
                                Ok(v) => v,
                                Err(_) => {
                                    let _ = writer
                                        .write_all(b"{\"error\":\"parse error\"}\n")
                                        .await;
                                    break;
                                }
                            };

                        let method = request["method"].as_str().unwrap_or("");
                        let response = match method {
                            "identity" => {
                                serde_json::json!({"identity": identity})
                            }
                            "device_id" => {
                                serde_json::json!({"device_id": device_id})
                            }
                            "signing_public_key_base64" => {
                                serde_json::json!({"signing_public_key_base64": pk})
                            }
                            "exchange_public_key_base64" => {
                                serde_json::json!({"exchange_public_key_base64": epk})
                            }
                            "sign_bytes" => {
                                let req: SignBytesRequest =
                                    serde_json::from_value(request["request"].clone())
                                        .unwrap();
                                use base64::{Engine as _, engine::general_purpose::STANDARD};
                                match STANDARD.decode(&req.payload_base64) {
                                    Ok(payload) => {
                                        let sig = keys.sign_base64(&payload);
                                        serde_json::json!({"signature_base64": sig})
                                    }
                                    Err(_) => {
                                        serde_json::json!({"error": "bad base64"})
                                    }
                                }
                            }
                            _ => {
                                serde_json::json!({"error": "unknown method"})
                            }
                        };

                        let mut resp_str =
                            serde_json::to_string(&response).unwrap();
                        resp_str.push('\n');
                        let _ = writer.write_all(resp_str.as_bytes()).await;
                    }
                });
            }
        });

        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        sock_path
    }

    #[tokio::test]
    async fn uds_signer_client_proves_process_boundary() {
        let identity = "carol.macksie.com";
        let device_id = uuid::Uuid::new_v4().to_string();
        let keys = crate::crypto::load_or_create_device_keys(
            &std::env::temp_dir().join(format!(
                "macksie-uds-test-{}.json",
                uuid::Uuid::new_v4()
            )),
        )
        .expect("test keys");

        let sock_path = spawn_uds_fake_server(identity, &device_id, &keys).await;

        // Wrap the UDS client as Arc<dyn IdentitySigner>.
        let signer: Arc<dyn IdentitySigner> =
            Arc::new(UdsSignerClient::new(sock_path.clone()));

        // Verify identity routing.
        assert_eq!(signer.identity().await.unwrap(), identity);
        assert_eq!(signer.device_id().await.unwrap(), device_id);

        // Verify signing through the trait.
        use base64::{Engine as _, engine::general_purpose::STANDARD};
        let payload = b"uds process boundary test";
        let request = SignBytesRequest {
            payload_base64: STANDARD.encode(payload),
        };
        let response = signer.sign_bytes(request).await.expect("sign via UDS");

        // Verify the signature against the public key returned by the UDS server.
        let sig_bytes = STANDARD.decode(&response.signature_base64).expect("decode sig");
        let pk_b64 = signer.signing_public_key_base64().await.expect("pubkey via UDS");
        let pk_bytes = STANDARD.decode(&pk_b64).expect("decode pk");
        let pk_array: [u8; 32] = pk_bytes.try_into().expect("32-byte pk");
        let verifying_key =
            ed25519_dalek::VerifyingKey::from_bytes(&pk_array).expect("valid key");
        let sig = ed25519_dalek::Signature::from_slice(&sig_bytes).expect("valid sig");
        verifying_key
            .verify_strict(payload, &sig)
            .expect("UDS signature verifies");

        // Clean up the socket file.
        let _ = std::fs::remove_file(&sock_path);
    }
}
