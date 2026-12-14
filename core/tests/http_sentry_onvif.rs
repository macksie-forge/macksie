//! Sentry's add flow over HTTP, against an in-process FAKE ONVIF camera
//! on loopback (WS-Security digest checked) and the synthetic RTSP
//! source. Multicast discovery on a real LAN is hardware-only; the
//! parser and the sender are proven in the module's unit tests.

mod sentry_support;
use axum::{Router, extract::State, routing::post};
use base64::Engine as _;
use sentry_support::*;
use serde_json::json;
use sha1::{Digest, Sha1};
use std::sync::{Arc, Mutex};
use tempfile::TempDir;

struct FakeOnvif {
    user: String,
    password: String,
    rtsp_main: String,
    rtsp_sub: String,
    port: Mutex<u16>,
    calls: Mutex<Vec<String>>,
}

fn between<'a>(text: &'a str, open: &str, close: &str) -> Option<&'a str> {
    let start = text.find(open)? + open.len();
    let rest = &text[start..];
    Some(&rest[..rest.find(close)?])
}

fn digest_ok(fake: &FakeOnvif, body: &str) -> bool {
    let (Some(user), Some(digest), Some(nonce), Some(created)) = (
        between(body, "<Username>", "</Username>"),
        between(body, "PasswordDigest\">", "</Password>"),
        between(body, "Base64Binary\">", "</Nonce>"),
        between(body, "wssecurity-utility-1.0.xsd\">", "</Created>"),
    ) else {
        return false;
    };
    let Ok(nonce) = base64::engine::general_purpose::STANDARD.decode(nonce) else {
        return false;
    };
    let mut hasher = Sha1::new();
    hasher.update(&nonce);
    hasher.update(created.as_bytes());
    hasher.update(fake.password.as_bytes());
    user == fake.user
        && base64::engine::general_purpose::STANDARD.encode(hasher.finalize()) == digest
}

async fn device(
    State(fake): State<Arc<FakeOnvif>>,
    body: String,
) -> (axum::http::StatusCode, String) {
    use axum::http::StatusCode;
    let port = *fake.port.lock().unwrap();
    if !digest_ok(&fake, &body) {
        fake.calls.lock().unwrap().push("denied".into());
        return (
            StatusCode::UNAUTHORIZED,
            "<s:Fault><s:Reason>Sender not Authorized</s:Reason></s:Fault>".into(),
        );
    }
    let reply = if body.contains("GetCapabilities") {
        fake.calls.lock().unwrap().push("caps".into());
        format!(
            "<tds:GetCapabilitiesResponse><tds:Capabilities><tt:Media><tt:XAddr>http://127.0.0.1:{port}/onvif/media</tt:XAddr></tt:Media></tds:Capabilities></tds:GetCapabilitiesResponse>"
        )
    } else if body.contains("GetProfiles") {
        fake.calls.lock().unwrap().push("profiles".into());
        concat!(
            "<trt:GetProfilesResponse>",
            "<trt:Profiles token=\"P_sub\"><tt:Name>sub</tt:Name><tt:VideoEncoderConfiguration><tt:Encoding>H264</tt:Encoding><tt:Resolution><tt:Width>320</tt:Width><tt:Height>180</tt:Height></tt:Resolution></tt:VideoEncoderConfiguration></trt:Profiles>",
            "<trt:Profiles token=\"P_main\"><tt:Name>main</tt:Name><tt:VideoEncoderConfiguration><tt:Encoding>H264</tt:Encoding><tt:Resolution><tt:Width>1280</tt:Width><tt:Height>720</tt:Height></tt:Resolution></tt:VideoEncoderConfiguration><tt:PTZConfiguration token=\"z\"><tt:Name>z</tt:Name></tt:PTZConfiguration></trt:Profiles>",
            "</trt:GetProfilesResponse>"
        ).to_string()
    } else if body.contains("GetStreamUri") {
        let uri = if body.contains("P_main") {
            &fake.rtsp_main
        } else {
            &fake.rtsp_sub
        };
        fake.calls.lock().unwrap().push(format!(
            "uri:{}",
            if body.contains("P_main") {
                "main"
            } else {
                "sub"
            }
        ));
        format!(
            "<trt:GetStreamUriResponse><trt:MediaUri><tt:Uri>{uri}</tt:Uri></trt:MediaUri></trt:GetStreamUriResponse>"
        )
    } else {
        return (StatusCode::BAD_REQUEST, "?".into());
    };
    (
        StatusCode::OK,
        format!("<s:Envelope><s:Body>{reply}</s:Body></s:Envelope>"),
    )
}

async fn spawn_fake(
    user: &str,
    password: &str,
    rtsp_main: String,
    rtsp_sub: String,
) -> (u16, Arc<FakeOnvif>) {
    let fake = Arc::new(FakeOnvif {
        user: user.into(),
        password: password.into(),
        rtsp_main,
        rtsp_sub,
        port: Mutex::new(0),
        calls: Mutex::new(Vec::new()),
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let port = listener.local_addr().unwrap().port();
    *fake.port.lock().unwrap() = port;
    let app = Router::new()
        .route("/onvif/device_service", post(device))
        .route("/onvif/media", post(device))
        .with_state(fake.clone());
    tokio::spawn(async move { axum::serve(listener, app).await.ok() });
    (port, fake)
}

#[tokio::test]
async fn add_by_address_asks_the_camera_what_it_streams_and_adds_it_off() {
    if !have_tools() {
        return;
    }
    let now = now_unix();
    let dir = TempDir::new().expect("tempdir");
    let knight = seed_founder(dir.path(), "knight", now);
    let synth = Synth::spawn("rtsp", None);
    let (onvif_port, fake) = spawn_fake(
        "admin",
        "onvifpw99",
        synth.rtsp("still"),
        synth.rtsp("testsrc"),
    )
    .await;
    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let base = core.url.clone();
    let address = format!("127.0.0.1:{onvif_port}");

    // A wrong password is a spoken refusal, and nothing is saved.
    let (status, wrong) = call(
        &client,
        &base,
        "POST",
        "/api/v1/sentry/cameras",
        Some(&knight),
        Some(json!({"name": "Hall", "address": address, "username": "admin", "password": "nope"})),
    )
    .await;
    assert_eq!(status, 422, "{wrong}");
    assert!(wrong.to_string().contains("name and password"), "{wrong}");
    let (_, list) = call(
        &client,
        &base,
        "GET",
        "/api/v1/sentry/cameras",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(list["cameras"].as_array().unwrap().len(), 0);

    // Test-and-snapshot: the member SEES the camera before saving it.
    let (status, tested) = call(
        &client,
        &base,
        "POST",
        "/api/v1/sentry/cameras/test",
        Some(&knight),
        Some(json!({"address": address, "username": "admin", "password": "onvifpw99"})),
    )
    .await;
    assert_eq!(status, 200, "{tested}");
    assert_eq!(tested["via"], "onvif");
    assert_eq!(tested["ptz"], true);
    assert_eq!(tested["rtsp_url"], synth.rtsp("still"));
    let jpeg = base64::engine::general_purpose::STANDARD
        .decode(tested["snapshot_jpeg_base64"].as_str().expect("snapshot"))
        .expect("base64");
    assert_eq!(&jpeg[..2], &[0xFF, 0xD8], "a real JPEG came back");
    assert!(!tested.to_string().contains("onvifpw99"));
    let (_, list) = call(
        &client,
        &base,
        "GET",
        "/api/v1/sentry/cameras",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(
        list["cameras"].as_array().unwrap().len(),
        0,
        "a test saves nothing"
    );
    assert!(
        pids_with(&format!("127.0.0.1:{}/still", synth.port)).is_empty(),
        "a test starts no watching"
    );

    // The add: main = largest profile, sub = smallest; it ends OFF.
    let (status, added) = call(&client, &base, "POST", "/api/v1/sentry/cameras", Some(&knight),
        Some(json!({"name": "Hall", "address": address, "username": "admin", "password": "onvifpw99"}))).await;
    assert_eq!(status, 200, "{added}");
    let camera = &added["camera"];
    assert_eq!(camera["rtsp_url"], synth.rtsp("still"));
    assert_eq!(camera["sub_url"], synth.rtsp("testsrc"));
    assert_eq!(camera["watching"], false);
    assert_eq!(camera["state"], "off");
    assert_eq!(camera["has_password"], true);
    assert!(!added.to_string().contains("onvifpw99"));
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    assert!(
        pids_with(&format!("127.0.0.1:{}", synth.port)).is_empty(),
        "adding never starts ingest"
    );
    let calls = fake.calls.lock().unwrap().clone();
    assert!(
        calls.contains(&"caps".to_string())
            && calls.contains(&"uri:main".to_string())
            && calls.contains(&"uri:sub".to_string()),
        "{calls:?}"
    );
    core.stop().await;
}

#[tokio::test]
async fn no_onvif_falls_back_to_the_cinnado_guess_and_public_addresses_are_refused() {
    let now = now_unix();
    let dir = TempDir::new().expect("tempdir");
    let knight = seed_founder(dir.path(), "knight", now);
    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let base = core.url.clone();

    // Nothing answers ONVIF on 127.0.0.1:9 -> the /ch0 + /ch1 guess.
    let (status, added) = call(
        &client,
        &base,
        "POST",
        "/api/v1/sentry/cameras",
        Some(&knight),
        Some(json!({"name": "Guess", "address": "127.0.0.1:9"})),
    )
    .await;
    assert_eq!(status, 200, "{added}");
    assert_eq!(added["camera"]["rtsp_url"], "rtsp://127.0.0.1:554/ch0");
    assert_eq!(added["camera"]["sub_url"], "rtsp://127.0.0.1:554/ch1");
    assert_eq!(added["camera"]["watching"], false);

    // A camera is on your own network: the internet is refused, in words,
    // for every road that takes an address.
    for body in [
        json!({"name": "Cloud", "address": "8.8.8.8"}),
        json!({"name": "Cloud", "rtsp_url": "rtsp://93.184.216.34/live"}),
        json!({"name": "Cloud", "rtsp_url": "rtsp://127.0.0.1/ch0", "sub_url": "rtsp://8.8.4.4/x"}),
    ] {
        let (status, refused) = call(
            &client,
            &base,
            "POST",
            "/api/v1/sentry/cameras",
            Some(&knight),
            Some(body),
        )
        .await;
        assert_eq!(status, 422, "{refused}");
        assert!(refused.to_string().contains("own network"), "{refused}");
    }
    let (status, refused) = call(
        &client,
        &base,
        "POST",
        "/api/v1/sentry/cameras/test",
        Some(&knight),
        Some(json!({"address": "1.1.1.1"})),
    )
    .await;
    assert_eq!(status, 422);
    assert!(refused.to_string().contains("own network"));

    // Discover answers (found list, or a spoken failure where this machine
    // has no multicast route) and never adds or starts anything.
    let (status, found) = call(
        &client,
        &base,
        "POST",
        "/api/v1/sentry/discover",
        Some(&knight),
        Some(json!({"listen_ms": 300})),
    )
    .await;
    assert!(status == 200 || status == 503, "{status} {found}");
    if status == 200 {
        assert!(found["found"].is_array());
    }
    let (status, _) = call(
        &client,
        &base,
        "POST",
        "/api/v1/sentry/discover",
        None,
        Some(json!({})),
    )
    .await;
    assert_eq!(status, 401);
    let (_, list) = call(
        &client,
        &base,
        "GET",
        "/api/v1/sentry/cameras",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(
        list["cameras"].as_array().unwrap().len(),
        1,
        "only the guess was added"
    );
    core.stop().await;
}
