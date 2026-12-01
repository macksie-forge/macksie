package com.macksie.app.talk

import org.json.JSONObject

/**
 * One Talk message as the home Core puts it on the wire, parsed
 * (completion item (c) §3b). The Core's exact shapes (core/src/
 * messages.rs, verified against the deployed Core):
 *
 *  - plain words: {id, from, to, body, sent_at_unix}
 *  - a voice note adds attachment:{id, mime, size_bytes}
 *  - a system line adds system:true (absent when false) — the
 *    bond's ending ("The bond is ended.") rides this way, from
 *    the member whose act occasioned it, to the other.
 *  - a proposal adds proposal:{proposal_id, stone} with the
 *    letter as the message body.
 *
 * A `kind` string, if a future Core ever sends one, wins over the
 * derived kind; today the kind is derived from the fields above.
 */
data class WireMessage(
    val remoteId: Long,
    val from: String,
    val to: String,
    val body: String,
    val sentAtMillis: Long,
    /** text | voice | system | proposal */
    val kind: String,
    val mediaId: String?,
    val mediaMime: String?,
    val mediaSizeBytes: Long?,
    val proposalId: String?,
    val proposalStone: String?,
) {
    fun otherParty(me: String): String = if (from == me) to else from
    fun isOutgoing(me: String): Boolean = from == me
}

object TalkWire {
    const val KIND_TEXT = "text"
    const val KIND_VOICE = "voice"
    const val KIND_SYSTEM = "system"
    const val KIND_PROPOSAL = "proposal"

    fun parse(wire: JSONObject): WireMessage {
        val attachment = wire.optJSONObject("attachment")
        val mediaId = attachment?.optString("id")?.takeIf { it.isNotBlank() }
        val proposal = wire.optJSONObject("proposal")
        val proposalId = proposal?.optString("proposal_id")?.takeIf { it.isNotBlank() }
        val kind = when {
            wire.optString("kind").isNotBlank() -> wire.optString("kind")
            wire.optBoolean("system") -> KIND_SYSTEM
            proposalId != null -> KIND_PROPOSAL
            mediaId != null -> KIND_VOICE
            else -> KIND_TEXT
        }
        return WireMessage(
            remoteId = wire.getLong("id"),
            from = wire.getString("from"),
            to = wire.getString("to"),
            body = wire.optString("body"),
            sentAtMillis = wire.getLong("sent_at_unix") * 1000,
            kind = kind,
            mediaId = mediaId,
            mediaMime = mediaId?.let { attachment?.optString("mime") },
            mediaSizeBytes = mediaId?.let { attachment?.optLong("size_bytes") },
            proposalId = proposalId,
            proposalStone = proposalId?.let { proposal?.optString("stone") },
        )
    }
}
