package com.macksie.home

import org.json.JSONObject

/**
 * Kin models mirroring the Core HTTP API JSON shapes (see
 * `core/src/kin.rs`, `core/src/outbox.rs`, `core/src/notification.rs`).
 * The app renders what the API actually reports — no "synced" label is ever
 * invented from a local guess.
 */

/** Materialized relationship record (`core/src/kin.rs::RelationshipRecord`). */
data class KinRelationship(
    val relationshipId: String,
    val partyAIdentity: String,
    val partyALabel: String,
    val partyBIdentity: String,
    val partyBLabel: String,
    val createdAtUnix: Long,
    val state: String,
) {
    val isActive: Boolean get() = state == "Active"
    val isProposed: Boolean get() = state == "Proposed"
    val isEnded: Boolean get() = state == "Ended"

    /** The other party's display label, falling back to their identity. */
    fun otherLabel(myIdentity: String): String {
        val (identity, label) = if (myIdentity == partyAIdentity) {
            partyBIdentity to partyBLabel
        } else {
            partyAIdentity to partyALabel
        }
        return label.ifBlank { identity }
    }
}

/** Signed capability grant (`core/src/kin.rs::Grant`). */
data class KinGrant(
    val grantId: String,
    val relationshipId: String,
    val issuerIdentity: String,
    val audienceIdentity: String,
    val capability: String,
    val resourceId: String,
    val audienceDeviceId: String?,
    val notBeforeUnix: Long,
    val expiresAtUnix: Long?,
    val issuedAtUnix: Long,
) {
    val capabilityDisplay: String get() = capabilityDisplayName(capability)

    /** A plain-language sentence a normal person can verify. */
    fun sentence(myIdentity: String): String = grantSentence(this, myIdentity)
}

/** One queued Kin event (`core/src/outbox.rs::OutboxEntry`). */
data class KinOutboxEntry(
    val entryId: String,
    val kind: String,
    val audienceIdentity: String,
    val createdAtUnix: Long,
    val status: String,
    val attempts: Long,
    val lastError: String?,
    val deliveredAtUnix: Long?,
) {
    val isRevocation: Boolean get() = kind == "revocation"
}

/** Honest per-peer delivery state (`core/src/outbox.rs::OutboxDeliveryStatus`). */
data class KinDeliveryStatus(
    val pending: Long,
    val delivered: Long,
    val pendingEntries: List<KinOutboxEntry>,
) {
    fun pendingTo(identity: String): List<KinOutboxEntry> =
        pendingEntries.filter { it.audienceIdentity == identity }

    fun hasPendingRevocationTo(identity: String): Boolean =
        pendingTo(identity).any { it.isRevocation }

    fun hasPendingTo(identity: String): Boolean = pendingTo(identity).isNotEmpty()
}

/** A Core-issued notification (`core/src/notification.rs::Notification`). */
data class MacksieNotification(
    val id: String,
    val kind: String,
    val sourceIdentity: String,
    val summary: String,
    val createdAtUnix: Long,
    val read: Boolean,
)

/** One row of the canonical Wards grid (mirrors `web/.../wards-data.js`). */
data class Ward(
    val slug: String,
    val name: String,
    val status: String,
    val statusLabel: String,
    val tagline: String,
)

fun capabilityDisplayName(capability: String): String = when (capability) {
    "ComMessageSend", "com.message.send" -> "message you"
    "ComMessageReceive", "com.message.receive" -> "receive your messages"
    "PresenceRead", "presence.read" -> "see your presence"
    "PicAlbumRead", "pic.album.read" -> "view the album"
    "PicAlbumContribute", "pic.album.contribute" -> "add to the album"
    "FilesResourceRead", "files.resource.read" -> "read the file"
    "BackupFragmentStore", "backup.fragment.store" -> "store encrypted fragments"
    "BackupRestoreAssist", "backup.restore.assist" -> "help restore this identity"
    "RecoveryGuardianParticipate", "recovery.guardian.participate" -> "participate in recovery"
    else -> capability
}

fun capabilityGroup(capability: String): String = when (capability) {
    "ComMessageSend", "ComMessageReceive", "com.message.send", "com.message.receive" -> "Talk"
    "PresenceRead", "presence.read" -> "See"
    "PicAlbumRead", "PicAlbumContribute", "FilesResourceRead",
    "pic.album.read", "pic.album.contribute", "files.resource.read" -> "See"
    "BackupFragmentStore", "BackupRestoreAssist",
    "backup.fragment.store", "backup.restore.assist" -> "Share"
    "RecoveryGuardianParticipate", "recovery.guardian.participate" -> "Recover"
    else -> "Other"
}

/**
 * Plain-language permission sentence, mirroring KIN_APP_V1's examples
 * ("Scarlett may view Family Album on her two trusted devices until
 * revoked"). Honest about device binding and expiry when present.
 */
fun grantSentence(grant: KinGrant, myIdentity: String): String {
    val audience = if (grant.audienceIdentity == myIdentity) "You" else "This person"
    val issuer = if (grant.issuerIdentity == myIdentity) "you" else "the owner"
    val capability = capabilityDisplayName(grant.capability)
    val scope = grant.resourceId
        .removePrefix("pic.album/")
        .removePrefix("files/")
        .removePrefix("com/")
    val deviceNote = grant.audienceDeviceId
        ?.takeIf { it.isNotBlank() }
        ?.let { " on a specific trusted device" }
        ?: ""
    val expiryNote = grant.expiresAtUnix?.let {
        " until it expires"
    } ?: " until revoked"

    return "$audience may $capability ($scope)$deviceNote, issued by $issuer$expiryNote."
}

/**
 * Maps a Core JSON object to [KinRelationship]. Fails loudly (via
 * [require]) if a required field is missing, so a Core shape change breaks
 * the build instead of silently rendering a guessed relationship.
 */
fun parseRelationship(json: JSONObject): KinRelationship = KinRelationship(
    relationshipId = json.getString("relationship_id"),
    partyAIdentity = json.getString("party_a_identity"),
    partyALabel = json.optString("party_a_label"),
    partyBIdentity = json.getString("party_b_identity"),
    partyBLabel = json.optString("party_b_label"),
    createdAtUnix = json.optLong("created_at_unix", 0L),
    state = json.getString("state"),
)

fun parseGrant(json: JSONObject): KinGrant = KinGrant(
    grantId = json.getString("grant_id"),
    relationshipId = json.getString("relationship_id"),
    issuerIdentity = json.getString("issuer_identity"),
    audienceIdentity = json.getString("audience_identity"),
    capability = json.getString("capability"),
    resourceId = json.getString("resource_id"),
    audienceDeviceId = if (json.isNull("audience_device_id")) null
    else json.optString("audience_device_id").takeIf { it.isNotBlank() },
    notBeforeUnix = json.optLong("not_before_unix", 0L),
    expiresAtUnix = if (json.isNull("expires_at_unix")) null
    else json.optLong("expires_at_unix").takeIf { it > 0L },
    issuedAtUnix = json.optLong("issued_at_unix", 0L),
)

fun parseOutboxEntry(json: JSONObject): KinOutboxEntry = KinOutboxEntry(
    entryId = json.getString("entry_id"),
    kind = json.getString("kind"),
    audienceIdentity = json.getString("audience_identity"),
    createdAtUnix = json.optLong("created_at_unix", 0L),
    status = json.optString("status"),
    attempts = json.optLong("attempts", 0L),
    lastError = if (json.isNull("last_error")) null else json.optString("last_error"),
    deliveredAtUnix = if (json.isNull("delivered_at_unix")) null
    else json.optLong("delivered_at_unix").takeIf { it > 0L },
)

fun parseDeliveryStatus(json: JSONObject): KinDeliveryStatus {
    val entries = json.optJSONArray("pending_entries")
        ?.let { array ->
            (0 until array.length()).map { index ->
                parseOutboxEntry(array.getJSONObject(index))
            }
        } ?: emptyList()

    return KinDeliveryStatus(
        pending = json.optLong("pending", 0L),
        delivered = json.optLong("delivered", 0L),
        pendingEntries = entries,
    )
}

fun parseNotification(json: JSONObject): MacksieNotification = MacksieNotification(
    id = json.getString("id"),
    kind = json.optString("kind"),
    sourceIdentity = json.optString("source_identity"),
    summary = json.optString("summary"),
    createdAtUnix = json.optLong("created_at_unix", 0L),
    read = json.optBoolean("read", false),
)

/** The 18 canonical Wards shared with the web shell and protocol docs. */
val MACKSIE_WARDS: List<Ward> = listOf(
    Ward("manor", "Manor", "progress", "PROTOTYPE", "Your digital home and front door."),
    Ward("plaza", "Plaza", "progress", "WORKING LOCALLY", "The public forum — no platform, no algorithm."),
    Ward("herald", "Herald", "progress", "PROTOTYPE", "Publishing that stays connected to its author."),
    Ward("portrait", "Portrait", "progress", "PROTOTYPE", "Photos, albums, profiles, and a gallery worth keeping."),
    Ward("court", "Court", "progress", "PROTOTYPE", "Signed proposals, voting, results, and appeals."),
    Ward("vault", "Vault", "progress", "WORKING LOCALLY", "Your own cloud, synced across your own devices."),
    Ward("sanctuary", "Sanctuary", "progress", "PROTOTYPE", "A kinder corner of the internet, on your terms."),
    Ward("beacon", "Beacon", "progress", "PROTOTYPE", "Offline and emergency communication, when all else fails."),
    Ward("harp", "Harp", "progress", "WORKING LOCALLY", "Music, podcasts and radio, owned by the makers."),
    Ward("ivy", "Ivy", "progress", "PROTOTYPE", "Video for your people. No opaque feed."),
    Ward("treasury", "Treasury", "progress", "PROTOTYPE", "Creator terms and collaborator splits. Payments are next."),
    Ward("patronage", "Patronage", "progress", "PROTOTYPE", "Signed campaigns and updates. Payments are not connected."),
    Ward("faire", "Faire", "foretold", "STUB", "Commerce, marketplace and auctions, Lightning-first."),
    Ward("guild", "Guild", "progress", "WORKING LOCALLY", "Groups and shared projects that stay under members' control."),
    Ward("melee", "Melee", "progress", "LOCAL PLAY PROTOTYPE", "Bring your game files. Play in your own arcade."),
    Ward("sentinel", "Sentinel", "progress", "PROTOTYPE", "Safety tools for people and public spaces."),
    Ward("chronicle", "Chronicle", "progress", "PROTOTYPE", "A private timeline of the people and things you keep."),
    Ward("forge", "Forge", "foretold", "DESIGN ONLY", "An open home for apps, extensions, and themes."),
)
