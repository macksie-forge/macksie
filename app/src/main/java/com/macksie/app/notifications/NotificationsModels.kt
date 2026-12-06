package com.macksie.app.notifications

import org.json.JSONObject
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/**
 * NOTIFICATIONS (run 7, item 5) — the member's own inbox on the
 * home Core. Wire shape (coordinator-fixed):
 *  {id, kind, owner, source_identity, summary, payload,
 *   created_at_unix, read}
 * The member roads answer only the caller's own notifications,
 * newest first; a foreign or missing id answers non-200.
 * Parsed null-tolerantly, house style.
 *
 * Run 8 (lane D): the new kinds (talk, room, comment, mark,
 * like, follow, friend_request, friend_accepted) carry a JSON
 * object payload. The model still keeps the payload's JSON text
 * whole, and [NotificationPayload] reads the typed fields out of
 * that text — absent when the payload is missing or garbled, so
 * every entry still renders.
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

/**
 * The typed fields inside a notification's payload, read
 * null-tolerantly from its JSON text. Every field is null when
 * the payload does not carry it (or carries it in a shape that
 * is not a word or a number).
 */
data class NotificationPayload(
    /** talk: who the new message is with. */
    val withName: String? = null,
    /** talk: the message's own id. */
    val messageId: String? = null,
    /** room: the room's topic id. */
    val topicId: String? = null,
    /** room: the line inside the room. */
    val lineId: String? = null,
    /** comment / mark / like: the video they speak of. */
    val videoId: String? = null,
    /** comment: the comment's own id. */
    val commentId: String? = null,
    /** mark: the mark that was laid. */
    val mark: String? = null,
    /** follow: the creator who was followed. */
    val creator: String? = null,
    /** follow: the member who follows now. */
    val follower: String? = null,
    /** friend_request / friend_accepted: who it came from. */
    val from: String? = null,
    /** reminder: the planner item it speaks of. */
    val plannerItemId: String? = null,
    /** reminder: the planner list it stands in. */
    val plannerListId: String? = null,
) {
    companion object {
        val EMPTY = NotificationPayload()
    }
}

/** This notification's payload fields, read from its JSON text. */
fun MacksieNotification.payloadFields(): NotificationPayload =
    NotificationsWire.parsePayload(payload)

/** Plain words for the face, pinned by the suites. */
object NotificationsWords {
    const val TITLE = "NOTIFICATIONS"
    const val INTRO = "Your notifications. Only you can see them."
    const val EMPTY = "You have no notifications yet. New ones will appear here."

    // The short label in words that stands on each inbox row,
    // one per kind (run 8). Kinds the app does not know get the
    // neutral NOTICE, so a new kind still renders gracefully.
    const val LABEL_REMINDER = "REMINDER"
    const val LABEL_MESSAGE = "MESSAGE"
    const val LABEL_ROOM = "ROOM"
    const val LABEL_COMMENT = "COMMENT"
    const val LABEL_MARK = "MARK"
    const val LABEL_LIKE = "LIKE"
    const val LABEL_FOLLOWER = "FOLLOWER"
    const val LABEL_FRIENDS = "FRIENDS"
    const val LABEL_NOTICE = "NOTICE"

    fun kindLabel(kind: String): String = when (kind.trim().lowercase()) {
        "reminder" -> LABEL_REMINDER
        "talk" -> LABEL_MESSAGE
        "room" -> LABEL_ROOM
        "comment" -> LABEL_COMMENT
        "mark" -> LABEL_MARK
        "like" -> LABEL_LIKE
        "follow" -> LABEL_FOLLOWER
        "friend_request", "friend_accepted" -> LABEL_FRIENDS
        else -> LABEL_NOTICE
    }

    /** How many of these stand unread — the one count the door
     *  and the inbox header both read, so they always agree. */
    fun unreadCount(items: List<MacksieNotification>): Int =
        items.count { !it.read }

    /** The NOTIFICATIONS door's words: the plain name, with the
     *  unread count in words when anything stands unread. */
    fun doorLabel(unread: Int): String =
        if (unread > 0) "$TITLE ($unread NEW)" else TITLE

    private val momentFormat = SimpleDateFormat("d MMM yyyy, HH:mm", Locale.UK)

    /** The moment a notification stood, in plain words; blank
     *  when the wire carried no moment. */
    fun momentLine(createdAtUnix: Long): String =
        if (createdAtUnix <= 0L) ""
        else momentFormat.format(Date(createdAtUnix * 1000L))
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

    /**
     * Read the typed payload fields out of the payload's JSON
     * text. A payload that is not a JSON object — a plain word
     * like the run-7 "reminder:due", garbled text, an array —
     * reads as [NotificationPayload.EMPTY]: the entry itself
     * still stands and renders from its summary.
     */
    fun parsePayload(payloadText: String): NotificationPayload {
        val obj = payloadObject(payloadText) ?: return NotificationPayload.EMPTY
        return NotificationPayload(
            withName = payloadField(obj, "with"),
            messageId = payloadField(obj, "message_id"),
            topicId = payloadField(obj, "topic_id"),
            lineId = payloadField(obj, "line_id"),
            videoId = payloadField(obj, "video_id"),
            commentId = payloadField(obj, "comment_id"),
            mark = payloadField(obj, "mark"),
            creator = payloadField(obj, "creator"),
            follower = payloadField(obj, "follower"),
            from = payloadField(obj, "from"),
            plannerItemId = payloadField(obj, "planner_item_id")
                ?: payloadField(obj, "item_id"),
            plannerListId = payloadField(obj, "planner_list_id")
                ?: payloadField(obj, "list_id"),
        )
    }

    private fun payloadObject(payloadText: String): JSONObject? {
        val trimmed = payloadText.trim()
        if (!trimmed.startsWith("{")) return null
        return try {
            JSONObject(trimmed)
        } catch (e: Exception) {
            null
        }
    }

    /** One payload field as words: a string as-is, a number or
     *  a boolean by its text; anything else (object, array,
     *  null, blank) reads as absent. */
    private fun payloadField(obj: JSONObject, key: String): String? {
        if (obj.isNull(key)) return null
        return when (val value = obj.opt(key)) {
            is String -> value.trim().ifBlank { null }
            is Number, is Boolean -> value.toString()
            else -> null
        }
    }
}
