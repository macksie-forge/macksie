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
 *  - a vanishing message adds vanish_after_seconds (the fuse
 *    the sender chose: an hour, a day, or a week) and
 *    vanishes_at_unix (when it goes) — EXPANSION.md §1. Both
 *    sides see the fuse; a message with neither field stays.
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
    /** The fuse the sender chose, in seconds; null = stays. */
    val vanishAfterSeconds: Long? = null,
    /** When the message vanishes, epoch millis; null = stays. */
    val vanishesAtMillis: Long? = null,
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
            vanishAfterSeconds = wire.optLong("vanish_after_seconds").takeIf {
                wire.has("vanish_after_seconds")
            },
            vanishesAtMillis = wire.optLong("vanishes_at_unix").takeIf {
                wire.has("vanishes_at_unix")
            }?.let { it * 1000 },
        )
    }
}

/**
 * Vanishing, in plain words (EXPANSION.md §1): the three fuses
 * a sender may choose, and the sentence a message wearing one
 * carries for BOTH sides. The family version never offers
 * these — the Core refuses a fuse there, and the family Talk
 * face shows no fuse picker (see ButterflyHomeScreen).
 */
object VanishFuses {
    const val AN_HOUR: Long = 3_600
    const val A_DAY: Long = 86_400
    const val A_WEEK: Long = 604_800

    /** The composer's choices, in order: stays, then the three. */
    val CHOICES: List<Pair<String, Long?>> = listOf(
        "Stays" to null,
        "An hour" to AN_HOUR,
        "A day" to A_DAY,
        "A week" to A_WEEK,
    )

    fun isSupported(seconds: Long): Boolean =
        seconds == AN_HOUR || seconds == A_DAY || seconds == A_WEEK

    /** The fate of one message, in plain words; null if it stays. */
    fun words(vanishAfterSeconds: Long?): String? = when (vanishAfterSeconds) {
        null -> null
        AN_HOUR -> "This message vanishes after an hour."
        A_DAY -> "This message vanishes after a day."
        A_WEEK -> "This message vanishes after a week."
        else -> "This message will vanish."
    }

    /** The composer's standing line for the choice in hand. */
    fun composerWords(vanishAfterSeconds: Long?): String = when (vanishAfterSeconds) {
        null -> "This message stays."
        AN_HOUR -> "This message vanishes after an hour."
        A_DAY -> "This message vanishes after a day."
        A_WEEK -> "This message vanishes after a week."
        else -> "This message will vanish."
    }
}
