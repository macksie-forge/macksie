use base64::{Engine as _, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signature, Signer, SigningKey};
use getrandom::{SysRng, rand_core::UnwrapErr};
use reqwest::blocking::{Client, Response};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    env, fs,
    fs::OpenOptions,
    io::Write,
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;

type AppResult<T> = Result<T, String>;

#[derive(Debug, Deserialize)]
struct PairingInfo {
    identity: String,
}

#[derive(Debug, Deserialize)]
struct PairingStart {
    code: String,
}

#[derive(Debug, Deserialize)]
struct PairingChallenge {
    challenge: String,
}

#[derive(Debug, Deserialize, Serialize)]
struct PairingApproval {
    code: String,
    identity: String,
    device_id: String,
    device_name: String,
    device_type: String,
    public_key: String,
    signature: String,
}

#[derive(Debug, Deserialize, Serialize)]
struct TrustedDevice {
    identity: String,
    device_id: String,
    device_name: String,
    device_type: String,
    public_key: String,
    paired_at_unix: u64,
}

#[derive(Debug, Deserialize, Serialize)]
struct SignedMessageRequest {
    protocol_version: u8,
    message_id: String,
    identity: String,
    sender_device_id: String,
    body: String,
    sent_at_unix: u64,
    signature: String,
}

#[derive(Debug, Deserialize, Serialize)]
struct StoredMessage {
    protocol_version: u8,
    message_id: String,
    identity: String,
    sender_device_id: String,
    body: String,
    sent_at_unix: u64,
    accepted_at_unix: u64,
    signature: String,
}

#[derive(Debug, Deserialize, Serialize)]
struct RelaySendRequest {
    protocol_version: u8,
    message_id: String,
    sender_device_id: String,
    to_identity: String,
    body: String,
    sent_at_unix: u64,
    signature: String,
}

#[derive(Debug, Deserialize, Serialize)]
struct RelaySendResponse {
    sent: bool,
    to_identity: String,
}

#[derive(Deserialize, Serialize)]
struct ClientDevice {
    device_id: Uuid,
    device_name: String,
    device_type: String,
}

#[derive(Deserialize, Serialize)]
struct StoredKey {
    version: u8,
    algorithm: String,
    private_key: String,
}

struct ClientKeys {
    signing_key: SigningKey,
}

#[derive(Serialize)]
struct PairingProof<'a> {
    protocol_version: u8,
    challenge: &'a str,
    identity: &'a str,
    device_id: &'a str,
    device_name: &'a str,
    device_type: &'a str,
    public_key: &'a str,
}

#[derive(Serialize)]
struct MessageProof<'a> {
    protocol_version: u8,
    message_id: &'a str,
    identity: &'a str,
    sender_device_id: &'a str,
    body: &'a str,
    sent_at_unix: u64,
}

#[derive(Serialize)]
struct RelayProof<'a> {
    protocol_version: u8,
    message_id: &'a str,
    sender_device_id: &'a str,
    to_identity: &'a str,
    body: &'a str,
    sent_at_unix: u64,
}

fn main() {
    if let Err(error) = run() {
        eprintln!("Macksie Client failed: {error}");
        std::process::exit(1);
    }
}

fn run() -> AppResult<()> {
    let arguments: Vec<String> = env::args().skip(1).collect();

    let command = arguments.first().map(String::as_str).unwrap_or("demo");

    let base_url = arguments
        .get(1)
        .cloned()
        .unwrap_or_else(|| "http://127.0.0.1:7331".to_string());

    let message = if arguments.len() > 2 {
        arguments[2..].join(" ")
    } else {
        "Hello from the first Macksie client.".to_string()
    };

    let client = Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|error| format!("Could not create HTTP client: {error}"))?;

    let device = load_device()?;
    let keys = load_keys()?;

    match command {
        "pair" => {
            let trusted = pair(&client, &base_url, &device, &keys)?;
            print_json("PAIRED DEVICE", &trusted)?;
        }
        "send" => {
            let stored = send_message(&client, &base_url, &device, &keys, &message)?;
            print_json("SIGNED MESSAGE ACCEPTED", &stored)?;
        }
        "messages" => {
            let messages = list_messages(&client, &base_url)?;
            print_json("MESSAGES", &messages)?;
        }
        "relay" => {
            let to_identity = arguments.get(2).ok_or_else(|| {
                "Usage: macksie-client relay BASE_URL TO_IDENTITY MESSAGE".to_string()
            })?;

            if arguments.len() < 4 {
                return Err(
                    "Usage: macksie-client relay BASE_URL TO_IDENTITY MESSAGE".to_string(),
                );
            }

            let relay_body = arguments[3..].join(" ");

            let result =
                relay_message(&client, &base_url, &device, &keys, to_identity, &relay_body)?;

            print_json("RELAYED", &result)?;
        }
        "demo" => {
            let trusted = pair(&client, &base_url, &device, &keys)?;
            print_json("PAIRED DEVICE", &trusted)?;

            let stored = send_message(&client, &base_url, &device, &keys, &message)?;
            print_json("SIGNED MESSAGE ACCEPTED", &stored)?;

            let messages = list_messages(&client, &base_url)?;
            print_json("ALL MESSAGES", &messages)?;
        }
        _ => {
            return Err("Usage: macksie-client [demo|pair|send|messages] \
                 [BASE_URL] [MESSAGE], or \
                 macksie-client relay BASE_URL TO_IDENTITY MESSAGE"
                .to_string());
        }
    }

    Ok(())
}

fn pair(
    client: &Client,
    base_url: &str,
    device: &ClientDevice,
    keys: &ClientKeys,
) -> AppResult<TrustedDevice> {
    let info: PairingInfo = get_json(client, &format!("{base_url}/api/v1/pairing/info"))?;

    let start: PairingStart = post_empty(client, &format!("{base_url}/api/v1/pairing/start"))?;

    let challenge: PairingChallenge = get_json(
        client,
        &format!("{base_url}/api/v1/pairing/challenge/{}", start.code),
    )?;

    let device_id = device.device_id.to_string();
    let public_key = keys.public_key_base64();

    let mut approval = PairingApproval {
        code: start.code,
        identity: info.identity,
        device_id,
        device_name: device.device_name.clone(),
        device_type: device.device_type.clone(),
        public_key,
        signature: String::new(),
    };

    let proof = serde_json::to_vec(&PairingProof {
        protocol_version: 1,
        challenge: &challenge.challenge,
        identity: &approval.identity,
        device_id: &approval.device_id,
        device_name: &approval.device_name,
        device_type: &approval.device_type,
        public_key: &approval.public_key,
    })
    .map_err(|error| format!("Could not serialize pairing proof: {error}"))?;

    approval.signature = keys.sign_base64(&proof);

    post_json(
        client,
        &format!("{base_url}/api/v1/pairing/approve"),
        &approval,
    )
}

fn send_message(
    client: &Client,
    base_url: &str,
    device: &ClientDevice,
    keys: &ClientKeys,
    body: &str,
) -> AppResult<StoredMessage> {
    let info: PairingInfo = get_json(client, &format!("{base_url}/api/v1/pairing/info"))?;

    let mut request = SignedMessageRequest {
        protocol_version: 1,
        message_id: Uuid::new_v4().to_string(),
        identity: info.identity,
        sender_device_id: device.device_id.to_string(),
        body: body.to_string(),
        sent_at_unix: now_unix()?,
        signature: String::new(),
    };

    let proof = serde_json::to_vec(&MessageProof {
        protocol_version: request.protocol_version,
        message_id: &request.message_id,
        identity: &request.identity,
        sender_device_id: &request.sender_device_id,
        body: &request.body,
        sent_at_unix: request.sent_at_unix,
    })
    .map_err(|error| format!("Could not serialize message proof: {error}"))?;

    request.signature = keys.sign_base64(&proof);

    post_json(client, &format!("{base_url}/api/v1/messages"), &request)
}

fn list_messages(client: &Client, base_url: &str) -> AppResult<Vec<StoredMessage>> {
    get_json(client, &format!("{base_url}/api/v1/messages"))
}

/// Asks this device's own Core (at `base_url`) to relay a message to a
/// *different* Macksie identity via the directory. Requires this device
/// to already be paired with that Core.
fn relay_message(
    client: &Client,
    base_url: &str,
    device: &ClientDevice,
    keys: &ClientKeys,
    to_identity: &str,
    body: &str,
) -> AppResult<RelaySendResponse> {
    let mut request = RelaySendRequest {
        protocol_version: 1,
        message_id: Uuid::new_v4().to_string(),
        sender_device_id: device.device_id.to_string(),
        to_identity: to_identity.to_string(),
        body: body.to_string(),
        sent_at_unix: now_unix()?,
        signature: String::new(),
    };

    let proof = serde_json::to_vec(&RelayProof {
        protocol_version: request.protocol_version,
        message_id: &request.message_id,
        sender_device_id: &request.sender_device_id,
        to_identity: &request.to_identity,
        body: &request.body,
        sent_at_unix: request.sent_at_unix,
    })
    .map_err(|error| format!("Could not serialize relay proof: {error}"))?;

    request.signature = keys.sign_base64(&proof);

    post_json(client, &format!("{base_url}/api/v1/federation/send"), &request)
}

fn get_json<T: DeserializeOwned>(client: &Client, url: &str) -> AppResult<T> {
    let response = client
        .get(url)
        .send()
        .map_err(|error| format!("GET {url} failed: {error}"))?;

    decode_response(response)
}

fn post_empty<T: DeserializeOwned>(client: &Client, url: &str) -> AppResult<T> {
    let response = client
        .post(url)
        .send()
        .map_err(|error| format!("POST {url} failed: {error}"))?;

    decode_response(response)
}

fn post_json<B: Serialize, T: DeserializeOwned>(
    client: &Client,
    url: &str,
    body: &B,
) -> AppResult<T> {
    let response = client
        .post(url)
        .json(body)
        .send()
        .map_err(|error| format!("POST {url} failed: {error}"))?;

    decode_response(response)
}

fn decode_response<T: DeserializeOwned>(response: Response) -> AppResult<T> {
    let status = response.status();

    let text = response
        .text()
        .map_err(|error| format!("Could not read HTTP response: {error}"))?;

    if !status.is_success() {
        return Err(format!("HTTP {status}: {text}"));
    }

    serde_json::from_str(&text)
        .map_err(|error| format!("Invalid server response: {error}; body: {text}"))
}

fn load_device() -> AppResult<ClientDevice> {
    let path = config_dir()?.join("device.json");

    if path.exists() {
        let text = fs::read_to_string(&path)
            .map_err(|error| format!("Could not read {}: {error}", path.display()))?;

        return serde_json::from_str(&text)
            .map_err(|error| format!("Invalid device file: {error}"));
    }

    let hostname = fs::read_to_string("/etc/hostname").unwrap_or_else(|_| "linux".to_string());

    let hostname = hostname.trim();

    let device = ClientDevice {
        device_id: Uuid::new_v4(),
        device_name: format!(
            "{}-client",
            if hostname.is_empty() {
                "macksie"
            } else {
                hostname
            }
        ),
        device_type: "linux-client".to_string(),
    };

    write_private_json(&path, &device)?;
    println!("Created client device: {}", path.display());

    Ok(device)
}

fn load_keys() -> AppResult<ClientKeys> {
    let path = config_dir()?.join("keys.json");

    if path.exists() {
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600))
            .map_err(|error| format!("Could not secure {}: {error}", path.display()))?;

        let text = fs::read_to_string(&path)
            .map_err(|error| format!("Could not read {}: {error}", path.display()))?;

        let stored: StoredKey = serde_json::from_str(&text)
            .map_err(|error| format!("Invalid client key file: {error}"))?;

        let decoded = STANDARD
            .decode(stored.private_key)
            .map_err(|error| format!("Invalid client key encoding: {error}"))?;

        let bytes: [u8; 32] = decoded
            .try_into()
            .map_err(|_| "Client private key must contain 32 bytes".to_string())?;

        return Ok(ClientKeys {
            signing_key: SigningKey::from_bytes(&bytes),
        });
    }

    let mut random = UnwrapErr(SysRng);
    let signing_key = SigningKey::generate(&mut random);

    let stored = StoredKey {
        version: 1,
        algorithm: "ed25519".to_string(),
        private_key: STANDARD.encode(signing_key.to_bytes()),
    };

    write_private_json(&path, &stored)?;
    println!("Created client signing key: {}", path.display());

    Ok(ClientKeys { signing_key })
}

impl ClientKeys {
    fn public_key_base64(&self) -> String {
        STANDARD.encode(self.signing_key.verifying_key().to_bytes())
    }

    fn sign_base64(&self, message: &[u8]) -> String {
        let signature: Signature = self.signing_key.sign(message);
        STANDARD.encode(signature.to_bytes())
    }
}

fn config_dir() -> AppResult<PathBuf> {
    let home = env::var("HOME").map_err(|error| format!("HOME is unavailable: {error}"))?;

    let directory = PathBuf::from(home).join(".config").join("macksie-client");

    fs::create_dir_all(&directory)
        .map_err(|error| format!("Could not create {}: {error}", directory.display()))?;

    Ok(directory)
}

fn write_private_json<T: Serialize>(path: &Path, value: &T) -> AppResult<()> {
    let text = serde_json::to_string_pretty(value)
        .map_err(|error| format!("Could not serialize local data: {error}"))?;

    let mut file = OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .mode(0o600)
        .open(path)
        .map_err(|error| format!("Could not open {}: {error}", path.display()))?;

    file.write_all(format!("{text}\n").as_bytes())
        .map_err(|error| format!("Could not write {}: {error}", path.display()))?;

    fs::set_permissions(path, fs::Permissions::from_mode(0o600))
        .map_err(|error| format!("Could not secure {}: {error}", path.display()))
}

fn print_json<T: Serialize>(title: &str, value: &T) -> AppResult<()> {
    let text = serde_json::to_string_pretty(value)
        .map_err(|error| format!("Could not display response: {error}"))?;

    println!("\n=== {title} ===\n{text}");
    Ok(())
}

fn now_unix() -> AppResult<u64> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .map_err(|error| format!("System clock is invalid: {error}"))
}
