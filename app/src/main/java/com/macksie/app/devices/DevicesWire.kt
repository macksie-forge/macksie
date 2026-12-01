package com.macksie.app.devices

import com.macksie.app.auth.Session
import com.macksie.app.auth.SessionTokens
import org.json.JSONObject

/**
 * The device-join wire shapes, parsed null-tolerantly the house
 * way (the Library/Bond pattern): the Core's words are the truth,
 * and a field the Core renames should bend the parser, not break
 * the room. Times arrive as `expires_at_ms` / `last_seen_at_ms`,
 * or as unix seconds under the shorter name — both are read.
 */
object DevicesWire {

    private fun millis(json: JSONObject, msKey: String, sKey: String): Long? {
        if (!json.isNull(msKey)) return json.optLong(msKey).takeIf { it > 0 }
        if (!json.isNull(sKey)) {
            val raw = json.optLong(sKey)
            if (raw <= 0) return null
            // Seconds are ten digits, millis thirteen; read both honestly.
            return if (raw < 100_000_000_000L) raw * 1000 else raw
        }
        return null
    }

    fun parseStart(json: JSONObject): DeviceJoinStart = DeviceJoinStart(
        joinId = json.optString("join_id"),
        userCode = json.optString("user_code"),
        pollSecret = json.optString("poll_secret"),
        expiresAtMillis = millis(json, "expires_at_ms", "expires_at") ?: 0L,
    )

    fun parseSession(json: JSONObject): Session = Session(
        // The flat poll outcome names the member "account" and the
        // family "session_family_id"; the session shape names
        // them "account_name" / "family_id". Both are read.
        accountName = json.optString("account_name").ifBlank { json.getString("account") },
        tokens = SessionTokens(
            accessToken = json.getString("access_token"),
            refreshToken = json.getString("refresh_token"),
            familyId = json.optString("family_id")
                .ifBlank { json.getString("session_family_id") },
            accessExpiresAtMillis = json.getLong("access_expires_at_ms"),
            refreshExpiresAtMillis = json.getLong("refresh_expires_at_ms"),
        ),
    )

    fun parsePoll(json: JSONObject): JoinPoll {
        val status = when (json.optString("status").lowercase()) {
            "pending", "waiting" -> JoinStatus.PENDING
            "approved" -> JoinStatus.APPROVED
            "denied", "refused" -> JoinStatus.DENIED
            "expired" -> JoinStatus.EXPIRED
            else -> JoinStatus.UNKNOWN
        }
        // The Core's poll outcome is FLAT (account + the token
        // fields at the top level, its PollOutcome shape); a
        // nested "session" object is read too, in case the route
        // ever wraps it.
        val sessionJson = json.optJSONObject("session")
            ?: if (!json.isNull("access_token")) json else null
        return JoinPoll(
            status = status,
            session = if (status == JoinStatus.APPROVED && sessionJson != null) {
                runCatching { parseSession(sessionJson) }.getOrNull()
            } else {
                null
            },
        )
    }

    /**
     * The grant's signed bytes, exactly as the Core builds them
     * (`device_join_signed_bytes` in core/src/accounts.rs):
     * the v1 tag, the join id, the NEW device's public key, and
     * the spoken code, one per line. The approving device signs
     * these bytes; the Core verifies against its live key.
     */
    fun grantSignedBytes(joinId: String, devicePubkey: String, userCode: String): ByteArray =
        "macksie-device-join-v1\n$joinId\n$devicePubkey\n$userCode"
            .toByteArray(Charsets.UTF_8)

    fun parseDevice(json: JSONObject): MemberDevice = MemberDevice(
        deviceId = json.optString("device_id").ifBlank { json.optString("id") },
        deviceClass = json.optString("class")
            .ifBlank { json.optString("device_class") }
            .ifBlank { json.optString("kind") }
            .ifBlank { "phone" },
        name = json.optString("name").ifBlank { "A device" },
        thisDevice = json.optBoolean("this_device") || json.optBoolean("is_this_device") ||
            json.optBoolean("current"),
        lastSeenAtMillis = millis(json, "last_seen_at_ms", "last_seen_at")
            ?: millis(json, "last_seen_ms", "last_seen"),
        addedBy = json.optString("added_by")
            .ifBlank { json.optString("approved_by") }
            .takeIf { it.isNotBlank() && it != "null" },
        revoked = json.optBoolean("revoked"),
    )

    fun parseDevices(root: JSONObject): List<MemberDevice> {
        val array = root.optJSONArray("devices") ?: root.optJSONArray("items")
            ?: return emptyList()
        return (0 until array.length()).mapNotNull { index ->
            array.optJSONObject(index)?.let { parseDevice(it) }
        }
    }

    fun parsePendingJoin(json: JSONObject): PendingJoin = PendingJoin(
        userCode = json.optString("user_code").ifBlank { json.optString("code") },
        deviceClass = json.optString("class")
            .ifBlank { json.optString("device_class") }
            .ifBlank { "phone" },
        name = json.optString("name").ifBlank { "A new device" },
        expiresAtMillis = millis(json, "expires_at_ms", "expires_at"),
        joinId = json.optString("join_id").ifBlank { json.optString("id") },
        devicePubkey = json.optString("device_pubkey"),
    )

    fun parsePending(root: JSONObject): List<PendingJoin> {
        val array = root.optJSONArray("pending") ?: root.optJSONArray("joins")
            ?: root.optJSONArray("devices") ?: return emptyList()
        return (0 until array.length()).mapNotNull { index ->
            array.optJSONObject(index)?.let { parsePendingJoin(it) }
        }.filter { it.userCode.isNotBlank() }
    }
}
