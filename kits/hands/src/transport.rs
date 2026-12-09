//! Encrypted transport (DESIGN §3): one TCP connection per
//! host↔guest pair. Handshake, in order:
//!   1. Hellos are exchanged (host/connect side sends first,
//!      guest/accept side answers). The transcript is the
//!      client hello bytes followed by the server hello bytes,
//!      whoever the two machines are.
//!   2. Each side checks the other's SPKI against its trust
//!      set. An unknown key is refused in plain words.
//!   3. Each side signs the transcript with its device key and
//!      the other verifies the signature against the SPKI it
//!      just checked.
//!   4. Ephemeral ECDH P-256 → HKDF-SHA256 (salt = SHA-256 of
//!      the transcript) → one ChaCha20-Poly1305 key per
//!      direction. Frames are `u32 LE length + AEAD seal`,
//!      nonce = 4 zero bytes + u64 big-endian counter.

use crate::config::Peer;
use crate::keys::{KeySource, verify_signature_b64};
use crate::proto::{Frame, b64_decode, b64_encode};
use ring::aead::{Aad, CHACHA20_POLY1305, LessSafeKey, Nonce, UnboundKey};
use ring::agreement::{self, ECDH_P256, EphemeralPrivateKey, UnparsedPublicKey};
use ring::digest::{SHA256, digest};
use ring::hkdf::{HKDF_SHA256, Salt};
use ring::rand::SystemRandom;
use std::collections::{HashMap, HashSet};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

const MAX_FRAME: usize = 4 * 1024 * 1024;

/// Who may talk to this machine: config peers by name, plus
/// optional extra pinned keys (the lab trust file, DESIGN §5).
#[derive(Debug, Clone, Default)]
pub struct TrustSet {
    pub by_name: HashMap<String, String>,
    pub extra_pinned: HashSet<String>,
}

impl TrustSet {
    pub fn from_peers(peers: &[Peer]) -> Self {
        let mut t = TrustSet::default();
        for p in peers {
            t.by_name.insert(p.name.clone(), p.spki_b64.clone());
        }
        t
    }

    /// True when `spki_b64` is the pinned key for `name`, or is
    /// one of the extra pinned keys.
    pub fn contains(&self, name: &str, spki_b64: &str) -> bool {
        self.by_name.get(name).map(|s| s == spki_b64).unwrap_or(false)
            || self.extra_pinned.contains(spki_b64)
    }

    pub fn merge_extra(&mut self, extra: HashMap<String, String>) {
        for (name, spki) in extra {
            self.extra_pinned.insert(spki.clone());
            self.by_name.entry(name).or_insert(spki);
        }
    }
}

struct HelloParts {
    frame: Frame,
    /// Kept for debugging/inspection of the exchange.
    #[allow(dead_code)]
    ecdh_pub_bytes: Vec<u8>,
}

fn make_hello(
    name: &str,
    device_id: Option<String>,
    key: &dyn KeySource,
    rng: &SystemRandom,
) -> Result<(HelloParts, EphemeralPrivateKey), String> {
    let priv_key = EphemeralPrivateKey::generate(&ECDH_P256, rng)
        .map_err(|_| "Hands could not make a session key.".to_string())?;
    let pub_bytes = priv_key
        .compute_public_key()
        .map_err(|_| "Hands could not make a session key.".to_string())?;
    let mut nonce_bytes = [0u8; 16];
    ring::rand::SecureRandom::fill(rng, &mut nonce_bytes)
        .map_err(|_| "Hands could not make a session key.".to_string())?;
    let frame = Frame::Hello {
        name: name.to_string(),
        device_id,
        spki: key.spki_b64()?,
        nonce: b64_encode(&nonce_bytes),
        ecdh_pub: b64_encode(pub_bytes.as_ref()),
    };
    Ok((
        HelloParts { frame, ecdh_pub_bytes: pub_bytes.as_ref().to_vec() },
        priv_key,
    ))
}

async fn write_raw(stream: &mut TcpStream, bytes: &[u8]) -> Result<(), String> {
    stream
        .write_all(bytes)
        .await
        .map_err(|e| format!("Hands could not reach the other computer: {e}"))
}

async fn read_framed(stream: &mut TcpStream) -> Result<Vec<u8>, String> {
    let mut len_buf = [0u8; 4];
    stream
        .read_exact(&mut len_buf)
        .await
        .map_err(|e| format!("The other computer stopped answering: {e}"))?;
    let len = u32::from_le_bytes(len_buf) as usize;
    if len == 0 || len > MAX_FRAME {
        return Err("That Hands message does not read true.".to_string());
    }
    let mut buf = vec![0u8; len];
    stream
        .read_exact(&mut buf)
        .await
        .map_err(|e| format!("The other computer stopped answering: {e}"))?;
    Ok(buf)
}

fn derive_keys(
    my_priv: EphemeralPrivateKey,
    peer_pub: &[u8],
    transcript: &[u8],
    i_am_client: bool,
) -> Result<(LessSafeKey, LessSafeKey), String> {
    let shared = agreement::agree_ephemeral(
        my_priv,
        &UnparsedPublicKey::new(&ECDH_P256, peer_pub),
        |secret| secret.to_vec(),
    )
    .map_err(|_| "Hands could not agree a session key with the other computer.".to_string())?;
    let salt = Salt::new(HKDF_SHA256, digest(&SHA256, transcript).as_ref());
    let prk = salt.extract(&shared);
    let expand = |info: &[u8]| -> Result<LessSafeKey, String> {
        let info_arr = [info];
        let okm = prk
            .expand(&info_arr, &CHACHA20_POLY1305)
            .map_err(|_| "Hands could not make its session keys.".to_string())?;
        let mut bytes = [0u8; 32];
        okm.fill(&mut bytes)
            .map_err(|_| "Hands could not make its session keys.".to_string())?;
        UnboundKey::new(&CHACHA20_POLY1305, &bytes)
            .map(LessSafeKey::new)
            .map_err(|_| "Hands could not make its session keys.".to_string())
    };
    let c2s = expand(b"macksie-hands-v1 client-to-server")?;
    let s2c = expand(b"macksie-hands-v1 server-to-client")?;
    Ok(if i_am_client { (c2s, s2c) } else { (s2c, c2s) })
}

fn nonce_for(counter: u64) -> Nonce {
    let mut n = [0u8; 12];
    n[4..].copy_from_slice(&counter.to_be_bytes());
    Nonce::assume_unique_for_key(n)
}

/// A handshake-complete, encrypted Hands connection.
pub struct SecureStream {
    stream: TcpStream,
    send_key: LessSafeKey,
    recv_key: LessSafeKey,
    send_counter: u64,
    recv_counter: u64,
    peer_name: String,
}

impl SecureStream {
    pub fn peer_name(&self) -> &str {
        &self.peer_name
    }

    pub async fn send(&mut self, frame: &Frame) -> Result<(), String> {
        let body = frame.encode();
        let nonce = nonce_for(self.send_counter);
        self.send_counter += 1;
        let mut sealed = body;
        self.send_key
            .seal_in_place_append_tag(nonce, Aad::empty(), &mut sealed)
            .map_err(|_| "Hands could not seal a message.".to_string())?;
        let mut out = Vec::with_capacity(4 + sealed.len());
        out.extend_from_slice(&(sealed.len() as u32).to_le_bytes());
        out.extend_from_slice(&sealed);
        write_raw(&mut self.stream, &out).await
    }

    pub async fn recv(&mut self) -> Result<Frame, String> {
        let mut sealed = read_framed(&mut self.stream).await?;
        let nonce = nonce_for(self.recv_counter);
        self.recv_counter += 1;
        let plain = self
            .recv_key
            .open_in_place(nonce, Aad::empty(), &mut sealed)
            .map_err(|_| {
                "A Hands message did not check out — it may have been tampered with, so it was dropped."
                    .to_string()
            })?;
        Frame::decode(plain)
    }
}

/// Shared handshake tail: trust check, signature exchange and
/// verification, key derivation. `transcript` is client hello
/// bytes ++ server hello bytes.
async fn finish_handshake(
    mut stream: TcpStream,
    key: &dyn KeySource,
    trust: &TrustSet,
    my_hello: &HelloParts,
    peer_hello: &HelloParts,
    my_priv: EphemeralPrivateKey,
    i_am_client: bool,
) -> Result<SecureStream, String> {
    let (peer_name, peer_spki, peer_ecdh) = match &peer_hello.frame {
        Frame::Hello { name, spki, ecdh_pub, .. } => {
            (name.clone(), spki.clone(), ecdh_pub.clone())
        }
        _ => return Err("The other computer did not say hello properly.".to_string()),
    };
    if !trust.contains(&peer_name, &peer_spki) {
        return Err(format!(
            "Hands refused {peer_name}: its key is not one this computer trusts."
        ));
    }
    let mut transcript = my_hello.frame.encode();
    // Transcript order is canonical: client hello first.
    let peer_bytes = peer_hello.frame.encode();
    if i_am_client {
        transcript.extend_from_slice(&peer_bytes);
    } else {
        let mut t = peer_bytes;
        t.extend_from_slice(&transcript);
        transcript = t;
    }
    let my_sig = key.sign_b64(&transcript)?;
    write_raw(
        &mut stream,
        &Frame::HelloSig { signature: my_sig }.encode_framed(),
    )
    .await?;
    let sig_body = read_framed(&mut stream).await?;
    let peer_sig = match Frame::decode(&sig_body)? {
        Frame::HelloSig { signature } => signature,
        _ => return Err("The other computer did not sign its hello.".to_string()),
    };
    if !verify_signature_b64(&peer_spki, &transcript, &peer_sig) {
        return Err(format!(
            "Hands refused {peer_name}: its signature did not check out."
        ));
    }
    let peer_ecdh_bytes =
        b64_decode(&peer_ecdh).ok_or_else(|| "The other computer's session key does not read true.".to_string())?;
    if peer_ecdh_bytes.len() != 65 {
        return Err("The other computer's session key does not read true.".to_string());
    }
    let (send_key, recv_key) = derive_keys(my_priv, &peer_ecdh_bytes, &transcript, i_am_client)?;
    Ok(SecureStream {
        stream,
        send_key,
        recv_key,
        send_counter: 0,
        recv_counter: 0,
        peer_name,
    })
}

/// Connects to a listening peer (the host's side of a pair) and
/// performs the handshake. Refuses, in plain words, a peer
/// whose key is not in `trust`.
pub async fn connect(
    peer: &Peer,
    local_name: &str,
    local_device_id: Option<String>,
    key: &dyn KeySource,
    trust: &TrustSet,
) -> Result<SecureStream, String> {
    let mut stream = TcpStream::connect(peer.socket_addr())
        .await
        .map_err(|e| format!("Hands could not reach {}: {e}", peer.name))?;
    let rng = SystemRandom::new();
    let (my_hello, my_priv) = make_hello(local_name, local_device_id, key, &rng)?;
    // Client sends its hello first.
    write_raw(&mut stream, &my_hello.frame.encode_framed()).await?;
    let peer_body = read_framed(&mut stream).await?;
    let peer_frame = Frame::decode(&peer_body)?;
    let peer_ecdh = match &peer_frame {
        Frame::Hello { ecdh_pub, .. } => b64_decode(ecdh_pub)
            .ok_or_else(|| "The other computer's hello does not read true.".to_string())?,
        _ => return Err("The other computer did not say hello properly.".to_string()),
    };
    let peer_hello = HelloParts { frame: peer_frame, ecdh_pub_bytes: peer_ecdh };
    finish_handshake(stream, key, trust, &my_hello, &peer_hello, my_priv, true).await
}

/// Accepts one connection on `listener` and performs the
/// handshake (the guest's side). Refuses unknown keys.
pub async fn accept(
    listener: &TcpListener,
    local_name: &str,
    local_device_id: Option<String>,
    key: &dyn KeySource,
    trust: &TrustSet,
) -> Result<SecureStream, String> {
    let (mut stream, _addr) = listener
        .accept()
        .await
        .map_err(|e| format!("Hands could not answer a connection: {e}"))?;
    // Client hello arrives first; then we answer with ours.
    let peer_body = read_framed(&mut stream).await?;
    let peer_frame = Frame::decode(&peer_body)?;
    let peer_ecdh = match &peer_frame {
        Frame::Hello { ecdh_pub, .. } => b64_decode(ecdh_pub)
            .ok_or_else(|| "The other computer's hello does not read true.".to_string())?,
        _ => return Err("The other computer did not say hello properly.".to_string()),
    };
    let peer_hello = HelloParts { frame: peer_frame, ecdh_pub_bytes: peer_ecdh };
    let rng = SystemRandom::new();
    let (my_hello, my_priv) = make_hello(local_name, local_device_id, key, &rng)?;
    write_raw(&mut stream, &my_hello.frame.encode_framed()).await?;
    finish_handshake(stream, key, trust, &my_hello, &peer_hello, my_priv, false).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::FileKey;

    fn temp_key(tag: &str) -> (FileKey, String) {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let n = NEXT.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!(
            "hands-transport-{}-{}-{}.json",
            std::process::id(),
            n,
            tag
        ));
        let _ = std::fs::remove_file(&path);
        let k = FileKey::new(path);
        let spki = k.spki_b64().unwrap();
        (k, spki)
    }

    async fn pair(
        server_trust_ok: bool,
    ) -> (
        Result<SecureStream, String>,
        Result<SecureStream, String>,
    ) {
        let (client_key, client_spki) = temp_key("client");
        let (server_key, server_spki) = temp_key("server");
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let mut client_trust = TrustSet::default();
        client_trust.by_name.insert("server-pc".into(), server_spki);
        let mut server_trust = TrustSet::default();
        server_trust.by_name.insert(
            "client-pc".into(),
            if server_trust_ok { client_spki } else { "bogus".into() },
        );
        let peer = Peer {
            name: "server-pc".into(),
            address: addr.ip().to_string(),
            port: addr.port(),
            spki_b64: String::new(),
            device_id: None,
        };
        let server_task = tokio::spawn(async move {
            accept(&listener, "server-pc", None, &server_key, &server_trust).await
        });
        let client_res = connect(&peer, "client-pc", None, &client_key, &client_trust).await;
        let server_res = server_task.await.unwrap();
        (client_res, server_res)
    }

    #[tokio::test]
    async fn mutual_success_and_frames_arrive_intact_in_order() {
        let (c, s) = pair(true).await;
        let mut client = c.expect("client handshake");
        let mut server = s.expect("server handshake");
        assert_eq!(client.peer_name(), "server-pc");
        assert_eq!(server.peer_name(), "client-pc");
        client.send(&Frame::Geometry { w: 1600, h: 900 }).await.unwrap();
        client.send(&Frame::Motion { x: 5, y: 6 }).await.unwrap();
        client.send(&Frame::Ping).await.unwrap();
        assert_eq!(server.recv().await.unwrap(), Frame::Geometry { w: 1600, h: 900 });
        assert_eq!(server.recv().await.unwrap(), Frame::Motion { x: 5, y: 6 });
        assert_eq!(server.recv().await.unwrap(), Frame::Ping);
        server.send(&Frame::Pong).await.unwrap();
        assert_eq!(client.recv().await.unwrap(), Frame::Pong);
    }

    #[tokio::test]
    async fn tampered_frame_fails_aead() {
        let (c, s) = pair(true).await;
        let mut client = c.expect("client handshake");
        let mut server = s.expect("server handshake");
        // Write a sealed-looking frame with garbage ciphertext
        // straight onto the wire, bypassing send().
        let garbage = vec![0xABu8; 32];
        let mut raw = Vec::new();
        raw.extend_from_slice(&(garbage.len() as u32).to_le_bytes());
        raw.extend_from_slice(&garbage);
        use tokio::io::AsyncWriteExt;
        client.stream.write_all(&raw).await.unwrap();
        let err = server.recv().await.expect_err("tampered frame must fail");
        assert!(err.contains("tampered"), "got: {err}");
    }

    #[tokio::test]
    async fn wrong_key_peer_is_refused() {
        let (c, s) = pair(false).await;
        assert!(c.is_err() || s.is_err(), "a wrong-key peer must be refused");
        if let Err(e) = &s {
            assert!(e.contains("refused"), "plain-words refusal, got: {e}");
        }
    }
}
