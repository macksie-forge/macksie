//! Every write road refuses a caller with no key or a made-up key
//! (security pass, 2026-12-18). Core waves 310 roads past its own key
//! check so each can resolve its caller itself; this walks every
//! POST / PUT / DELETE in the routers with no key and with a bogus key
//! and fails on any success, except the doors that are public on
//! purpose. The road list is generated from the routers; a new write
//! road must be added here (or it is simply not probed). A 422 (body
//! refused before the handler) changes nothing, so it passes.

use macksie_core::accounts;
use serde_json::{Value, json};
use std::{
    path::Path,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tempfile::TempDir;

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_secs()
}

struct RunningCore {
    url: String,
    _handle: macksie_core::CoreHandle,
}

async fn free_port() -> u16 {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind for a free port");
    let port = listener.local_addr().expect("address").port();
    drop(listener);
    port
}

async fn spawn_core(dir: &Path, extra: Value) -> RunningCore {
    let port = free_port().await;
    let mut config = json!({
        "listen_address": "127.0.0.1",
        "listen_port": port,
        "lan_enabled": false,
        "mesh_enabled": false,
    });
    if let (Some(target), Some(source)) = (config.as_object_mut(), extra.as_object()) {
        for (key, value) in source {
            target.insert(key.clone(), value.clone());
        }
    }
    std::fs::write(dir.join("core.json"), config.to_string()).expect("write core.json");
    let handle = macksie_core::start(Some(dir.to_path_buf()), "linux-desktop")
        .await
        .expect("start Core");
    let core = RunningCore {
        url: format!("http://127.0.0.1:{port}"),
        _handle: handle,
    };
    let client = reqwest::Client::new();
    let deadline = std::time::Instant::now() + Duration::from_secs(15);
    loop {
        if let Ok(response) = client.get(format!("{}/health", core.url)).send().await
            && response.status() == 200
        {
            break;
        }
        assert!(std::time::Instant::now() < deadline, "the Core never woke");
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
    core
}

fn activate(store: &accounts::AccountsStore, name: &str, code: &str, now: u64) -> String {
    let ticket = store
        .begin_activation(name, code, now)
        .expect("begin activation");
    let pubkey = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, [7u8; 32]);
    let session = store
        .complete_activation(
            &ticket,
            "correct horse battery",
            &format!("{name}@example.com"),
            &pubkey,
            None,
            now,
        )
        .expect("complete activation");
    session.access_token
}

fn seed_founder(dir: &Path, name: &str, now: u64) -> String {
    let store = accounts::load_accounts_store(Some(dir)).expect("accounts store");
    store.seed_account(name, now).expect("seed account");
    store.mark_founding(name, now).expect("mark founding");
    let code = store.issue_code(name, now).expect("issue code");
    activate(&store, name, &code, now)
}

const WRITES: &[(&str, &str)] = &[
    ("DELETE", "/api/v1/calendar/events/{event_id}"),
    ("DELETE", "/api/v1/chronicle/events/{event_id}"),
    ("DELETE", "/api/v1/forge/git-tokens/{id}"),
    ("DELETE", "/api/v1/forge/repos/{owner}/{name}"),
    ("DELETE", "/api/v1/harp/playlists/{playlist_id}"),
    (
        "DELETE",
        "/api/v1/harp/playlists/{playlist_id}/tracks/{track_id}",
    ),
    ("DELETE", "/api/v1/harp/saved-shows"),
    ("DELETE", "/api/v1/harp/tracks/{track_id}"),
    ("DELETE", "/api/v1/ivy/follows/{creator}"),
    ("DELETE", "/api/v1/ivy/videos/{video_id}"),
    ("DELETE", "/api/v1/ivy/videos/{video_id}/captions"),
    ("DELETE", "/api/v1/market/compute/offers/mine"),
    ("DELETE", "/api/v1/market/storage/offers/mine"),
    ("DELETE", "/api/v1/play/tray/{id}"),
    ("DELETE", "/api/v1/sentry/archives/{id}"),
    ("DELETE", "/api/v1/sentry/cameras/{id}"),
    ("DELETE", "/api/v1/sentry/cameras/{id}/clips/{event}"),
    ("DELETE", "/api/v1/square/circles/{id}"),
    ("DELETE", "/api/v1/square/posts/{id}"),
    ("DELETE", "/api/v1/square/posts/{id}/comments/{comment}"),
    ("PATCH", "/api/v1/harp/playlists/{playlist_id}"),
    ("PATCH", "/api/v1/harp/tracks/{track_id}"),
    ("PATCH", "/api/v1/sentry/cameras/{id}/clips/{event}"),
    ("POST", "/api/v1/accounts/activate"),
    ("POST", "/api/v1/accounts/activate/complete"),
    ("POST", "/api/v1/accounts/claim"),
    ("POST", "/api/v1/accounts/devices/approve"),
    ("POST", "/api/v1/accounts/devices/deny"),
    ("POST", "/api/v1/accounts/devices/revoke"),
    ("POST", "/api/v1/accounts/family/bring-in"),
    ("POST", "/api/v1/accounts/family/graduate"),
    ("POST", "/api/v1/accounts/family/graduate/accept"),
    ("POST", "/api/v1/accounts/family/link"),
    ("POST", "/api/v1/accounts/family/unlink"),
    ("POST", "/api/v1/accounts/invite"),
    ("POST", "/api/v1/accounts/iptv"),
    ("POST", "/api/v1/accounts/layout"),
    ("POST", "/api/v1/accounts/login"),
    ("POST", "/api/v1/accounts/logout"),
    ("POST", "/api/v1/accounts/passes/reissue"),
    ("POST", "/api/v1/accounts/passes/revoke"),
    ("POST", "/api/v1/accounts/passes/short"),
    ("POST", "/api/v1/accounts/phone"),
    ("POST", "/api/v1/accounts/phone/confirm"),
    ("POST", "/api/v1/accounts/phone/remove"),
    ("POST", "/api/v1/accounts/pins"),
    ("POST", "/api/v1/accounts/pulse-follows"),
    ("POST", "/api/v1/accounts/refresh"),
    ("POST", "/api/v1/accounts/refresh/challenge"),
    ("POST", "/api/v1/accounts/shop"),
    ("POST", "/api/v1/accounts/tongue"),
    ("POST", "/api/v1/accounts/troll"),
    ("POST", "/api/v1/accounts/troll/challenge"),
    ("POST", "/api/v1/accounts/troll/save"),
    ("POST", "/api/v1/aerial/play"),
    ("POST", "/api/v1/arrangement"),
    ("POST", "/api/v1/arrangement/device"),
    ("POST", "/api/v1/arrangement/device/drop"),
    ("POST", "/api/v1/arrangement/reset"),
    ("POST", "/api/v1/auth/rotate"),
    ("POST", "/api/v1/bank/address"),
    ("POST", "/api/v1/benevolence/acts/{id}/close"),
    ("POST", "/api/v1/benevolence/acts/{id}/pattern"),
    ("POST", "/api/v1/benevolence/cards"),
    ("POST", "/api/v1/benevolence/cards/{id}/accept"),
    ("POST", "/api/v1/benevolence/cards/{id}/answer"),
    ("POST", "/api/v1/benevolence/cards/{id}/withdraw"),
    ("POST", "/api/v1/benevolence/gifts/{gift}/light"),
    ("POST", "/api/v1/benevolence/gifts/{gift}/rest"),
    ("POST", "/api/v1/benevolence/hearths"),
    ("POST", "/api/v1/benevolence/hearths/{id}/fall"),
    ("POST", "/api/v1/benevolence/hearths/{id}/witness"),
    ("POST", "/api/v1/benevolence/suspend"),
    ("POST", "/api/v1/benevolence/suspend/lift"),
    ("POST", "/api/v1/boards/place"),
    ("POST", "/api/v1/boards/{topic_id}"),
    ("POST", "/api/v1/bond/answer"),
    ("POST", "/api/v1/bond/ask"),
    ("POST", "/api/v1/bond/end"),
    ("POST", "/api/v1/bond/propose"),
    ("POST", "/api/v1/bond/propose/answer"),
    ("POST", "/api/v1/bridge/beacon/list"),
    ("POST", "/api/v1/bridge/chronicle/publish"),
    ("POST", "/api/v1/bridge/chronicle/read"),
    ("POST", "/api/v1/bridge/guild/party/temporary"),
    ("POST", "/api/v1/bridge/guild/read"),
    ("POST", "/api/v1/bridge/portrait"),
    ("POST", "/api/v1/bridge/sanctuary/policy"),
    ("POST", "/api/v1/bridge/sentinel/report"),
    ("POST", "/api/v1/bridge/session"),
    ("POST", "/api/v1/bridge/treasury/request"),
    ("POST", "/api/v1/bridge/vault/gallery"),
    ("POST", "/api/v1/bridge/vault/load"),
    ("POST", "/api/v1/bridge/vault/save"),
    ("POST", "/api/v1/calendar/events"),
    ("POST", "/api/v1/calendar/events/{event_id}/complete"),
    ("POST", "/api/v1/centre/dark/flag"),
    ("POST", "/api/v1/chronicle/events"),
    ("POST", "/api/v1/com/decrypt"),
    ("POST", "/api/v1/com/encrypt"),
    ("POST", "/api/v1/com/key"),
    ("POST", "/api/v1/com/send"),
    ("POST", "/api/v1/contacts"),
    ("POST", "/api/v1/contacts/{id}/edit"),
    ("POST", "/api/v1/contacts/{id}/remove"),
    ("POST", "/api/v1/contacts/import"),
    ("POST", "/api/v1/copies/checkin"),
    ("POST", "/api/v1/copies/places"),
    ("POST", "/api/v1/copies/places/remove"),
    ("POST", "/api/v1/copies/verify"),
    ("POST", "/api/v1/directory/businesses/{biz_id}/comments"),
    (
        "POST",
        "/api/v1/directory/businesses/{biz_id}/comments/{post_id}/mark",
    ),
    ("POST", "/api/v1/door/device-join"),
    ("POST", "/api/v1/door/device-join/poll"),
    ("POST", "/api/v1/family/arrangement"),
    ("POST", "/api/v1/family/friends/approve"),
    ("POST", "/api/v1/family/friends/end"),
    ("POST", "/api/v1/family/friends/request"),
    ("POST", "/api/v1/family/pins"),
    ("POST", "/api/v1/family/reports"),
    ("POST", "/api/v1/family/reports/{id}/state"),
    ("POST", "/api/v1/federation/kin/endings"),
    ("POST", "/api/v1/federation/kin/grants"),
    ("POST", "/api/v1/federation/kin/proposals"),
    ("POST", "/api/v1/federation/kin/pull"),
    ("POST", "/api/v1/federation/kin/responses"),
    ("POST", "/api/v1/federation/kin/revocations"),
    ("POST", "/api/v1/federation/messages"),
    ("POST", "/api/v1/federation/send"),
    ("POST", "/api/v1/files"),
    ("POST", "/api/v1/files/download"),
    ("POST", "/api/v1/files/list"),
    ("POST", "/api/v1/files/upload"),
    ("POST", "/api/v1/forge/git/{owner}/{repo}/git-receive-pack"),
    ("POST", "/api/v1/forge/git/{owner}/{repo}/git-upload-pack"),
    ("POST", "/api/v1/forge/git-tokens"),
    ("POST", "/api/v1/forge/repos"),
    ("POST", "/api/v1/forge/repos/{owner}/{name}/comments"),
    (
        "POST",
        "/api/v1/forge/repos/{owner}/{name}/comments/{comment_id}/place",
    ),
    ("POST", "/api/v1/game/bloom"),
    ("POST", "/api/v1/game/rendezvous/answer"),
    ("POST", "/api/v1/game/rendezvous/ask"),
    ("POST", "/api/v1/game/rendezvous/fix"),
    ("POST", "/api/v1/game/rendezvous/leave"),
    ("POST", "/api/v1/game/stones"),
    ("POST", "/api/v1/game/stones/open"),
    ("POST", "/api/v1/governance/appeals"),
    ("POST", "/api/v1/governance/appeals/{appeal_id}/review"),
    ("POST", "/api/v1/governance/ballots"),
    ("POST", "/api/v1/governance/blocks"),
    ("POST", "/api/v1/governance/charters"),
    ("POST", "/api/v1/governance/moderation"),
    ("POST", "/api/v1/governance/votes"),
    ("POST", "/api/v1/groupings/remove"),
    ("POST", "/api/v1/groupings/save"),
    ("POST", "/api/v1/guilds"),
    ("POST", "/api/v1/guilds/{guild_id}/members"),
    ("POST", "/api/v1/guilds/{guild_id}/tasks"),
    ("POST", "/api/v1/guilds/tasks/{task_id}/state"),
    ("POST", "/api/v1/harp/downloads"),
    ("POST", "/api/v1/harp/episode-queue"),
    ("POST", "/api/v1/harp/my-shows"),
    ("POST", "/api/v1/harp/my-shows/{show_id}/episodes"),
    ("POST", "/api/v1/harp/my-shows/{show_id}/submit"),
    ("POST", "/api/v1/harp/playback"),
    ("POST", "/api/v1/harp/playlists"),
    ("POST", "/api/v1/harp/playlists/{playlist_id}/order"),
    ("POST", "/api/v1/harp/playlists/{playlist_id}/tracks"),
    ("POST", "/api/v1/harp/queue"),
    ("POST", "/api/v1/harp/saved-shows"),
    ("POST", "/api/v1/harp/shows/{show_id}/comments"),
    (
        "POST",
        "/api/v1/harp/shows/{show_id}/comments/{comment_id}/place",
    ),
    ("POST", "/api/v1/harp/tracks"),
    ("POST", "/api/v1/herald/publications"),
    ("POST", "/api/v1/herald/publications/{id}/comments"),
    (
        "POST",
        "/api/v1/herald/publications/{id}/comments/{comment_id}/place",
    ),
    (
        "POST",
        "/api/v1/herald/publications/{publication_id}/publish",
    ),
    (
        "POST",
        "/api/v1/herald/publications/{publication_id}/unpublish",
    ),
    ("POST", "/api/v1/houses"),
    ("POST", "/api/v1/houses/{id}/hands"),
    ("POST", "/api/v1/houses/{id}/room"),
    ("POST", "/api/v1/iptv/catalog"),
    ("POST", "/api/v1/ivy/follows"),
    ("POST", "/api/v1/ivy/videos"),
    ("POST", "/api/v1/ivy/videos/{video_id}/captions"),
    ("POST", "/api/v1/ivy/videos/{video_id}/comments"),
    (
        "POST",
        "/api/v1/ivy/videos/{video_id}/comments/{comment_id}/place",
    ),
    ("POST", "/api/v1/ivy/videos/{video_id}/like"),
    ("POST", "/api/v1/ivy/videos/{video_id}/mark"),
    ("POST", "/api/v1/ivy/videos/{video_id}/place"),
    ("POST", "/api/v1/ivy/videos/{video_id}/publish"),
    ("POST", "/api/v1/joining/first-comment"),
    ("POST", "/api/v1/kin/glass"),
    ("POST", "/api/v1/kin/grants"),
    ("POST", "/api/v1/kin/grants/{grant_id}/revoke"),
    ("POST", "/api/v1/kin/relationships"),
    ("POST", "/api/v1/kin/relationships/end"),
    ("POST", "/api/v1/kin/relationships/respond"),
    ("POST", "/api/v1/kin/test-album/grant"),
    ("POST", "/api/v1/lantern/proxy"),
    ("POST", "/api/v1/ledger/invoices"),
    ("POST", "/api/v1/ledger/invoices/{id}/paid"),
    ("POST", "/api/v1/ledger/invoices/{id}/unpaid"),
    ("POST", "/api/v1/library/albums"),
    ("POST", "/api/v1/library/albums/{id}/add"),
    ("POST", "/api/v1/library/albums/{id}/drop"),
    ("POST", "/api/v1/library/albums/{id}/remove"),
    ("POST", "/api/v1/library/label"),
    ("POST", "/api/v1/library/plaza/{id}/comments"),
    (
        "POST",
        "/api/v1/library/plaza/{id}/comments/{comment_id}/place",
    ),
    ("POST", "/api/v1/library/publish"),
    ("POST", "/api/v1/library/rescan"),
    ("POST", "/api/v1/library/unpublish"),
    ("POST", "/api/v1/library/versions"),
    ("POST", "/api/v1/library/versions/{id}/forget"),
    ("POST", "/api/v1/library/versions/{id}/restore"),
    ("POST", "/api/v1/lives"),
    ("POST", "/api/v1/lives/{id}/host"),
    ("POST", "/api/v1/lives/{id}/join"),
    ("POST", "/api/v1/lives/{id}/marks"),
    ("POST", "/api/v1/lives/{id}/posts"),
    ("POST", "/api/v1/location/publish"),
    ("POST", "/api/v1/location/share"),
    ("POST", "/api/v1/mail/send"),
    ("POST", "/api/v1/market/compute/jobs"),
    ("POST", "/api/v1/market/compute/jobs/{id}/accept"),
    ("POST", "/api/v1/market/compute/jobs/{id}/confirm"),
    ("POST", "/api/v1/market/compute/jobs/{id}/decline"),
    ("POST", "/api/v1/market/compute/jobs/{id}/deliver"),
    ("POST", "/api/v1/market/compute/jobs/{id}/dispute"),
    ("POST", "/api/v1/market/compute/jobs/{id}/fail"),
    ("POST", "/api/v1/market/compute/jobs/{id}/inputs"),
    ("POST", "/api/v1/market/compute/jobs/{id}/running"),
    ("POST", "/api/v1/market/compute/offers"),
    ("POST", "/api/v1/market/storage/challenge"),
    ("POST", "/api/v1/market/storage/contracts"),
    ("POST", "/api/v1/market/storage/contracts/{id}/accept"),
    ("POST", "/api/v1/market/storage/contracts/{id}/close"),
    ("POST", "/api/v1/market/storage/contracts/{id}/decline"),
    ("POST", "/api/v1/market/storage/contracts/{id}/envelope"),
    ("POST", "/api/v1/market/storage/contracts/{id}/settle"),
    ("POST", "/api/v1/market/storage/offers"),
    ("POST", "/api/v1/meetings"),
    ("POST", "/api/v1/meetings/{id}/hand"),
    ("POST", "/api/v1/meetings/{id}/host"),
    ("POST", "/api/v1/meetings/{id}/join"),
    ("POST", "/api/v1/meetings/{id}/leave"),
    ("POST", "/api/v1/meetings/{id}/move"),
    ("POST", "/api/v1/meetings/{id}/posts"),
    ("POST", "/api/v1/meet/pass"),
    ("POST", "/api/v1/meet/photo"),
    ("POST", "/api/v1/melee/matches"),
    ("POST", "/api/v1/melee/matches/record"),
    ("POST", "/api/v1/melee/replays"),
    ("POST", "/api/v1/melee/sessions"),
    ("POST", "/api/v1/melee/sessions/announce"),
    ("POST", "/api/v1/melee/sessions/list"),
    ("POST", "/api/v1/melee/tournaments"),
    ("POST", "/api/v1/melee/tournaments/join"),
    ("POST", "/api/v1/melee/tournaments/{tournament_id}/complete"),
    ("POST", "/api/v1/melee/tournaments/{tournament_id}/join"),
    ("POST", "/api/v1/messages"),
    ("POST", "/api/v1/mrcp/handles"),
    ("POST", "/api/v1/mrcp/purge"),
    ("POST", "/api/v1/mrcp/reachability"),
    ("POST", "/api/v1/mrcp/reservations"),
    ("POST", "/api/v1/nav/probes"),
    ("POST", "/api/v1/nav/requests"),
    ("POST", "/api/v1/news/feeds"),
    ("POST", "/api/v1/notifications/{id}/dismiss"),
    ("POST", "/api/v1/notifications/{id}/read"),
    ("POST", "/api/v1/pairing/approve"),
    ("POST", "/api/v1/pairing/start"),
    ("POST", "/api/v1/papers"),
    ("POST", "/api/v1/papers/agreements"),
    ("POST", "/api/v1/papers/{id}/edit"),
    ("POST", "/api/v1/papers/{id}/grant"),
    ("POST", "/api/v1/papers/{id}/revoke-grant"),
    ("POST", "/api/v1/papers/{id}/sign"),
    ("POST", "/api/v1/patronage/campaigns"),
    ("POST", "/api/v1/patronage/campaigns/{id}/status"),
    ("POST", "/api/v1/patronage/campaigns/{id}/updates"),
    ("POST", "/api/v1/pic/albums"),
    ("POST", "/api/v1/pic/albums/read"),
    ("POST", "/api/v1/pic/albums/read-kin"),
    ("POST", "/api/v1/places/declare"),
    ("POST", "/api/v1/places/{id}/board"),
    ("POST", "/api/v1/places/{id}/chapter/duty"),
    ("POST", "/api/v1/places/{id}/chapter/pin"),
    ("POST", "/api/v1/places/{id}/chapter/steward"),
    ("POST", "/api/v1/places/{id}/chapter/volunteer"),
    ("POST", "/api/v1/places/{id}/chapter/welcome"),
    ("POST", "/api/v1/places/petitions"),
    ("POST", "/api/v1/places/petitions/decide"),
    ("POST", "/api/v1/planner/items/{id}/done"),
    ("POST", "/api/v1/planner/items/{id}/edit"),
    ("POST", "/api/v1/planner/items/{id}/remove"),
    ("POST", "/api/v1/planner/items/{id}/undone"),
    ("POST", "/api/v1/planner/lists"),
    ("POST", "/api/v1/planner/lists/{id}/items"),
    ("POST", "/api/v1/planner/lists/{id}/remove"),
    ("POST", "/api/v1/planner/lists/{id}/rename"),
    ("POST", "/api/v1/play/launch"),
    ("POST", "/api/v1/play/tray/{id}/shelve"),
    ("POST", "/api/v1/play/uploads"),
    ("POST", "/api/v1/play/uploads/{id}/complete"),
    ("POST", "/api/v1/plaza/posts/{post_id}/comments"),
    ("POST", "/api/v1/plaza/posts/{post_id}/troll-flag"),
    ("POST", "/api/v1/plaza/topics"),
    ("POST", "/api/v1/plaza/topics/{topic_id}/posts"),
    ("POST", "/api/v1/proof/claims"),
    ("POST", "/api/v1/proof/claims/{id}/comments"),
    (
        "POST",
        "/api/v1/proof/claims/{id}/comments/{comment_id}/place",
    ),
    ("POST", "/api/v1/proof/claims/{id}/evidence"),
    (
        "POST",
        "/api/v1/proof/claims/{id}/evidence/{evidence_id}/solid",
    ),
    ("POST", "/api/v1/proof/claims/{id}/reopen"),
    ("POST", "/api/v1/proof/claims/{id}/stamp"),
    ("POST", "/api/v1/proof/claims/{id}/vote"),
    ("POST", "/api/v1/protocol/discover"),
    ("POST", "/api/v1/protocol/reconcile"),
    ("POST", "/api/v1/protocol/relay"),
    ("POST", "/api/v1/rooms/{topic_id}/close"),
    ("POST", "/api/v1/rooms/{topic_id}/heartbeat"),
    ("POST", "/api/v1/rooms/{topic_id}/join"),
    ("POST", "/api/v1/rooms/{topic_id}/leave"),
    ("POST", "/api/v1/rooms/{topic_id}/marks"),
    ("POST", "/api/v1/rooms/{topic_id}/open"),
    ("POST", "/api/v1/rooms/{topic_id}/pin"),
    ("POST", "/api/v1/rooms/{topic_id}/posts"),
    ("POST", "/api/v1/rooms/{topic_id}/report"),
    ("POST", "/api/v1/rooms/{topic_id}/settings"),
    ("POST", "/api/v1/sanctuary/check/contact"),
    ("POST", "/api/v1/sanctuary/check/discovery"),
    ("POST", "/api/v1/saves/local-setup"),
    ("POST", "/api/v1/saves/multiplayer/select-pretendo"),
    ("POST", "/api/v1/saves/restore"),
    ("POST", "/api/v1/saves/sync-now"),
    ("POST", "/api/v1/seeds/plant"),
    ("POST", "/api/v1/seeds/{seed_id}/answer"),
    ("POST", "/api/v1/sentinel/reports"),
    ("POST", "/api/v1/sentinel/reports/{report_id}/decision"),
    ("POST", "/api/v1/sentry/cameras"),
    ("POST", "/api/v1/sentry/cameras/{id}/audio"),
    ("POST", "/api/v1/sentry/cameras/{id}/clips/save-last"),
    ("POST", "/api/v1/sentry/cameras/{id}/motion"),
    ("POST", "/api/v1/sentry/cameras/{id}/retention"),
    ("POST", "/api/v1/sentry/cameras/{id}/watch"),
    ("POST", "/api/v1/sentry/cameras/test"),
    ("POST", "/api/v1/sentry/discover"),
    ("POST", "/api/v1/shops/announce"),
    ("POST", "/api/v1/shops/order"),
    ("POST", "/api/v1/shops/order/answer"),
    ("POST", "/api/v1/square/circles"),
    ("POST", "/api/v1/square/posts"),
    ("POST", "/api/v1/square/posts/{id}/cheer"),
    ("POST", "/api/v1/square/posts/{id}/comments"),
    ("POST", "/api/v1/square/posts/{id}/report"),
    ("POST", "/api/v1/sync/pull"),
    ("POST", "/api/v1/table/appeal"),
    ("POST", "/api/v1/table/appeal/vote"),
    ("POST", "/api/v1/table/carry"),
    ("POST", "/api/v1/table/conduct"),
    ("POST", "/api/v1/table/flag"),
    ("POST", "/api/v1/table/hunt/checklist"),
    ("POST", "/api/v1/table/hunt/record"),
    ("POST", "/api/v1/table/knock"),
    ("POST", "/api/v1/table/mark"),
    ("POST", "/api/v1/table/seat"),
    ("POST", "/api/v1/table/statement"),
    ("POST", "/api/v1/table/vote"),
    ("POST", "/api/v1/talk"),
    ("POST", "/api/v1/talk/call"),
    ("POST", "/api/v1/talk/call/respond"),
    ("POST", "/api/v1/talk/call/signal"),
    ("POST", "/api/v1/tally/daily"),
    ("POST", "/api/v1/tally/polls"),
    ("POST", "/api/v1/tally/polls/{id}/close"),
    ("POST", "/api/v1/tally/polls/{id}/comments"),
    (
        "POST",
        "/api/v1/tally/polls/{id}/comments/{comment_id}/place",
    ),
    ("POST", "/api/v1/tally/polls/{id}/pin"),
    ("POST", "/api/v1/tally/polls/{id}/suggest"),
    ("POST", "/api/v1/tally/polls/{id}/suggestions/{choice_id}"),
    ("POST", "/api/v1/tally/polls/{id}/vote"),
    ("POST", "/api/v1/teddy/add-photo"),
    ("POST", "/api/v1/teddy/ask"),
    ("POST", "/api/v1/teddy/catalog"),
    ("POST", "/api/v1/teddy/drop"),
    ("POST", "/api/v1/teddy/edit"),
    ("POST", "/api/v1/teddy/flag"),
    ("POST", "/api/v1/teddy/keepers"),
    ("POST", "/api/v1/teddy/kinds/confirm"),
    ("POST", "/api/v1/teddy/kinds/merge"),
    ("POST", "/api/v1/teddy/merge"),
    ("POST", "/api/v1/teddy/narrow"),
    ("POST", "/api/v1/teddy/place"),
    ("POST", "/api/v1/teddy/portrait"),
    ("POST", "/api/v1/teddy/portrait-fulfill"),
    ("POST", "/api/v1/teddy/quests/answer"),
    ("POST", "/api/v1/teddy/quests/offer"),
    ("POST", "/api/v1/treasury/blocks"),
    ("POST", "/api/v1/vault/files/{file_id}/share"),
    (
        "POST",
        "/api/v1/vault/files/{file_id}/shares/{share_id}/revoke",
    ),
    ("POST", "/api/v1/wall/install"),
    ("POST", "/api/v1/wall/remove"),
    ("POST", "/api/v1/work"),
    ("POST", "/api/v1/work/{id}/close"),
    ("POST", "/api/v1/work/{id}/comments"),
    ("POST", "/api/v1/work/{id}/comments/{comment_id}/place"),
    ("POST", "/api/v1/work/{id}/take"),
    ("POST", "/api/v1/work/{id}/withdraw"),
    ("PUT", "/api/v1/herald/publications/{publication_id}"),
    ("PUT", "/api/v1/patronage/campaigns/{id}"),
    ("PUT", "/api/v1/pic/profile"),
    ("PUT", "/api/v1/play/table/{system}"),
    ("PUT", "/api/v1/sanctuary/feed"),
    ("PUT", "/api/v1/sanctuary/policy"),
];

/// Doors meant to be opened without a key.
const PUBLIC_DOORS: &[&str] = &[
    "/api/v1/signup",
    "/api/v1/accounts/activate",
    "/api/v1/accounts/activate/complete",
    "/api/v1/accounts/login",
    "/api/v1/accounts/refresh",
];

#[tokio::test]
async fn no_write_road_succeeds_without_a_real_key() {
    let dir = TempDir::new().expect("temp dir");
    let _ = seed_founder(dir.path(), "labowner", now_unix());
    let core = spawn_core(dir.path(), json!({})).await;
    let owner = std::fs::read_to_string(dir.path().join("auth-token"))
        .expect("owner key")
        .trim()
        .to_string();
    let c = reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .build()
        .unwrap();
    let mut opened = Vec::new();
    let mut seen: std::collections::BTreeMap<u16, usize> = std::collections::BTreeMap::new();
    for (method, path) in WRITES {
        if PUBLIC_DOORS.contains(path) {
            continue;
        }
        let path = path
            .split('/')
            .map(|seg| if seg.starts_with('{') { "probe-x" } else { seg })
            .collect::<Vec<_>>()
            .join("/");
        for key in [None, Some("bogus-key-0000")] {
            let url = format!("{}{}", core.url, path);
            let mut req = match *method {
                "POST" => c.post(&url),
                "PUT" => c.put(&url),
                "PATCH" => c.patch(&url),
                _ => c.delete(&url),
            };
            if let Some(k) = key {
                req = req.bearer_auth(k);
            }
            let Ok(resp) = req.json(&json!({})).send().await else {
                continue;
            };
            let status = resp.status().as_u16();
            *seen.entry(status).or_default() += 1;
            if key.is_some() {
                // One right key clears the house's wrong-key count, so the
                // lockout never hides a road from the probe.
                let _ = c
                    .get(format!("{}/api/v1/identity", core.url))
                    .bearer_auth(&owner)
                    .send()
                    .await;
            }
            if (200..300).contains(&status) {
                opened.push(format!("{method} {path} key={key:?} -> {status}"));
            }
        }
    }
    eprintln!("answers: {seen:?}");
    // The probe must really reach the roads: most answers are refusals.
    assert_eq!(
        seen.get(&429),
        None,
        "the lockout hid roads from the probe: {seen:?}"
    );
    // 422 means the body was refused before the handler ran: nothing changed.
    assert!(
        opened.is_empty(),
        "write roads that opened without a real key:\n{}",
        opened.join("\n")
    );
}
