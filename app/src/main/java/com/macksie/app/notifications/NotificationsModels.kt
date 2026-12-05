package com.macksie.app.notifications

import org.json.JSONObject

/**
 * NOTIFICATIONS (run 7, item 5) — the member's own inbox on the
 * home Core. Wire shape (coordinator-fixed):
 *  {id, kind, owner, source_identity, summary, payload,
 *   created_at_unix, read}
 * The member roads answer only the caller's own notifications,
 * newest first; a foreign or missing id answers non-200.
 * Parsed null-tolerantly, house style.
 */
data class MacksieNotification(
    val id: String,
    val kind: String,
    val owner: String,
    val sourceIdentity: String,
    val summary: String,
    /** The payload as it stood on the wire: a string as-is, any
     *  other JSON value by its JSON text. */
    val payload: String,
    val createdAtUnix: Long,
    val read: Boolean,
)

/** Plain words for the face, pinned by the suites. */
object NotificationsWords {
    const val TITLE = "NOTIFICATIONS"
    const val INTRO = "Your notifications. Only you can see them."
    const val EMPTY = "Nothing stands here yet."
}

object NotificationsWire {

    fun parseNotification(json: JSONObject): MacksieNotification {
        val payloadValue = if (json.isNull("payload")) null else json.opt("payload")
        return MacksieNotification(
            id = json.optString("id"),
            kind = json.optString("kind"),
            owner = json.optString("owner"),
            sourceIdentity = json.optString("source_identity"),
            summary = json.optString("summary"),
            payload = when (payloadValue) {
                null -> ""
                is String -> payloadValue
                else -> payloadValue.toString()
            },
            createdAtUnix = if (json.isNull("created_at_unix")) 0L
                else json.optLong("created_at_unix"),
            read = json.optBoolean("read"),
        )
    }

    /** The list road: {notifications: [...]} — a bare array
     *  under any of the house's usual keys also reads. */
    fun parseList(root: JSONObject): List<MacksieNotification> {
        val array = root.optJSONArray("notifications")
            ?: root.optJSONArray("items")
            ?: root.optJSONArray("results")
            ?: return emptyList()
        return (0 until array.length()).mapNotNull { i ->
            array.optJSONObject(i)?.let { parseNotification(it) }
        }.filter { it.id.isNotBlank() }
    }
}
