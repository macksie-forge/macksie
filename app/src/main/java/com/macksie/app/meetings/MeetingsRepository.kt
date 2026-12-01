package com.macksie.app.meetings

import com.macksie.app.auth.SessionManager
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder

/**
 * The meetings roads on the home Core (MEETINGS-AND-WORK.md §7,
 * slice M1): the doors, the thread, the join, the hand, the
 * host's acts, and the leave. Every road rides the member
 * session like every other room's repository. A refusal arrives
 * in the Core's own plain words and is carried back whole — the
 * screens show the sentence as-is, never a translation of it.
 */
class MeetingsRepository(
    private val sessionManager: SessionManager,
    private val baseUrl: String,
) {
    /** Every door that stands for me. */
    suspend fun meetings(): List<MeetingDoor> =
        MeetingsWire.parseDoorList(request("GET", "/api/v1/meetings", null))

    /** Open a new room. Unknown member names refuse with the
     *  Core's plain sentence, which the caller shows verbatim.
     *  [placement] is the maker's choice (hearth | relay);
     *  [sealed] rides only when spoken — unspoken, the Core's
     *  placement default stands. */
    suspend fun create(
        name: String,
        members: List<String>,
        persistent: Boolean,
        scheduledAt: Long?,
        cap: Int?,
        placement: String = "hearth",
        sealed: Boolean? = null,
    ): MeetingDoor = MeetingsWire.parseDoor(
        request(
            "POST", "/api/v1/meetings",
            MeetingsWire.buildCreateBody(name, members, persistent, scheduledAt, cap, placement, sealed),
        ),
    )

    /** Move a room between the house and the relay — the host's
     *  act alone. The answer is the room's door as it now
     *  stands; a refusal is the Core's plain sentence, thrown
     *  whole. The caller re-reads the door after a move. */
    suspend fun move(id: String, to: String): MeetingDoor =
        MeetingsWire.parseDoor(
            request("POST", "/api/v1/meetings/${enc(id)}/move", MeetingsWire.buildMoveBody(to)),
        )

    /** One room whole: its door and its thread. */
    suspend fun room(id: String): MeetingRoom =
        MeetingsWire.parseRoom(request("GET", "/api/v1/meetings/${enc(id)}", null))

    /** Speak in a room's thread. The thread is the written
     *  memory of the meeting (§2.3) — words by people. */
    suspend fun post(id: String, body: String) {
        request("POST", "/api/v1/meetings/${enc(id)}/posts", JSONObject().put("body", body))
    }

    /** Ask to enter. The answer carries the media house's
     *  address, my token, the seal, and my standing. A full
     *  room, a down media house, or the family gate refuses
     *  with a plain sentence, thrown whole. */
    suspend fun join(id: String): JoinAnswer =
        MeetingsWire.parseJoin(request("POST", "/api/v1/meetings/${enc(id)}/join", JSONObject()))

    /** Raise or lower my hand — the speaker queue is the
     *  meeting's fairness machine (§2.2). */
    suspend fun hand(id: String, up: Boolean) {
        request("POST", "/api/v1/meetings/${enc(id)}/hand", JSONObject().put("up", up))
    }

    /** A host act upon a member: stage | floor | voice |
     *  unvoice | mute | remove | pass_host. Host acts are
     *  visible in the room — the Core writes them to
     *  the thread as system lines. */
    suspend fun host(id: String, action: String, member: String) {
        request(
            "POST", "/api/v1/meetings/${enc(id)}/host",
            JSONObject().put("action", action).put("member", member),
        )
    }

    /** Leave the meeting. The room — and its thread — remain. */
    suspend fun leave(id: String) {
        request("POST", "/api/v1/meetings/${enc(id)}/leave", JSONObject())
    }

    // -- GO LIVE (slice M2, §3) --------------------------------

    /** Every live that stands for me, on-air first. Ended
     *  lives stand here as records, for those who may see
     *  them. */
    suspend fun lives(): List<LiveDoor> =
        LivesWire.parseLiveList(request("GET", "/api/v1/lives", null))

    /** Start a live. A family member's start refuses with the
     *  Core's own sentence, shown verbatim — the app invents
     *  no rule of its own here. */
    suspend fun createLive(title: String, door: String, members: List<String>): LiveDoor =
        LivesWire.parseLive(
            request("POST", "/api/v1/lives", LivesWire.buildCreateLiveBody(title, door, members)),
        )

    /** One live whole: its door and its thread. A live I may
     *  not see answers as if it were not there. */
    suspend fun live(id: String): LiveRoom =
        LivesWire.parseLiveRoom(request("GET", "/api/v1/lives/${enc(id)}", null))

    /** Speak in a live's thread. */
    suspend fun postLive(id: String, body: String) {
        request("POST", "/api/v1/lives/${enc(id)}/posts", LivesWire.buildLivePostBody(body))
    }

    /** Set my mark on a live — one mark, changeable; the
     *  answer carries the mark now standing and the counts. */
    suspend fun markLive(id: String, mark: String): MarkAnswer =
        LivesWire.parseMarkAnswer(
            request("POST", "/api/v1/lives/${enc(id)}/marks", LivesWire.buildMarkBody(mark)),
        )

    /** Enter a live: on the stage (its named members alone,
     *  with publish in the grant) or as a watcher (subscribe
     *  only). An ended live refuses in plain words. */
    suspend fun joinLive(id: String, role: String): JoinAnswer =
        LivesWire.parseLiveJoin(
            request("POST", "/api/v1/lives/${enc(id)}/join", LivesWire.buildLiveJoinBody(role)),
            role,
        )

    /** A host act on a live: pull_up | drop upon a member, or
     *  end — which carries no member, by the contract. */
    suspend fun hostLive(id: String, action: String, member: String? = null) {
        request(
            "POST", "/api/v1/lives/${enc(id)}/host",
            LivesWire.buildLiveHostBody(action, member),
        )
    }

    /** My family standing, as /accounts/me speaks it — true or
     *  false when the shape names it, null when it does not
     *  (the start act then stands, and the Core's own refusal
     *  sentence governs family starts). */
    suspend fun meIsFamily(): Boolean? {
        val json = request("GET", "/api/v1/accounts/me", null)
        return when {
            !json.isNull("is_family") -> json.optBoolean("is_family")
            !json.isNull("family") -> json.optBoolean("family")
            else -> null
        }
    }

    private fun enc(value: String): String = URLEncoder.encode(value, "UTF-8")

    private suspend fun request(method: String, path: String, body: JSONObject?): JSONObject =
        withContext(Dispatchers.IO) {
            val session = sessionManager.current()
                ?: throw IOException("No session.")
            val connection =
                (URL(baseUrl.trimEnd('/') + path).openConnection() as HttpURLConnection).apply {
                    requestMethod = method
                    connectTimeout = 10_000
                    readTimeout = 15_000
                    setRequestProperty("Authorization", "Bearer ${session.tokens.accessToken}")
                    if (body != null) {
                        doOutput = true
                        setRequestProperty("Content-Type", "application/json")
                    }
                }
            try {
                if (body != null) {
                    connection.outputStream.use {
                        it.write(body.toString().toByteArray(Charsets.UTF_8))
                    }
                }
                val status = connection.responseCode
                val text = (if (status in 200..299) connection.inputStream else connection.errorStream)
                    ?.readBytes()?.toString(Charsets.UTF_8) ?: ""
                val trimmed = text.trim()
                val json = when {
                    trimmed.isBlank() -> JSONObject()
                    trimmed.startsWith("[") -> JSONObject().put(
                        if (path.startsWith("/api/v1/lives")) "lives" else "meetings",
                        JSONArray(trimmed),
                    )
                    else -> JSONObject(trimmed)
                }
                if (status !in 200..299) {
                    // The Core's refusal is a plain sentence — in
                    // an `error` field when the answer is JSON, or
                    // the whole body when it is not. Either way it
                    // is carried back whole and shown as-is.
                    val sentence = json.optString("error").ifBlank {
                        json.optString("message")
                    }.ifBlank { trimmed }.ifBlank { "The server said no." }
                    throw IOException(sentence)
                }
                json
            } finally {
                connection.disconnect()
            }
        }
}
