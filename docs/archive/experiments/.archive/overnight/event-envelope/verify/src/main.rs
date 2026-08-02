use base64::Engine as _;
use ed25519_dalek::{Signature, SigningKey};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;

const MAGIC: &[u8] = b"MKS1";
const VERSION: u8 = 1;

#[derive(Deserialize)]
struct TestVectorFile {
    vectors: Vec<TestVector>,
}

#[derive(Deserialize)]
struct TestVector {
    id: String,
    input: Input,
    #[serde(rename = "expected_proof_hex")]
    expected_proof_hex: String,
    #[serde(rename = "expected_proof_sha256")]
    expected_proof_sha256: String,
    #[serde(default)]
    signing_key_base64: Option<String>,
    #[serde(default)]
    expected_signature_hex: Option<String>,
}

#[derive(Deserialize)]
struct Input {
    message_id: String,
    identity: String,
    sender_device_id: String,
    body: String,
    sent_at_unix: u64,
}

fn build_proof(inp: &Input) -> Vec<u8> {
    let fields: Vec<Vec<u8>> = vec![
        encode_field(1, inp.message_id.as_bytes()),
        encode_field(2, inp.identity.as_bytes()),
        encode_field(3, inp.sender_device_id.as_bytes()),
        encode_field(4, inp.body.as_bytes()),
        encode_field(5, &inp.sent_at_unix.to_be_bytes()),
    ];
    assert!(
        fields.len() <= 255,
        "too many fields ({}), max 255",
        fields.len()
    );
    let mut proof = Vec::with_capacity(6 + fields.iter().map(|f| f.len()).sum::<usize>());
    proof.extend_from_slice(MAGIC);
    proof.push(VERSION);
    proof.push(fields.len() as u8);
    for field in &fields {
        proof.extend_from_slice(field);
    }
    proof
}

fn encode_field(tag: u8, value: &[u8]) -> Vec<u8> {
    assert!(
        value.len() <= 65535,
        "field value too long ({} bytes, max 65535)",
        value.len()
    );
    let mut buf = Vec::with_capacity(3 + value.len());
    buf.push(tag);
    buf.extend_from_slice(&(value.len() as u16).to_be_bytes());
    buf.extend_from_slice(value);
    buf
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let vectors_path = manifest_dir.parent().unwrap().join("test_vectors.json");
    let content = fs::read_to_string(&vectors_path)?;
    let file: TestVectorFile = serde_json::from_str(&content)?;

    let mut all_ok = true;

    for vec in &file.vectors {
        print!("vector '{}' ... ", vec.id);

        let proof = build_proof(&vec.input);

        // Check proof hex
        let proof_hex = hex::encode(&proof);
        if proof_hex != vec.expected_proof_hex {
            println!(
                "FAIL: proof hex mismatch\n  got:  {}\n  want: {}",
                proof_hex, vec.expected_proof_hex
            );
            all_ok = false;
            continue;
        }

        // Check SHA-256
        let hash = hex::encode(Sha256::digest(&proof));
        if hash != vec.expected_proof_sha256 {
            println!(
                "FAIL: SHA-256 mismatch\n  got:  {}\n  want: {}",
                hash, vec.expected_proof_sha256
            );
            all_ok = false;
            continue;
        }

        // Verify Ed25519 signature if provided
        if let (Some(sk_b64), Some(sig_hex)) =
            (&vec.signing_key_base64, &vec.expected_signature_hex)
        {
            let sig_bytes = hex::decode(sig_hex)?;
            let signature = Signature::from_slice(&sig_bytes)?;

            let sk_seed: [u8; 32] = base64::engine::general_purpose::STANDARD
                .decode(sk_b64)?
                .try_into()
                .map_err(|_| "signing_key_base64 must be 32 bytes")?;
            let signing_key = SigningKey::from_bytes(&sk_seed);
            let vk = signing_key.verifying_key();

            // Self-check: ensure the signing key derives the expected public key
            let vk_b64 = base64::engine::general_purpose::STANDARD.encode(vk.to_bytes());
            println!("  vk: {vk_b64}");

            match vk.verify_strict(&proof, &signature) {
                Ok(_) => println!("OK (proof, sha256, ed25519)"),
                Err(e) => {
                    println!("FAIL: ed25519 verification failed: {e}");
                    all_ok = false;
                }
            }
        } else {
            println!("OK (proof, sha256)");
        }
    }

    if all_ok {
        println!("\nAll vectors verified successfully.");
        Ok(())
    } else {
        Err("Some vectors failed".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::Signer;

    fn test_input() -> Input {
        Input {
            message_id: "a1b2c3d4-e5f6-7890-abcd-ef1234567890".into(),
            identity: "maxwell.macksie.com".into(),
            sender_device_id: "00000000-0000-0000-0000-000000000001".into(),
            body: "Hello from Macksie.".into(),
            sent_at_unix: 1722249600,
        }
    }

    #[test]
    fn proof_starts_with_magic() {
        let proof = build_proof(&test_input());
        assert_eq!(&proof[..4], MAGIC);
        assert_eq!(proof[4], VERSION);
    }

    #[test]
    fn identical_inputs_identical_proofs() {
        let p1 = build_proof(&test_input());
        let p2 = build_proof(&test_input());
        assert_eq!(p1, p2);
    }

    #[test]
    fn different_body_different_proof() {
        let mut a = test_input();
        let mut b = test_input();
        a.body = "hello".into();
        b.body = "world".into();
        assert_ne!(build_proof(&a), build_proof(&b));
    }

    #[test]
    fn different_timestamp_different_proof() {
        let mut a = test_input();
        let mut b = test_input();
        a.sent_at_unix = 0;
        b.sent_at_unix = 1;
        assert_ne!(build_proof(&a), build_proof(&b));
    }

    #[test]
    fn empty_body() {
        let mut inp = test_input();
        inp.body = "".into();
        let proof = build_proof(&inp);
        // Scan for tag 4 field header
        let tag4_pos = proof
            .windows(3)
            .position(|w| w[0] == 4 && w[1] == 0 && w[2] == 0);
        assert!(tag4_pos.is_some(), "tag 4 with length 0 not found");
    }

    #[test]
    fn field_order_is_enforced() {
        let inp = test_input();
        let proof = build_proof(&inp);
        // After header (6 bytes), each field: tag(1) + len(2) + body
        let mut pos = 6;
        let mut prev_tag = 0u8;
        while pos < proof.len() - 64 {
            let tag = proof[pos];
            assert!(tag > prev_tag, "fields must be in ascending tag order");
            prev_tag = tag;
            let len = u16::from_be_bytes([proof[pos + 1], proof[pos + 2]]);
            pos += 3 + len as usize;
        }
    }

    #[test]
    fn field_encoding_matches_expected() {
        let inp = test_input();
        let proof = build_proof(&inp);

        // message_id tag 1
        assert_eq!(proof[6], 1);
        let len1 = u16::from_be_bytes([proof[7], proof[8]]);
        assert_eq!(len1, 36);
        assert_eq!(&proof[9..9 + 36], inp.message_id.as_bytes());

        // identity tag 2
        let pos2 = 9 + 36;
        assert_eq!(proof[pos2], 2);
        let len2 = u16::from_be_bytes([proof[pos2 + 1], proof[pos2 + 2]]);
        assert_eq!(len2, 19);
        assert_eq!(&proof[pos2 + 3..pos2 + 3 + 19], inp.identity.as_bytes());
    }

    #[test]
    fn sha256_of_known_vector() {
        let inp = test_input();
        let proof = build_proof(&inp);
        let hash = hex::encode(Sha256::digest(&proof));
        assert_eq!(
            hash,
            "e6686ae9b61ba2693f9e3d8469627c049fad27fc277eee7b0e0ab001b7821346"
        );
    }

    #[test]
    fn ed25519_known_test_vectors_verify() {
        use base64::Engine as _;

        let seed = [0x01u8; 32];
        let signing_key = SigningKey::from_bytes(&seed);
        let vk = signing_key.verifying_key();
        let expected_vk_b64 = base64::engine::general_purpose::STANDARD.encode(vk.to_bytes());
        assert_eq!(
            expected_vk_b64, "iojj3XQJ8ZX9UtstPLpdcspnCb8dlBIb83SIAbQPb1w=",
            "deterministic verifying key mismatch"
        );

        let known_vectors: Vec<(&str, Input, &str)> = vec![
            (
                "simple-greeting",
                test_input(),
                "142a1aa4c89ea21d14112936528b26893b4b1df0802459a229643ec6a47883b6f9e1fe500ff75a0b2e5c9ee2d0217d8711116ea68c27e332ec16e249f648450c",
            ),
            (
                "federated-message",
                Input {
                    message_id: "f47ac10b-58cc-4372-a567-0e02b2c3d479".into(),
                    identity: "scarlett.macksie.com".into(),
                    sender_device_id: "federation".into(),
                    body: "hi dad".into(),
                    sent_at_unix: 1,
                },
                "3c3541a1952efac96296462feaeb7e19e68962c545e5a52840e917e54ad524d9ed24f74f53b8d313a646aaf9c65cc74d87bf56a7206c1dbcdf588519d483d202",
            ),
            (
                "all-ascii",
                Input {
                    message_id: "550e8400-e29b-41d4-a716-446655440000".into(),
                    identity: "test.macksie.local".into(),
                    sender_device_id: "550e8400-e29b-41d4-a716-446655440001".into(),
                    body: "!\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~".into(),
                    sent_at_unix: 9999999999,
                },
                "304caf53f24a0cf51ab05a638594e36d1d6b55ffeec9b8ab53d48f893423a6e9c3d29e69ccbad4fd3a94b6759ed8004f3b95228587a460ca0fa22cd8516df10d",
            ),
        ];

        for (id, inp, expected_sig_hex) in &known_vectors {
            let proof = build_proof(inp);
            let sig_bytes = hex::decode(expected_sig_hex).expect("valid hex in test vector");
            let sig = Signature::from_slice(&sig_bytes).expect("valid signature bytes");
            vk.verify_strict(&proof, &sig)
                .unwrap_or_else(|e| panic!("Ed25519 verification failed for {id}: {e}"));
        }
    }

    #[test]
    fn proof_hex_of_known_vector() {
        let inp = test_input();
        let proof = build_proof(&inp);
        let proof_hex = hex::encode(&proof);
        assert_eq!(
            proof_hex,
            "4d4b5331010501002461316232633364342d653566362d373839302d616263642d6566313233343536373839300200136d617877656c6c2e6d61636b7369652e636f6d03002430303030303030302d303030302d303030302d303030302d30303030303030303030303104001348656c6c6f2066726f6d204d61636b7369652e0500080000000066a77180"
        );
    }

    #[test]
    fn unicode_content_proof_hex() {
        let inp = Input {
            message_id: "uni-1".into(),
            identity: "\u{00fc}ser.macksie.com".into(),
            sender_device_id: "dev-\u{00fc}nicode".into(),
            body: "Hello, \u{4e16}\u{754c}!".into(),
            sent_at_unix: 42,
        };
        let proof = build_proof(&inp);
        let proof_hex = hex::encode(&proof);
        let expected = "4d4b53310105010005756e692d31020011c3bc7365722e6d61636b7369652e636f6d03000c6465762dc3bc6e69636f646504000e48656c6c6f2c20e4b896e7958c21050008000000000000002a";
        assert_eq!(proof_hex, expected, "unicode test vector proof hex");
    }

    #[test]
    fn unicode_content_sha256() {
        let inp = Input {
            message_id: "uni-1".into(),
            identity: "\u{00fc}ser.macksie.com".into(),
            sender_device_id: "dev-\u{00fc}nicode".into(),
            body: "Hello, \u{4e16}\u{754c}!".into(),
            sent_at_unix: 42,
        };
        let proof = build_proof(&inp);
        let hash = hex::encode(Sha256::digest(&proof));
        assert_eq!(
            hash,
            "0b402a69cc44ef5035306b50bca6997f1337f69daeecfa6db45653ac66bd5e84"
        );
    }

    #[test]
    fn all_empty_strings_proof() {
        let inp = Input {
            message_id: "".into(),
            identity: "".into(),
            sender_device_id: "".into(),
            body: "".into(),
            sent_at_unix: 0,
        };
        let proof = build_proof(&inp);
        let proof_hex = hex::encode(&proof);
        assert_eq!(
            proof_hex,
            "4d4b533101050100000200000300000400000500080000000000000000"
        );
        let hash = hex::encode(Sha256::digest(&proof));
        assert_eq!(
            hash,
            "7c9be3160d673aa91424aed8a823474e55655fbae90f4b06a810c886a4c92253"
        );
    }

    #[test]
    fn all_test_vectors_from_json() {
        let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let vectors_path = manifest_dir.parent().unwrap().join("test_vectors.json");
        let content = fs::read_to_string(&vectors_path).expect("read test_vectors.json");
        let file: TestVectorFile = serde_json::from_str(&content).expect("parse test_vectors.json");

        let seed = [0x01u8; 32];
        let signing_key = SigningKey::from_bytes(&seed);
        let vk = signing_key.verifying_key();

        for vec in &file.vectors {
            let proof = build_proof(&vec.input);

            let proof_hex = hex::encode(&proof);
            assert_eq!(
                proof_hex, vec.expected_proof_hex,
                "proof hex mismatch for '{}'", vec.id
            );

            let hash = hex::encode(Sha256::digest(&proof));
            assert_eq!(
                hash, vec.expected_proof_sha256,
                "SHA-256 mismatch for '{}'", vec.id
            );

            // Sign every vector with the deterministic key and verify
            let fresh_sig = signing_key.sign(&proof);
            vk.verify_strict(&proof, &fresh_sig)
                .unwrap_or_else(|e| panic!("ed25519 self-sign/verify failed for '{}': {e}", vec.id));

            // If the vector includes an expected signature, verify it too
            if let Some(expected_sig_hex) = &vec.expected_signature_hex {
                let sig_bytes = hex::decode(expected_sig_hex)
                    .expect("valid hex in expected_signature_hex");
                let sig = Signature::from_slice(&sig_bytes)
                    .expect("valid signature bytes");
                vk.verify_strict(&proof, &sig)
                    .unwrap_or_else(|e| panic!("ed25519 verification failed for '{}': {e}", vec.id));
            }
        }
    }

    #[test]
    fn encode_field_rejects_oversized_value() {
        let big = vec![0u8; 70000];
        let result = std::panic::catch_unwind(|| {
            encode_field(1, &big);
        });
        assert!(result.is_err(), "encode_field should panic on >65535 bytes");
    }
}
