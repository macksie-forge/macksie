//! The Sync face's bridge to this machine's own Syncthing.
//!
//! Read-only, by design: this module reads the local Syncthing
//! config to find where its REST API lives and the API key that
//! guards it, asks the API how this node stands, and shapes the
//! answer for the desktop face. It never changes Syncthing's
//! config, never restarts it, and never returns the API key — the
//! key is read here, used here, and dropped here. It is never
//! logged, never stored, and never part of the answer.
//!
//! When Syncthing is not installed, not configured, or not
//! answering, the answer says so in plain words with
//! `reachable: false` — the face shows that sentence and no
//! borrowed numbers.

use serde_json::{Value, json};
use std::path::PathBuf;
use std::time::Duration;

/// Where this machine's Syncthing keeps its config, in the order
/// the installs on these machines use: the per-user config first
/// (the AGENTS.md layout: `~/.config/syncthing/config.xml`), then
/// the state-dir layout newer Syncthing versions prefer.
fn config_candidates() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(home) = std::env::var_os("HOME") {
        let home = PathBuf::from(home);
        out.push(home.join(".config").join("syncthing").join("config.xml"));
        out.push(
            home.join(".local")
                .join("state")
                .join("syncthing")
                .join("config.xml"),
        );
        out.push(
            home.join("snap")
                .join("syncthing")
                .join("common")
                .join("config.xml"),
        );
    }
    out
}

/// The text between one pair of XML tags, trimmed — enough for
/// the two values this bridge needs (`<apikey>` inside `<gui>`,
/// and the `<address>` that same block carries). Deliberately
/// not a general XML parser: Syncthing writes this file in one
/// stable shape, and anything unexpected simply reads as absent.
fn tag_text(xml: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = xml.find(&open)? + open.len();
    let end = xml[start..].find(&close)? + start;
    let value = xml[start..end].trim();
    if value.is_empty() {
        None
    } else {
        Some(value.to_string())
    }
}

/// The `<gui>…</gui>` block of the config — the API key and its
/// listen address both live there, and nowhere else.
fn gui_block(xml: &str) -> Option<&str> {
    let start = xml.find("<gui")?;
    let body_start = xml[start..].find('>')? + start + 1;
    let end = xml[body_start..].find("</gui>")? + body_start;
    Some(&xml[body_start..end])
}

/// What the bridge needs from the config: the API's base URL and
/// its key. `None` when the config does not stand or does not
/// carry them — the caller then answers honestly unreachable.
fn config_facts(xml: &str) -> Option<(String, String)> {
    let gui = gui_block(xml)?;
    let apikey = tag_text(gui, "apikey")?;
    let address = tag_text(gui, "address").unwrap_or_else(|| "127.0.0.1:8384".to_string());
    let base = if address.starts_with("http://") || address.starts_with("https://") {
        address.trim_end_matches('/').to_string()
    } else if address == "0.0.0.0:8384" || address.starts_with("0.0.0.0:") {
        // A GUI bound to every interface is still reached over
        // loopback from this machine.
        let port = address.rsplit(':').next().unwrap_or("8384");
        format!("http://127.0.0.1:{port}")
    } else {
        format!("http://{address}")
    };
    Some((base, apikey))
}

/// One folder of the config: its id and the label the member gave
/// it (the id again when they gave none).
fn config_folders(xml: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(at) = rest.find("<folder") {
        let tag_end = match rest[at..].find('>') {
            Some(end) => at + end,
            None => break,
        };
        let tag = &rest[at..tag_end];
        let attr = |name: &str| -> Option<String> {
            let needle = format!("{name}=\"");
            let start = tag.find(&needle)? + needle.len();
            let end = tag[start..].find('"')? + start;
            Some(tag[start..end].to_string())
        };
        if let Some(id) = attr("id") {
            let label = attr("label")
                .filter(|label| !label.is_empty())
                .unwrap_or_else(|| id.clone());
            out.push((id, label));
        }
        rest = &rest[tag_end..];
    }
    out
}

/// Shape one folder's `/rest/db/status` answer for the face:
/// Syncthing's own state word and counts, nothing reinterpreted.
fn folder_view(id: &str, label: &str, status: Option<&Value>) -> Value {
    let get = |key: &str| {
        status
            .and_then(|s| s.get(key))
            .cloned()
            .unwrap_or(Value::Null)
    };
    let num = |key: &str| get(key).as_u64().unwrap_or(0);
    json!({
        "id": id,
        "label": label,
        "state": get("state").as_str().unwrap_or("unknown"),
        "need_files": num("needFiles"),
        "need_bytes": num("needBytes"),
        "need_deletes": num("needDeletes"),
        "global_bytes": num("globalBytes"),
        "local_bytes": num("localBytes"),
        "errors": num("errors"),
        "pull_errors": num("pullErrors"),
    })
}

/// Shape the `/rest/system/connections` answer: one row per
/// device Syncthing knows, connected or not, with the address it
/// is actually using (empty when it is not connected).
fn connections_view(connections: Option<&Value>) -> Vec<Value> {
    let Some(map) = connections
        .and_then(|answer| answer.get("connections"))
        .and_then(|rows| rows.as_object())
    else {
        return Vec::new();
    };
    let mut out: Vec<Value> = map
        .iter()
        .map(|(device_id, row)| {
            json!({
                "device_id": device_id,
                "connected": row.get("connected").and_then(|v| v.as_bool()).unwrap_or(false),
                "address": row.get("address").and_then(|v| v.as_str()).unwrap_or(""),
                "type": row.get("type").and_then(|v| v.as_str()).unwrap_or(""),
            })
        })
        .collect();
    out.sort_by(|a, b| a["device_id"].as_str().cmp(&b["device_id"].as_str()));
    out
}

fn unreachable(message: &str) -> Value {
    json!({ "reachable": false, "message": message })
}

/// The Sync face's one question: how does this machine's
/// Syncthing stand? Answered from its own REST API or not at all.
#[tauri::command]
pub async fn syncthing_status() -> Result<Value, String> {
    let Some(config_path) = config_candidates().into_iter().find(|path| path.is_file()) else {
        return Ok(unreachable(
            "Syncthing is not set up on this machine — no config file was found.",
        ));
    };
    let Ok(xml) = std::fs::read_to_string(&config_path) else {
        return Ok(unreachable(
            "Syncthing's config file is here but would not read.",
        ));
    };
    let Some((base, apikey)) = config_facts(&xml) else {
        return Ok(unreachable(
            "Syncthing's config does not carry an API key, so its standing cannot be asked.",
        ));
    };
    let folders = config_folders(&xml);

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(3))
        .build()
        .map_err(|error| format!("Could not build the Syncthing client: {error}"))?;
    let get = |path: String| {
        let client = client.clone();
        let base = base.clone();
        let apikey = apikey.clone();
        async move {
            client
                .get(format!("{base}{path}"))
                .header("X-API-Key", apikey)
                .send()
                .await
                .ok()?
                .json::<Value>()
                .await
                .ok()
        }
    };

    let Some(system) = get("/rest/system/status".to_string()).await else {
        return Ok(unreachable(
            "Syncthing is not answering on this machine. It may be stopped, or it starts when you sign in.",
        ));
    };
    let version_answer = get("/rest/system/version".to_string()).await;
    let connections = get("/rest/system/connections".to_string()).await;
    let errors_answer = get("/rest/system/error".to_string()).await;
    let mut folder_rows = Vec::new();
    for (id, label) in folders.iter().take(32) {
        let encoded = urlencoding(id);
        let status = get(format!("/rest/db/status?folder={encoded}")).await;
        folder_rows.push(folder_view(id, label, status.as_ref()));
    }
    let errors: Vec<String> = errors_answer
        .as_ref()
        .and_then(|answer| answer.get("errors"))
        .and_then(|rows| rows.as_array())
        .map(|rows| {
            rows.iter()
                .filter_map(|row| {
                    row.get("message")
                        .and_then(|m| m.as_str())
                        .map(str::to_string)
                })
                .collect()
        })
        .unwrap_or_default();

    Ok(json!({
        "reachable": true,
        "my_id": system.get("myID").and_then(|v| v.as_str()),
        "version": version_answer
            .as_ref()
            .and_then(|answer| answer.get("version"))
            .and_then(|v| v.as_str())
            .or_else(|| system.get("version").and_then(|v| v.as_str())),
        "folders": folder_rows,
        "connections": connections_view(connections.as_ref()),
        "errors": errors,
    }))
}

/// Percent-encode a folder id for a query value — the same small
/// alphabet the shell's API-path validation allows through.
fn urlencoding(value: &str) -> String {
    let mut out = String::new();
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"<configuration version="37">
  <folder id="pics-2026" label="Pictures" path="/home/x/Pictures" type="sendreceive"></folder>
  <folder id="docs" path="/home/x/Docs" type="sendonly"></folder>
  <gui enabled="true" tls="false">
    <address>127.0.0.1:8384</address>
    <apikey>TESTKEY-NOT-A-REAL-KEY</apikey>
  </gui>
</configuration>"#;

    #[test]
    fn config_facts_reads_the_gui_key_and_address() {
        let (base, key) = config_facts(SAMPLE).expect("facts");
        assert_eq!(base, "http://127.0.0.1:8384");
        assert_eq!(key, "TESTKEY-NOT-A-REAL-KEY");
        assert!(config_facts("<configuration></configuration>").is_none());
    }

    #[test]
    fn config_folders_carry_labels_and_fall_back_to_ids() {
        assert_eq!(
            config_folders(SAMPLE),
            vec![
                ("pics-2026".to_string(), "Pictures".to_string()),
                ("docs".to_string(), "docs".to_string()),
            ]
        );
    }

    #[test]
    fn folder_view_carries_syncthings_own_words() {
        let status = json!({"state": "syncing", "needFiles": 3, "needBytes": 99, "globalBytes": 1000, "localBytes": 901, "errors": 0, "pullErrors": 1});
        let view = folder_view("pics-2026", "Pictures", Some(&status));
        assert_eq!(view["state"], "syncing");
        assert_eq!(view["need_files"], 3);
        assert_eq!(view["pull_errors"], 1);
        let missing = folder_view("docs", "docs", None);
        assert_eq!(missing["state"], "unknown");
    }

    #[test]
    fn connections_view_sorts_and_defaults_honestly() {
        let answer = json!({"connections": {
            "DEV-B": {"connected": true, "address": "192.168.1.9:22000", "type": "tcp-client"},
            "DEV-A": {"connected": false}
        }});
        let rows = connections_view(Some(&answer));
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0]["device_id"], "DEV-A");
        assert_eq!(rows[0]["connected"], false);
        assert_eq!(rows[1]["address"], "192.168.1.9:22000");
        assert!(connections_view(None).is_empty());
    }

    #[test]
    fn folder_ids_are_encoded_for_the_query() {
        assert_eq!(urlencoding("my folder/1"), "my%20folder%2F1");
        assert_eq!(urlencoding("plain-id_2"), "plain-id_2");
    }
}
