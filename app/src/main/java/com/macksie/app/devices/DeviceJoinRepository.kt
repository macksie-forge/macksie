package com.macksie.app.devices

import com.macksie.app.auth.Session

/**
 * LOG IN ONCE (completion item (g)): one member, many devices.
 *
 * A new device asks to join at the door — no name, no password on
 * the new device. It shows a short code in big type; a device that
 * is already signed in reads the code, sees the asking device, and
 * says YES or NO. The YES is a grant signed with the approving
 * device's own EC key (the activation key, [com.macksie.app.security.DeviceKeyManager]),
 * so the Core can check that a real device of this member — not a
 * copied token — let the new one in.
 *
 * The asking side needs no session; every other road rides the
 * member's session, and the session names the member.
 */

/** What the door hands back when a device asks to join. */
data class DeviceJoinStart(
    val joinId: String,
    /** The short code the new device shows, big, for the member to read. */
    val userCode: String,
    /** This device's private half of the poll — never shown, never shared. */
    val pollSecret: String,
    val expiresAtMillis: Long,
)

enum class JoinStatus { PENDING, APPROVED, DENIED, EXPIRED, UNKNOWN }

data class JoinPoll(
    val status: JoinStatus,
    /** The first session, present only when [status] is APPROVED. */
    val session: Session? = null,
)

/** One device standing on the member's account. */
data class MemberDevice(
    val deviceId: String,
    val deviceClass: String,
    val name: String,
    val thisDevice: Boolean,
    /** When the device was last seen, as the Core spoke it (millis). */
    val lastSeenAtMillis: Long?,
    /** Who let this device in — the member's name, or "the door" for the first. */
    val addedBy: String?,
    /** A revoked device stands in the list, marked — it speaks no more. */
    val revoked: Boolean = false,
)

/** A device asking to join, waiting on a member's YES or NO. */
data class PendingJoin(
    val userCode: String,
    val deviceClass: String,
    val name: String,
    val expiresAtMillis: Long?,
    /** The join's own id and the asking device's public key — the
     *  grant signature is made over these (see [DevicesWire]). */
    val joinId: String = "",
    val devicePubkey: String = "",
)

/** The class sign a device wears in a row (Selwa-style: a sign, not a word). */
fun deviceClassSign(deviceClass: String): String = when {
    deviceClass.contains("tv", ignoreCase = true) -> "▭"
    deviceClass.contains("tablet", ignoreCase = true) -> "▤"
    deviceClass.contains("computer", ignoreCase = true) ||
        deviceClass.contains("desktop", ignoreCase = true) -> "▣"
    else -> "▯"
}

interface DeviceJoinRepository {

    /**
     * This device asks to join. Uses this device's own EC keypair —
     * the public half travels with the ask, so an approval binds
     * exactly this device. No session exists yet on this road.
     */
    suspend fun startJoin(): DeviceJoinStart

    /** Ask the door how the join stands. On APPROVED the session is established. */
    suspend fun pollJoin(start: DeviceJoinStart): JoinPoll

    /** Every device standing on the signed-in member's account. */
    suspend fun devices(): List<MemberDevice>

    /** The joins waiting on this member's word. */
    suspend fun pendingJoins(): List<PendingJoin>

    /**
     * Say YES to a waiting join: the grant is signed with THIS
     * device's EC key over the Core's canonical join bytes
     * (join id + the new device's public key + the code — see
     * [DevicesWire.grantSignedBytes]), and the signature travels
     * with the answer. The Core verifies it against this device's
     * LIVE registered key — never a key carried in the request.
     */
    suspend fun approve(join: PendingJoin)

    /** Say NO to a code. The asking device is told plainly. */
    suspend fun deny(userCode: String)

    /** Sign another device out, for good, until it joins again. */
    suspend fun revoke(deviceId: String)
}
