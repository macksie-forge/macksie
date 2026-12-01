package com.macksie.app.meetings

import org.json.JSONObject
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/**
 * The meetings wire (MEETINGS-AND-WORK.md §§1–2, slice M1): a
 * meeting is a room in Talk with a door — a name, a host, named
 * members, a placement, a cap, a seal, and its thread. Parsed
 * null-tolerantly in the house pattern: the Core was built to
 * the same contract, so every parser takes the contract's shape
 * first and shrugs at the rest — a missing field is an empty
 * one, never a crash.
 */

/** One room's door, as GET /api/v1/meetings speaks it. */
data class MeetingDoor(
    val id: String,
    val name: String,
    val host: String,
    val members: List<String>,
    /** "hearth" this slice; the word rides the wire as-is. */
    val placement: String,
    val cap: Int,
    val sealed: Boolean,
    val persistent: Boolean,
    /** Unix seconds, when an hour stands on the door. */
    val scheduledAt: Long?,
    /** How many are here now, when the Core knows. */
    val present: Int?,
    /** Names standing on the stage. */
    val stage: List<String>,
    /** Names with a hand up, in the order they rose. */
    val hands: List<String>,
    /** The house this room is the morning room of (W3,
     *  §4.5), when it is one; null on every other door. */
    val houseId: String? = null,
)

/** One line of a room's thread: a member's words, or the house
 *  speaking (a host act, a door change) — [system] tells them
 *  apart, and the room screen renders them apart. */
data class MeetingPost(
    val author: String,
    val body: String,
    /** Unix seconds. */
    val at: Long,
    val system: Boolean,
)

/** A room whole: its door, and its thread. */
data class MeetingRoom(
    val door: MeetingDoor,
    val posts: List<MeetingPost>,
)

/** The join road's answer: where the media house stands, the
 *  short-lived token the Core minted for me, the seal and its
 *  key, and my standing — on the stage, given the voice, or on
 *  the floor. */
data class JoinAnswer(
    val url: String,
    val token: String,
    val sealed: Boolean,
    /** Base64, when the room is sealed; null when it is not. */
    val e2eeKey: String?,
    val stage: Boolean,
    val voice: Boolean,
)

object MeetingsWire {

    private fun str(json: JSONObject, vararg keys: String): String {
        for (key in keys) {
            if (!json.isNull(key)) {
                val value = json.optString(key)
                if (value.isNotBlank()) return value
            }
        }
        return ""
    }

    private fun names(json: JSONObject, key: String): List<String> {
        val out = mutableListOf<String>()
        val array = json.optJSONArray(key) ?: return out
        for (i in 0 until array.length()) {
            array.optString(i).takeIf { it.isNotBlank() }?.let { out += it }
        }
        return out
    }

    /** A standing may ride as a plain yes/no, or as the list of
     *  names holding it (my name in the list is my yes). */
    private fun standing(json: JSONObject, key: String, me: String?): Boolean {
        if (!json.isNull(key)) {
            val array = json.optJSONArray(key)
            if (array != null) {
                if (me == null) return array.length() > 0
                for (i in 0 until array.length()) {
                    if (array.optString(i) == me) return true
                }
                return false
            }
            return json.optBoolean(key, false)
        }
        return false
    }

    fun parseDoor(json: JSONObject): MeetingDoor = MeetingDoor(
        id = str(json, "id"),
        name = str(json, "name"),
        host = str(json, "host"),
        members = names(json, "members"),
        placement = str(json, "placement").ifBlank { "hearth" },
        cap = json.optInt("cap"),
        sealed = json.optBoolean("sealed", false),
        persistent = json.optBoolean("persistent", false),
        scheduledAt = if (json.isNull("scheduled_at")) null else json.optLong("scheduled_at").takeIf { it > 0 },
        present = if (json.isNull("present")) null else json.optInt("present"),
        stage = names(json, "stage"),
        hands = names(json, "hands"),
        houseId = if (json.isNull("house_id")) null
        else json.optString("house_id").takeIf { it.isNotBlank() },
    )

    /** The doors list: an object holding `meetings`, or a bare
     *  array — the house accepts both, as the shops taught it. */
    fun parseDoorList(json: JSONObject): List<MeetingDoor> {
        val array = json.optJSONArray("meetings") ?: return emptyList()
        val out = mutableListOf<MeetingDoor>()
        for (i in 0 until array.length()) {
            array.optJSONObject(i)?.let { out += parseDoor(it) }
        }
        return out
    }

    fun parsePost(json: JSONObject): MeetingPost = MeetingPost(
        author = str(json, "author"),
        body = str(json, "body"),
        at = json.optLong("at"),
        system = json.optBoolean("system", false),
    )

    fun parseRoom(json: JSONObject): MeetingRoom {
        val posts = mutableListOf<MeetingPost>()
        val array = json.optJSONArray("posts")
        if (array != null) {
            for (i in 0 until array.length()) {
                array.optJSONObject(i)?.let { posts += parsePost(it) }
            }
        }
        return MeetingRoom(door = parseDoor(json), posts = posts)
    }

    fun parseJoin(json: JSONObject, me: String? = null): JoinAnswer = JoinAnswer(
        url = str(json, "url"),
        token = str(json, "token"),
        sealed = json.optBoolean("sealed", false),
        e2eeKey = if (json.isNull("e2ee_key")) null else json.optString("e2ee_key").takeIf { it.isNotBlank() },
        stage = standing(json, "stage", me),
        voice = standing(json, "voice", me),
    )

    /** The create road's body (M2): the room's name and members,
     *  its placement in the Core's own words, and the seal —
     *  [sealed] rides only when the maker speaks it; a silent
     *  seal lets the Core's placement default stand (hearth
     *  sealed, relay open). */
    fun buildCreateBody(
        name: String,
        members: List<String>,
        persistent: Boolean,
        scheduledAt: Long?,
        cap: Int?,
        placement: String,
        sealed: Boolean?,
    ): JSONObject {
        val payload = JSONObject()
            .put("name", name)
            .put("members", org.json.JSONArray(members))
            .put("persistent", persistent)
            .put("placement", placement)
        if (scheduledAt != null) payload.put("scheduled_at", scheduledAt)
        if (cap != null) payload.put("cap", cap)
        if (sealed != null) payload.put("sealed", sealed)
        return payload
    }

    /** The move road's body: where the room is to stand. */
    fun buildMoveBody(to: String): JSONObject = JSONObject().put("to", to)
}

/** The meetings' plain words: the door line, spoken the way the
 *  door itself speaks it — placement, seal, cap, the hour, and
 *  how many are here now, each only when it is true or known. */
object MeetingWords {

    private val hourFormat = SimpleDateFormat("EEE d MMM, HH:mm", Locale.UK)

    fun hourWords(unixSeconds: Long): String = hourFormat.format(Date(unixSeconds * 1000))

    fun doorLine(door: MeetingDoor): String {
        val parts = mutableListOf<String>()
        parts += door.placement.uppercase(Locale.UK)
        if (door.sealed) parts += "SEALED"
        if (door.cap > 0) parts += "up to ${door.cap} present"
        door.scheduledAt?.let { parts += "at ${hourWords(it)}" }
        door.present?.let { parts += "$it here now" }
        if (door.persistent) parts += "a standing room"
        return parts.joinToString(" · ")
    }

    /** The placement choice, in plain words (M2): where a room
     *  stands is the maker's to say, in words a person uses. */
    fun placementWords(placement: String): String = when (placement) {
        "relay" -> "On the kingdom's relay"
        else -> "In this house"
    }

    /** The relay truth, printed at the placement choice and on
     *  every relay room's door (§1.4): the relay is a forwarder
     *  that can see, and the door says so. */
    const val RELAY_TRUTH: String =
        "This room stands on the kingdom's relay. The relay carries it and can see it."
}

// ---------------------------------------------------------------------------
// GO LIVE (slice M2, §3): a stage with the doors open. One member
// speaks; a crowd watches. The crowd's voice is the Ten Marks and
// the thread — never open microphones. Lives stand on the relay.
// ---------------------------------------------------------------------------

/** One live's door, as GET /api/v1/lives speaks it. [watchers]
 *  is null when the Core does not count them; [cap] is the
 *  honest ceiling the door shows (200). */
data class LiveDoor(
    val id: String,
    val host: String,
    val title: String,
    /** public | members | invited */
    val door: String,
    val members: List<String>,
    val stage: List<String>,
    /** The Ten Marks, counted: kind -> how many stand on it. */
    val marks: Map<String, Int>,
    val watchers: Int?,
    val cap: Int,
    val startedAt: Long?,
    val endedAt: Long?,
    val onAir: Boolean,
)

/** A live whole: its door, and its thread. */
data class LiveRoom(
    val door: LiveDoor,
    val posts: List<MeetingPost>,
)

/** The marks road's answer: the mark now standing for me, and
 *  the whole count after it landed. */
data class MarkAnswer(
    val placed: String?,
    val counts: Map<String, Int>,
)

object LivesWire {

    /** The Ten Marks, in the Core's order. */
    val MARKS: List<String> = listOf(
        "rise", "sink", "witness", "protect", "flag",
        "dispute", "appeal", "validate", "quarantine", "redeem",
    )

    private fun str(json: JSONObject, vararg keys: String): String {
        for (key in keys) {
            if (!json.isNull(key)) {
                val value = json.optString(key)
                if (value.isNotBlank()) return value
            }
        }
        return ""
    }

    private fun names(json: JSONObject, key: String): List<String> {
        val out = mutableListOf<String>()
        val array = json.optJSONArray(key) ?: return out
        for (i in 0 until array.length()) {
            array.optString(i).takeIf { it.isNotBlank() }?.let { out += it }
        }
        return out
    }

    private fun counts(json: JSONObject): Map<String, Int> {
        val marks = json.optJSONObject("marks") ?: json.optJSONObject("counts")
            ?: return emptyMap()
        val out = mutableMapOf<String, Int>()
        for (kind in MARKS) {
            if (!marks.isNull(kind)) out[kind] = marks.optInt(kind)
        }
        // A kind the house does not know yet still counts.
        val keys = marks.keys()
        while (keys.hasNext()) {
            val key = keys.next()
            if (key !in out && !marks.isNull(key)) out[key] = marks.optInt(key)
        }
        return out
    }

    fun parseLive(json: JSONObject): LiveDoor = LiveDoor(
        id = str(json, "id"),
        host = str(json, "host"),
        title = str(json, "title"),
        door = str(json, "door").ifBlank { "public" },
        members = names(json, "members"),
        stage = names(json, "stage"),
        marks = counts(json),
        watchers = if (json.isNull("watchers")) null else json.optInt("watchers"),
        cap = if (json.isNull("cap")) 200 else json.optInt("cap"),
        startedAt = if (json.isNull("started_at")) null else json.optLong("started_at").takeIf { it > 0 },
        endedAt = if (json.isNull("ended_at")) null else json.optLong("ended_at").takeIf { it > 0 },
        onAir = json.optBoolean("on_air", false),
    )

    /** The lives list: an object holding `lives`, on-air first
     *  as the Core speaks them (the order is kept). */
    fun parseLiveList(json: JSONObject): List<LiveDoor> {
        val array = json.optJSONArray("lives") ?: return emptyList()
        val out = mutableListOf<LiveDoor>()
        for (i in 0 until array.length()) {
            array.optJSONObject(i)?.let { out += parseLive(it) }
        }
        return out
    }

    fun parseLiveRoom(json: JSONObject): LiveRoom {
        val posts = mutableListOf<MeetingPost>()
        val array = json.optJSONArray("posts")
        if (array != null) {
            for (i in 0 until array.length()) {
                array.optJSONObject(i)?.let { posts += MeetingsWire.parsePost(it) }
            }
        }
        return LiveRoom(door = parseLive(json), posts = posts)
    }

    /** The join road's answer is only {url, token}: the role I
     *  asked for is my standing — the stage publishes, a watcher
     *  subscribes and publishes nothing. Fed whole to the same
     *  MeetingEngine the meetings use. */
    fun parseLiveJoin(json: JSONObject, role: String): JoinAnswer = JoinAnswer(
        url = str(json, "url"),
        token = str(json, "token"),
        sealed = false,
        e2eeKey = null,
        stage = role == "stage",
        voice = role == "stage",
    )

    fun parseMarkAnswer(json: JSONObject): MarkAnswer = MarkAnswer(
        placed = if (json.isNull("placed")) null
        else json.optString("placed").takeIf { it.isNotBlank() },
        counts = counts(json),
    )

    /** The start road's body: a title, a door in the Core's
     *  words, and — for an invited door — the named members. */
    fun buildCreateLiveBody(title: String, door: String, members: List<String>): JSONObject {
        val payload = JSONObject()
            .put("title", title)
            .put("door", door)
        if (door == "invited") payload.put("members", org.json.JSONArray(members))
        return payload
    }

    fun buildLiveJoinBody(role: String): JSONObject = JSONObject().put("role", role)

    fun buildLivePostBody(body: String): JSONObject = JSONObject().put("body", body)

    fun buildMarkBody(mark: String): JSONObject = JSONObject().put("mark", mark)

    /** A host act on a live. `end` carries NO member — the
     *  field stays absent, by the contract's own word. */
    fun buildLiveHostBody(action: String, member: String?): JSONObject {
        val payload = JSONObject().put("action", action)
        if (action != "end" && member != null) payload.put("member", member)
        return payload
    }
}

/** The lives' plain words. */
object LiveWords {

    /** The door choice, in plain words. */
    fun doorWords(door: String): String = when (door) {
        "members" -> "Members of the kingdom"
        "invited" -> "Invited only"
        else -> "Open to all"
    }

    fun doorLine(live: LiveDoor): String {
        val parts = mutableListOf<String>()
        parts += if (live.onAir) "ON AIR" else "ENDED"
        parts += doorWords(live.door)
        parts += "host: ${live.host}"
        if (live.onAir) {
            live.watchers?.let { parts += "$it watching" }
            parts += "of ${live.cap}"
        }
        return parts.joinToString(" · ")
    }
}
