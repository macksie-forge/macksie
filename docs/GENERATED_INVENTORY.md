# Generated Inventory
Generated on: Sat Aug  1 08:35:18 PM CDT 2026

## Route Inventory
| Method | Path | File:Line | Routers | Auth | Signed |
|--------|------|-----------|---------|------|--------|
27:        .route("/api/v1/pic/albums/{album_id}", get(get_album_local))
28:        .route("/api/v1/pic/albums/read", post(read_album_signed))
29:        .route("/api/v1/pic/albums/read-kin", post(read_album_from_kin))
30:        .route("/api/v1/pic/albums/test", get(get_test_album_local))
109:        .route("/api/v1/pic/albums/read", post(read_album_signed))
110:        .route("/api/v1/pic/albums/read-kin", post(read_album_from_kin))
49:        .route("/api/v1/plaza/topics", get(list_plaza_topics))
28:        .route("/api/v1/governance/votes", post(cast_vote))
33:        .route("/api/v1/governance/blocks", post(create_block_event))
42:        .route("/api/v1/governance/charters/{charter_id}", get(get_charter))
55:        .route("/api/v1/governance/appeals/{appeal_id}", get(get_appeal))
44:        .route("/api/v1/sanctuary/status", get(get_sanctuary_status))
45:        .route("/api/v1/sync/pull", post(post_sync_pull))
50:        .route("/api/v1/files/{file_id}/content", get(get_file_content))
51:        .route("/api/v1/files/list", post(list_files_signed))
52:        .route("/api/v1/files/upload", post(upload_file_signed))
53:        .route("/api/v1/files/download", post(download_file_signed))
59:        .route("/api/v1/sync/pull", post(post_sync_pull))
60:        .route("/api/v1/files/list", post(list_files_signed))
61:        .route("/api/v1/files/upload", post(upload_file_signed))
62:        .route("/api/v1/files/download", post(download_file_signed))
21:        .route("/api/v1/mesh/peers", get(get_mesh_peers))
26:        .route("/api/v1/protocol/discover", post(post_protocol_discover))
36:        .route("/api/v1/protocol/announce", get(get_protocol_announce))
37:        .route("/api/v1/protocol/reconcile", post(post_protocol_reconcile))
38:        .route("/api/v1/protocol/relay", post(post_protocol_relay))
39:        .route("/api/v1/protocol/info", get(get_protocol_info))
14:        .route("/api/v1/auth/rotate", post(rotate_token))
19:        .route("/api/v1/guilds", get(list_guilds).post(create_guild))
49:        .route("/api/v1/federation/kin/pull", post(post_federated_kin_pull))
50:        .route("/api/v1/kin/delivery-status", get(get_kin_delivery_status))
51:        .route("/api/v1/kin/glass", post(issue_kin_glass_receipt))
60:        .route("/api/v1/kin/revocations", get(list_kin_revocations))
69:        .route("/api/v1/kin/relationships/end", post(end_kin_relationship))
138:        .route("/api/v1/federation/kin/pull", post(post_federated_kin_pull))
31:        .route("/api/v1/harp/tracks", get(list_tracks).post(create_track))
32:        .route("/api/v1/harp/queue", get(get_queue).post(append_to_queue))
38:        .route("/", get(local_root))
39:        .route("/health", get(health))
40:        .route("/identity", get(get_identity))
41:        .route("/device", get(get_device))
42:        .route("/api/v1/health", get(health))
43:        .route("/api/v1/identity", get(get_identity))
44:        .route("/api/v1/device", get(get_device))
45:        .route("/api/v1/network", get(get_network))
46:        .route("/api/v1/notifications", get(list_notifications))
63:        .route("/api/v1/calendar/pending", get(list_calendar_pending))
64:        .route("/api/v1/calendar/bills", get(list_calendar_bills))
65:        .route("/iptv", get(iptv_root))
66:        .route("/api/v1/iptv/catalog", post(iptv_catalog))
76:        .route("/", get(lan_root))
77:        .route("/api/v1/health", get(health))
39:        .route("/api/v1/com/key", post(publish_key).get(list_keys))
40:        .route("/api/v1/com/key/{identity}", get(lookup_key))
41:        .route("/api/v1/com/encrypt", post(com_encrypt))
42:        .route("/api/v1/com/decrypt", post(com_decrypt))
43:        .route("/api/v1/com/send", post(com_send))
44:        .route("/api/v1/pairing/info", get(get_pairing_info))
45:        .route("/api/v1/pairing/start", post(start_pairing))
50:        .route("/api/v1/pairing/approve", post(approve_pairing))
51:        .route("/api/v1/trusted-devices", get(get_trusted_devices))
52:        .route("/api/v1/messages", get(get_messages).post(post_message))
53:        .route("/api/v1/federation/messages", post(post_federated_message))
54:        .route("/api/v1/federation/send", post(post_federation_send))
63:        .route("/api/v1/pairing/info", get(get_pairing_info))
68:        .route("/api/v1/pairing/approve", post(approve_pairing))
69:        .route("/api/v1/messages", post(post_message))
70:        .route("/api/v1/federation/messages", post(post_federated_message))
71:        .route("/api/v1/federation/send", post(post_federation_send))

## Capability Inventory
Capability count matches: 10

## Ward Readiness Matrix
| Ward | Status | Backend | Desktop Render | Integration Tests |
|------|--------|---------|----------------|--------------------|

## State-File Permission Inventory
| Path | Mode |
|------|------|

## Protocol/Schema Versions
| Version | Source |
|---------|--------|

## Test Count
Tests: N/A
OPMENT | No | No | No |
| Court (court) | IN DEVELOPMENT | No | No | No |
| Vault (vault) | IN DEVELOPMENT | No | No | No |
| Sanctuary (sanctuary) | IN DEVELOPMENT | Yes | No | No |
| Beacon (beacon) | IN DEVELOPMENT | No | No | No |
| Harp (harp) | IN DEVELOPMENT | Yes | No | No |
| Ivy (ivy) | COMING SOON | No | No | No |
| Treasury (treasury) | COMING SOON | No | No | No |
| Patronage (patronage) | COMING SOON | No | No | No |
| Faire (faire) | COMING SOON | No | No | No |
| Guild (guild) | IN DEVELOPMENT | Yes | No | No |
| Melee (melee) | IN DEVELOPMENT | Yes | No | No |
| Sentinel (sentinel) | IN DEVELOPMENT | No | No | No |
| Chronicle (chronicle) | IN DEVELOPMENT | No | No | No |
| Forge (forge) | INTEGRATION IN DEVELOPMENT | No | No | No |
pub(crate) fn write_private_file(path: &Path, contents: impl AsRef<[u8]>) -> AppResult<()> {
pub(crate) fn write_private_file_atomic(path: &Path, contents: impl AsRef<[u8]>) -> AppResult<()> {
        write_private_file(&file, b"private").expect("write private file");
        write_private_file(&file, b"old").expect("write old value");
        write_private_file_atomic(&file, b"new-complete-value").expect("atomic replace");
core/src/calendar.rs| 1 |   |
core/src/calendar.rs:    pub protocol_version: u8,
core/src/calendar.rs:    protocol_version: u8,
core/src/calendar.rs:            protocol_version: CALENDAR_PROTOCOL_VERSION,
core/src/calendar.rs:            protocol_version: self.protocol_version,
core/src/compute.rs| 1 |   |
core/src/compute.rs:    pub protocol_version: u8,
core/src/compute.rs:    protocol_version: u8,
core/src/compute.rs:            protocol_version: COMPUTE_PROTOCOL_VERSION,
core/src/compute.rs:        require_version_and_uuid(self.protocol_version, &self.offer_id, "offer")?;
core/src/compute.rs:            protocol_version: self.protocol_version,
core/src/compute.rs:    pub protocol_version: u8,
core/src/compute.rs:    protocol_version: u8,
core/src/compute.rs:            protocol_version: COMPUTE_PROTOCOL_VERSION,
core/src/compute.rs:        require_version_and_uuid(self.protocol_version, &self.job_id, "job")?;
core/src/compute.rs:            protocol_version: self.protocol_version,
core/src/compute.rs:    if version != COMPUTE_PROTOCOL_VERSION {
core/src/crypto.rs:    pub protocol_version: u8,
core/src/crypto.rs| 1 |   |
core/src/crypto.rs| 1 |   |
core/src/federation.rs:    protocol_version: u8,
core/src/federation.rs:    protocol_version: u8,
core/src/federation.rs| 1 |   |
core/src/federation.rs:    pub protocol_version: u8,
core/src/federation.rs:    protocol_version: u8,
core/src/federation.rs:            protocol_version: self.protocol_version,
core/src/federation.rs:    pub protocol_version: u8,
core/src/federation.rs:    protocol_version: u8,
core/src/federation.rs| 1 |   |
core/src/federation.rs:        let protocol_version = if tls_certificate_sha256.is_some() {
core/src/federation.rs:            protocol_version,
core/src/federation.rs:            protocol_version,
core/src/federation.rs| 1 |   |
core/src/federation.rs| 1 |   |
core/src/federation.rs| 1 |   |
core/src/federation.rs:        protocol_version: message.protocol_version,
core/src/federation.rs:    protocol_version: u8,
core/src/federation.rs:    protocol_version: u8,
core/src/federation.rs:    protocol_version: u8,
core/src/federation.rs:    protocol_version: u8,
core/src/federation.rs:    match (protocol_version, tls_certificate_sha256) {
core/src/federation.rs:            protocol_version,
core/src/federation.rs:            protocol_version,
core/src/federation.rs:            br#"{"protocol_version":1,"identity":"maxwell.macksie.com","requesting_device_id":"phone-main","requested_at_unix":1785583200}"#,
core/src/federation.rs| 1 |   |
core/src/federation.rs:            protocol_version: message.protocol_version,
core/src/federation.rs:            protocol_version: message.protocol_version,
core/src/federation.rs| 1 |   |
core/src/federation.rs:            protocol_version: request.protocol_version,
core/src/federation.rs| 1 |   |
core/src/federation.rs:            protocol_version: request.protocol_version,
core/src/files.rs:    pub protocol_version: u8,
core/src/files.rs:    protocol_version: u8,
core/src/files.rs| 1 |   |
core/src/files.rs:            protocol_version: self.protocol_version,
core/src/files.rs:    pub protocol_version: u8,
core/src/files.rs:    protocol_version: u8,
core/src/files.rs| 1 |   |
core/src/files.rs:            protocol_version: self.protocol_version,
core/src/files.rs:    pub protocol_version: u8,
core/src/files.rs:    protocol_version: u8,
core/src/files.rs| 1 |   |
core/src/files.rs:            protocol_version: self.protocol_version,
core/src/files.rs| 1 |   |
core/src/files.rs:            protocol_version: request.protocol_version,
core/src/files.rs| 1 |   |
core/src/files.rs:            protocol_version: request.protocol_version,
core/src/governance.rs:    protocol_version: u8,
core/src/governance.rs:    protocol_version: u8,
core/src/governance.rs:    protocol_version: u8,
core/src/governance.rs| 1 |   |
core/src/governance.rs| 1 |   |
core/src/governance.rs| 1 |   |
core/src/governance.rs| 1 |   |
core/src/message.rs:    pub protocol_version: u8,
core/src/message.rs:    pub protocol_version: u8,
core/src/message.rs:    protocol_version: u8,
core/src/message.rs| 1 |   |
core/src/message.rs:            protocol_version: request.protocol_version,
core/src/message.rs| 1 |   |
core/src/message.rs| 1 |   |
core/src/message.rs:        protocol_version: request.protocol_version,
core/src/message.rs| 1 |   |
core/src/message.rs| 1 |   |
core/src/pairing.rs:    pub protocol_version: u8,
core/src/pairing.rs:    protocol_version: u8,
core/src/pairing.rs| 1 |   |
core/src/pairing.rs| 1 |   |
core/src/pairing.rs| 1 |   |
core/src/pic.rs:    pub protocol_version: u8,
core/src/pic.rs:    pub protocol_version: u8,
core/src/pic.rs:    protocol_version: u8,
core/src/pic.rs:    protocol_version: u8,
core/src/pic.rs| 1 |   |
core/src/pic.rs:            protocol_version: self.protocol_version,
core/src/pic.rs| 1 |   |
core/src/pic.rs:            protocol_version: self.protocol_version,
core/src/pic.rs:        Grant, KIN_PROTOCOL_VERSION, RelationshipDecision, RelationshipProposal,
core/src/pic.rs:            protocol_version: KIN_PROTOCOL_VERSION,
core/src/pic.rs:            protocol_version: KIN_PROTOCOL_VERSION,
core/src/pic.rs:            protocol_version: KIN_PROTOCOL_VERSION,
core/src/pic.rs| 1 |   |
core/src/pic.rs:            protocol_version: request.protocol_version,
core/src/pic.rs| 1 |   |
core/src/pic.rs:            protocol_version: KIN_PROTOCOL_VERSION,
core/src/pic.rs:            protocol_version: KIN_PROTOCOL_VERSION,
core/src/pic.rs:            protocol_version: KIN_PROTOCOL_VERSION,
core/src/pic.rs| 1 |   |
core/src/pic.rs:            protocol_version: KIN_PROTOCOL_VERSION,
core/src/plaza.rs| 1 |   |
core/src/plaza.rs:    pub protocol_version: u8,
core/src/plaza.rs:    protocol_version: u8,
core/src/plaza.rs:            protocol_version: PLAZA_PROTOCOL_VERSION,
core/src/plaza.rs:            protocol_version: self.protocol_version,
core/src/plaza.rs:    pub protocol_version: u8,
core/src/plaza.rs:    protocol_version: u8,
core/src/plaza.rs:            protocol_version: PLAZA_PROTOCOL_VERSION,
core/src/plaza.rs:            protocol_version: self.protocol_version,
core/src/plaza.rs:    pub protocol_version: u8,
core/src/plaza.rs:    protocol_version: u8,
core/src/plaza.rs:            protocol_version: PLAZA_PROTOCOL_VERSION,
core/src/plaza.rs:            protocol_version: self.protocol_version,
core/src/plaza.rs:    pub protocol_version: u8,
core/src/plaza.rs:    protocol_version: u8,
core/src/plaza.rs:            protocol_version: PLAZA_PROTOCOL_VERSION,
core/src/plaza.rs:            protocol_version: self.protocol_version,
core/src/protocol.rs| 1 |   |
core/src/protocol.rs:            protocol: MACKSIE_PROTOCOL_VERSION,
core/src/protocol.rs:        if self.protocol != MACKSIE_PROTOCOL_VERSION {
core/src/protocol.rs:        assert_eq!(envelope.protocol, MACKSIE_PROTOCOL_VERSION);
core/src/value.rs| 1 |   |
core/src/value.rs:    pub protocol_version: u8,
core/src/value.rs:    protocol_version: u8,
core/src/value.rs:            protocol_version: VALUE_PROTOCOL_VERSION,
core/src/value.rs:        if self.protocol_version != VALUE_PROTOCOL_VERSION {
core/src/value.rs:            protocol_version: self.protocol_version,
core/src/value.rs:    pub protocol_version: u8,
core/src/value.rs:    protocol_version: u8,
core/src/value.rs:            protocol_version: VALUE_PROTOCOL_VERSION,
core/src/value.rs:        if self.protocol_version != VALUE_PROTOCOL_VERSION {
core/src/value.rs:            protocol_version: self.protocol_version,
core/src/outbox.rs:        Grant, KIN_PROTOCOL_VERSION, RelationshipEnding, RelationshipProposal,
core/src/outbox.rs:    frame(&mut proof, &[KIN_PROTOCOL_VERSION]);
core/src/routes/pic.rs:    kin::{Capability, Grant, KIN_PROTOCOL_VERSION},
core/src/routes/pic.rs:        protocol_version: KIN_PROTOCOL_VERSION,
core/src/routes/protocol.rs:        MACKSIE_PROTOCOL_VERSION, MacksieEnvelope, MessageType, NodeManifest, ReconcilePayload,
core/src/routes/protocol.rs:        "version": MACKSIE_PROTOCOL_VERSION,
core/src/routes/kin.rs:        AuthorizationRequest, Capability, Grant, KIN_PROTOCOL_VERSION, RelationshipDecision,
core/src/routes/kin.rs:        protocol_version: KIN_PROTOCOL_VERSION,
core/src/routes/kin.rs:        protocol_version: KIN_PROTOCOL_VERSION,
core/src/routes/kin.rs:        protocol_version: KIN_PROTOCOL_VERSION,
core/src/routes/kin.rs:        protocol_version: KIN_PROTOCOL_VERSION,
core/src/routes/kin.rs:        protocol_version: KIN_PROTOCOL_VERSION,
core/src/routes/harp.rs| 1 |   |
core/src/routes/com.rs:    pub(crate) protocol_version: u8,
core/src/routes/com.rs| 1 |   |
core/src/replicator.rs:use crate::continuity::{CONTINUITY_PROTOCOL_VERSION, ErasureParameters, ResourceManifest};
core/src/replicator.rs:        protocol_version: CONTINUITY_PROTOCOL_VERSION,
core/src/guild.rs| 1 |   |
core/src/guild.rs:    pub protocol_version: u8,
core/src/guild.rs:            protocol_version: GUILD_PROTOCOL_VERSION,
core/src/guild.rs:        item.protocol_version,
core/src/guild.rs:        GUILD_PROTOCOL_VERSION,
core/src/guild.rs:        GUILD_PROTOCOL_VERSION,
core/src/tls.rs:        .with_safe_default_protocol_versions()
core/src/melee.rs:    pub protocol_version: u8,
core/src/melee.rs:    protocol_version: u8,
core/src/melee.rs| 1 |   |
core/src/melee.rs:            protocol_version: self.protocol_version,
core/src/melee.rs:    pub protocol_version: u8,
core/src/melee.rs:    protocol_version: u8,
core/src/melee.rs| 1 |   |
core/src/melee.rs:            protocol_version: self.protocol_version,
core/src/melee.rs| 1 |   |
core/src/melee.rs:            protocol_version: request.protocol_version,
core/src/melee.rs| 1 |   |
core/src/melee.rs:            protocol_version: request.protocol_version,
core/src/mesh.rs:    protocol_version: u8,
core/src/mesh.rs:    protocol_version: u8,
core/src/mesh.rs:    protocol_version: u8,
core/src/mesh.rs:    protocol_version: u8,
core/src/mesh.rs| 3 | = |
core/src/mesh.rs:            self.protocol_version,
core/src/mesh.rs:        announcement.protocol_version,
core/src/mesh.rs:            protocol_version: announcement.protocol_version,
core/src/mesh.rs:            protocol_version: announcement.protocol_version,
core/src/mesh.rs:            protocol_version: announcement.protocol_version,
core/src/mesh.rs| 3 |   |
core/src/mesh.rs| 1 |   |
core/src/mesh.rs| 3 |   |
core/src/sync.rs:    pub protocol_version: u8,
core/src/sync.rs:    protocol_version: u8,
core/src/sync.rs| 1 |   |
core/src/sync.rs| 1 |   |
core/src/sync.rs| 1 |   |
core/src/sync.rs| 1 |   |
core/src/harp.rs| 1 |   |
core/src/harp.rs:    pub protocol_version: u8,
core/src/harp.rs:    protocol_version: u8,
core/src/harp.rs:            protocol_version: HARP_PROTOCOL_VERSION,
core/src/harp.rs:            protocol_version: self.protocol_version,
core/src/continuity.rs| 1 |   |
core/src/continuity.rs:    pub protocol_version: u8,
core/src/continuity.rs:        if self.protocol_version != CONTINUITY_PROTOCOL_VERSION {
core/src/continuity.rs:        frame(&mut proof, &[self.protocol_version]);
core/src/continuity.rs:    pub protocol_version: u8,
core/src/continuity.rs:    pub protocol_version: u8,
core/src/continuity.rs:        if self.protocol_version != CONTINUITY_PROTOCOL_VERSION {
core/src/continuity.rs:        frame(&mut proof, &[self.protocol_version]);
core/src/continuity.rs:    pub protocol_version: u8,
core/src/continuity.rs:        if self.protocol_version != CONTINUITY_PROTOCOL_VERSION {
core/src/continuity.rs:        frame(&mut proof, &[self.protocol_version]);
core/src/continuity.rs:            protocol_version: CONTINUITY_PROTOCOL_VERSION,
core/src/continuity.rs:        if event.protocol_version != CONTINUITY_PROTOCOL_VERSION {
core/src/continuity.rs:            protocol_version: CONTINUITY_PROTOCOL_VERSION,
core/src/continuity.rs:        if tombstone.protocol_version != CONTINUITY_PROTOCOL_VERSION {
core/src/continuity.rs:            protocol_version: CONTINUITY_PROTOCOL_VERSION,
core/src/continuity.rs:        protocol_version: CONTINUITY_PROTOCOL_VERSION,
core/src/continuity.rs:        protocol_version: CONTINUITY_PROTOCOL_VERSION,
core/src/continuity.rs:            protocol_version: CONTINUITY_PROTOCOL_VERSION,
core/src/continuity.rs:            protocol_version: CONTINUITY_PROTOCOL_VERSION,
core/src/continuity.rs:            protocol_version: CONTINUITY_PROTOCOL_VERSION,
core/src/server.rs:            AuthorizationRequest, Capability, Decision, Denial, Grant, KIN_PROTOCOL_VERSION,
core/src/server.rs| 1 |   |
core/src/server.rs| 1 |   |
core/src/server.rs| 1 |   |
core/src/server.rs| 1 |   |
core/src/server.rs| 1 |   |
core/src/server.rs:            protocol_version: KIN_PROTOCOL_VERSION,
core/src/server.rs:            protocol_version: KIN_PROTOCOL_VERSION,
core/src/server.rs:            protocol_version: KIN_PROTOCOL_VERSION,
core/src/server.rs:            protocol_version: KIN_PROTOCOL_VERSION,
core/src/kin.rs| 1 |   |
core/src/kin.rs:    pub protocol_version: u8,
core/src/kin.rs:    pub protocol_version: u8,
core/src/kin.rs:    pub protocol_version: u8,
core/src/kin.rs:    pub protocol_version: u8,
core/src/kin.rs:    pub protocol_version: u8,
core/src/kin.rs:    protocol_version: u8,
core/src/kin.rs:        if self.protocol_version != KIN_PROTOCOL_VERSION {
core/src/kin.rs:        frame(&mut proof, &[self.protocol_version]);
core/src/kin.rs:        if self.protocol_version != KIN_PROTOCOL_VERSION {
core/src/kin.rs:        frame(&mut proof, &[self.protocol_version]);
core/src/kin.rs:        if self.protocol_version != KIN_PROTOCOL_VERSION {
core/src/kin.rs:        frame(&mut proof, &[self.protocol_version]);
core/src/kin.rs:        if self.protocol_version != KIN_PROTOCOL_VERSION {
core/src/kin.rs:        frame(&mut proof, &[self.protocol_version]);
core/src/kin.rs:        if self.protocol_version != KIN_PROTOCOL_VERSION {
core/src/kin.rs:        frame(&mut proof, &[self.protocol_version]);
core/src/kin.rs:            protocol_version: KIN_PROTOCOL_VERSION,
core/src/kin.rs:        if self.protocol_version != KIN_PROTOCOL_VERSION {
core/src/kin.rs:            protocol_version: KIN_PROTOCOL_VERSION,
core/src/kin.rs:                protocol_version: KIN_PROTOCOL_VERSION,
core/src/kin.rs:                protocol_version: KIN_PROTOCOL_VERSION,
core/src/kin.rs:                protocol_version: KIN_PROTOCOL_VERSION,
core/src/kin.rs:                protocol_version: KIN_PROTOCOL_VERSION,
core/src/kin.rs:                protocol_version: KIN_PROTOCOL_VERSION,
core/src/kin.rs:                protocol_version: KIN_PROTOCOL_VERSION,
core/src/kin.rs:                protocol_version: KIN_PROTOCOL_VERSION,
core/src/kin.rs:                protocol_version: KIN_PROTOCOL_VERSION,
core/src/kin.rs:            protocol_version: KIN_PROTOCOL_VERSION,
core/src/kin.rs:            protocol_version: KIN_PROTOCOL_VERSION,
core/src/kin.rs:            protocol_version: KIN_PROTOCOL_VERSION,
core/src/kin.rs:            protocol_version: KIN_PROTOCOL_VERSION,
core/src/kin.rs:            protocol_version: KIN_PROTOCOL_VERSION,
core/src/kin.rs:                protocol_version: KIN_PROTOCOL_VERSION,
core/src/kin.rs:                protocol_version: KIN_PROTOCOL_VERSION,
core/src/com.rs:    protocol_version: u8,
core/src/com.rs| 1 |   |
