package com.macksie.app.rooms

import org.json.JSONObject

/**
 * THE ROOMS (space 10) — chatrooms: many voices in one room,
 * talking as it happens (core/src/routes/rooms.rs +
 * core/src/chatrooms.rs, read whole; the desktop face's
 * hearts in linux-app faces.js are the wire-proven shapes).
 *
 * Every board may carry ONE room with the same name and the
 * same host (the board's founder). A room is the fast room:
 * presence, live text, people coming and going. Its text is
 * ephemeral — a room keeps only its last stretch of talk
 * (the Core's KEPT_STRETCH, 50 lines) for latecomers — and
 * the one road from ephemeral to standing is the PIN: the
 * host, or the marks, may turn a line into a board post.
 *
 * Wire shapes (rooms.rs room_json, field for field):
 *  list  {member, rooms: [room]} — only rooms standing open
 *        that the member's name may read.
 *  read  room + messages: [{id, author, worn_name, body,
 *        at, pinned}]
 *  room  {topic_id, name, host, door, invited,
 *        allow_trolls, slow_seconds, open, kept_stretch,
 *        presence: [{member, worn_name, joined_at}],
 *        messages?}
 *  open  POST /rooms/{topic_id}/open {door, invited,
 *        allow_trolls, slow_seconds} — the board's host only.
 *  join  POST .../join {worn_name?} · leave · heartbeat ·
 *        close (the host) · posts {body} · pin {message_id}
 *        · marks {message_id, mark}
 *
 * Doors are three, chosen by the host and shown on the door:
 * "public", "members", "invited". A member joins under a
 * worn name — their own name by default, a persona, or a
 * troll costume where the room allows costumes.
 *
 * Family: Rooms does not exist in the family version
 * (KIDS-MODE.md §2, space 10 ABSENT). Every road refuses a
 * family-class account whole, in the family's own sentence,
 * and the panel never stands for a kid at all.
 * Parsed null-tolerantly, house style.
 */

/** One person standing in a room, under the name they wear. */
data class RoomPresence(
    val member: String,
    val wornName: String,
    val joinedAt: Long,
)

/** One line of room talk. [pinned] says the line stands on
 *  the room's board — kept, not part of the passing stretch. */
data class RoomMessage(
    val id: Long,
    val author: String,
    val wornName: String,
    val body: String,
    val at: Long,
    val pinned: Boolean,
)

/** One open room, as the roads speak of it. [messages] rides
 *  only on a single room's read; the list leaves it null. */
data class ChatRoom(
    val topicId: String,
    val name: String,
    val host: String,
    /** The door's wire word: "public", "members", "invited". */
    val door: String,
    val invited: List<String>,
    val allowTrolls: Boolean,
    val slowSeconds: Long,
    val open: Boolean,
    val keptStretch: Int,
    val presence: List<RoomPresence>,
    val messages: List<RoomMessage>? = null,
) {
    /** I host this room: its close and its pins are mine. */
    fun hostedBy(member: String): Boolean = member.isNotBlank() && member == host

    /** I stand in this room, under the name I wear there. */
    fun myPresence(member: String): RoomPresence? =
        presence.firstOrNull { it.member == member }
}

/** The rooms list answer. */
data class RoomsList(
    val member: String,
    val rooms: List<ChatRoom>,
)

/** The Rooms wire: shaping Core answers and building the
 *  request bodies, in the desktop hearts' own discipline. */
object RoomsWire {

    fun parsePresence(json: JSONObject): RoomPresence {
        val member = json.optString("member")
        return RoomPresence(
            member = member,
            wornName = json.optString("worn_name").ifBlank { member },
            joinedAt = json.optLong("joined_at", 0),
        )
    }

    fun parseMessage(json: JSONObject): RoomMessage {
        val author = json.optString("author")
        return RoomMessage(
            id = json.optLong("id", 0),
            author = author,
            wornName = json.optString("worn_name").ifBlank { author },
            body = json.optString("body"),
            at = json.optLong("at", 0),
            pinned = json.optBoolean("pinned", false),
        )
    }

    fun parseRoom(json: JSONObject): ChatRoom {
        val invitedJson = json.optJSONArray("invited")
        val invited = mutableListOf<String>()
        if (invitedJson != null) {
            for (i in 0 until invitedJson.length()) {
                invitedJson.optString(i).takeIf { it.isNotBlank() }?.let { invited.add(it) }
            }
        }
        val presenceJson = json.optJSONArray("presence")
        val presence = mutableListOf<RoomPresence>()
        if (presenceJson != null) {
            for (i in 0 until presenceJson.length()) {
                presenceJson.optJSONObject(i)?.let { presence.add(parsePresence(it)) }
            }
        }
        val messagesJson = json.optJSONArray("messages")
        val messages = if (messagesJson == null) {
            null
        } else {
            val list = mutableListOf<RoomMessage>()
            for (i in 0 until messagesJson.length()) {
                messagesJson.optJSONObject(i)?.let { list.add(parseMessage(it)) }
            }
            list
        }
        return ChatRoom(
            topicId = json.optString("topic_id"),
            name = json.optString("name"),
            host = json.optString("host"),
            door = json.optString("door"),
            invited = invited,
            allowTrolls = json.optBoolean("allow_trolls", false),
            slowSeconds = json.optLong("slow_seconds", 0),
            open = json.optBoolean("open", false),
            keptStretch = json.optInt("kept_stretch", 50),
            presence = presence,
            messages = messages,
        )
    }

    fun parseList(answer: JSONObject): RoomsList {
        val roomsJson = answer.optJSONArray("rooms")
        val rooms = mutableListOf<ChatRoom>()
        if (roomsJson != null) {
            for (i in 0 until roomsJson.length()) {
                roomsJson.optJSONObject(i)?.let { rooms.add(parseRoom(it)) }
            }
        }
        return RoomsList(member = answer.optString("member"), rooms = rooms)
    }

    /** A single room's read: the room object itself, with
     *  its messages riding. */
    fun parseRead(answer: JSONObject): ChatRoom = parseRoom(answer)

    /** The open body: the door in its wire word, the invited
     *  names standing, the costume door and the slow mode. */
    fun buildOpenBody(
        door: String,
        invited: List<String>,
        allowTrolls: Boolean,
        slowSeconds: Long,
    ): JSONObject {
        val body = JSONObject()
        body.put("door", door.ifBlank { "public" })
        val names = org.json.JSONArray()
        invited.map { it.trim() }.filter { it.isNotBlank() }.forEach { names.put(it) }
        body.put("invited", names)
        body.put("allow_trolls", allowTrolls)
        body.put("slow_seconds", slowSeconds.coerceAtLeast(0))
        return body
    }

    /** The join body: a worn name rides only when one is
     *  chosen — an empty body joins under the member's own
     *  name. */
    fun buildJoinBody(wornName: String): JSONObject {
        val body = JSONObject()
        val worn = wornName.trim()
        if (worn.isNotBlank()) body.put("worn_name", worn)
        return body
    }

    fun buildPostBody(body: String): JSONObject =
        JSONObject().put("body", body)

    fun buildPinBody(messageId: Long): JSONObject =
        JSONObject().put("message_id", messageId)

    fun buildMarkBody(messageId: Long, mark: String): JSONObject =
        JSONObject().put("message_id", messageId).put("mark", mark)
}

/** Plain words for the Rooms. Pure, so the suites can hold
 *  every sentence whole. */
object RoomsWords {

    /** The one plain sentence over the Rooms face (the
     *  desktop face's own intro, carried whole). */
    const val INTRO =
        "Many voices in one room, talking as it happens. A room keeps only its " +
            "last stretch of talk — pin a line to the board to keep it."

    /** The Core's family refusal, whole (chatrooms.rs
     *  FAMILY_WORDS; the desktop face carries it verbatim). */
    const val FAMILY_WORDS =
        "A family member cannot use Rooms. The family version has no chatrooms."

    /** The three doors, in words: wire word to the line a
     *  member reads on the door. */
    val DOORS: List<Pair<String, String>> = listOf(
        "public" to "Public — anyone may walk in.",
        "members" to "Members — members walk in under their own names.",
        "invited" to "Invited — only the names on the host's list walk in.",
    )

    /** A room's door, said in words. An unknown door word is
     *  spoken as it stands — never dressed as another door. */
    fun doorWords(door: String): String = when (door.trim().lowercase()) {
        "public" -> "The door stands open to everyone."
        "members" -> "The door admits members, under their own names."
        "invited" -> "The door admits only the invited."
        else -> "The door stands as its host set it."
    }

    /** Slow mode, whole (the desktop heart's own sentence). */
    fun slowWords(slowSeconds: Long): String =
        if (slowSeconds > 0) {
            "Slow mode stands: one line every $slowSeconds seconds."
        } else {
            "No slow mode stands in this room."
        }

    /** The costume sentence, whole (the desktop heart's own
     *  words). */
    fun trollWords(allowTrolls: Boolean): String =
        if (allowTrolls) {
            "Troll costumes are allowed in this room."
        } else {
            "No troll costumes in this room — everyone stands under a name."
        }

    /** The kept stretch, in words. */
    fun keptWords(keptStretch: Int): String =
        "This room keeps only its last $keptStretch lines. Pin a line to the board to keep it."

    /** Standing in the room, in words. */
    fun standingWords(count: Int): String = when (count) {
        0 -> "No one stands here yet."
        1 -> "1 person standing here."
        else -> "$count people standing here."
    }
}

/** The Rooms door's guard, on the DirectoryDoor precedent:
 *  the panel stands only where the family version lets it —
 *  and the family version has no Rooms at all (space 10
 *  ABSENT). The Core's refusal is the backstop, carried
 *  whole in [RoomsWords.FAMILY_WORDS]. */
object RoomsDoor {
    /** The door stands for a grown-up, and only a grown-up:
     *  for a kid the space is ABSENT in FamilyMode, so the
     *  grid shows plain lattice and no tap ever lands here —
     *  the same double guard the directory door keeps. */
    fun stands(isKid: Boolean): Boolean = !isKid

    /** Rooms' canonical space (THIRTY-THREE.md), absent in
     *  the family version (KIDS-MODE §2). */
    const val SPACE = 10
}
