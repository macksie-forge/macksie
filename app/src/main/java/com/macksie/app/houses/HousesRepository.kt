package com.macksie.app.houses

import com.macksie.app.auth.SessionManager
import com.macksie.app.meetings.MeetingDoor
import com.macksie.app.meetings.MeetingsWire
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder

/**
 * The Houses' roads on the home Core (MEETINGS-AND-WORK.md
 * §4.5, slice W3): my houses, the making of a house, its
 * people, and its morning room's door. Every road rides the
 * member session like every other room's repository. A
 * refusal arrives in the Core's own plain words and is
 * carried back whole — the screens show the sentence as-is.
 *
 * The house's other furniture rides its own rooms' roads:
 * the board section and the records on the work roads, the
 * drawer on the papers roads, the money face on the ledger
 * roads — the house screen asks each of those repositories
 * with this house's id.
 *
 * Family accounts are refused on every road by the Core
 * with one plain sentence ([HousesWords.FAMILY_SENTENCE]);
 * the app hides the houses' door wherever /me names the
 * family standing, and shows the sentence whole where it
 * does not.
 */
class HousesRepository(
    private val sessionManager: SessionManager,
    private val baseUrl: String,
) {
    /** My houses: the ones I hold, and the ones I am a hand
     *  in. */
    suspend fun houses(): List<House> {
        val (root, bare) = HousesWire.splitRoot(requestText("GET", "/api/v1/houses", null))
        return HousesWire.parseHouseList(root, bare)
    }

    /** Found a house under a name. I stand as its owner,
     *  with no hands yet. */
    suspend fun create(name: String): House =
        HousesWire.parseHouseAnswer(
            request("POST", "/api/v1/houses", HousesWire.buildCreateBody(name)),
        )

    /** One house whole. A house I do not stand in answers
     *  as if it were not there — the Core's refusal is
     *  shown whole. */
    suspend fun house(id: String): House =
        HousesWire.parseHouseAnswer(request("GET", "/api/v1/houses/${enc(id)}", null))

    /** Name a hand of this house, or let one go. The
     *  owner's act alone; the member's name is typed
     *  words — no member picker stands in the tree, and a
     *  wrong name refuses in the Core's plain words. */
    suspend fun setHand(id: String, member: String, action: String): House =
        HousesWire.parseHouseAnswer(
            request(
                "POST", "/api/v1/houses/${enc(id)}/hands",
                HousesWire.buildHandBody(member, action),
            ),
        )

    /** The house's morning room: the house's ONE standing
     *  meeting room. The first call stands it up; later
     *  calls answer the same room. The answer is the
     *  meetings door, with the house's id on it — the room
     *  itself is entered through the meetings faces. */
    suspend fun houseRoom(id: String): MeetingDoor =
        MeetingsWire.parseDoor(
            request("POST", "/api/v1/houses/${enc(id)}/room", JSONObject()),
        )

    /** My family standing, as /accounts/me speaks it — true
     *  or false when the shape names it, null when it does
     *  not (the houses' door then stands, and the Core's
     *  own family sentence governs every road). */
    suspend fun meIsFamily(): Boolean? {
        val json = request("GET", "/api/v1/accounts/me", null)
        return when {
            !json.isNull("is_family") -> json.optBoolean("is_family")
            !json.isNull("family") -> json.optBoolean("family")
            else -> null
        }
    }

    private fun enc(value: String): String = URLEncoder.encode(value, "UTF-8")

    private suspend fun request(method: String, path: String, body: JSONObject?): JSONObject {
        val text = requestText(method, path, body)
        val trimmed = text.trim()
        return when {
            trimmed.isBlank() -> JSONObject()
            trimmed.startsWith("[") -> JSONObject().put("houses", org.json.JSONArray(trimmed))
            else -> JSONObject(trimmed)
        }
    }

    private suspend fun requestText(method: String, path: String, payload: JSONObject?): String =
        withContext(Dispatchers.IO) {
            val session = sessionManager.current()
                ?: throw IOException("No session.")
            val connection =
                (URL(baseUrl.trimEnd('/') + path).openConnection() as HttpURLConnection).apply {
                    requestMethod = method
                    connectTimeout = 10_000
                    readTimeout = 15_000
                    setRequestProperty("Authorization", "Bearer ${session.tokens.accessToken}")
                    if (payload != null) {
                        doOutput = true
                        setRequestProperty("Content-Type", "application/json")
                    }
                }
            try {
                if (payload != null) {
                    connection.outputStream.use {
                        it.write(payload.toString().toByteArray(Charsets.UTF_8))
                    }
                }
                val status = connection.responseCode
                val text = (if (status in 200..299) connection.inputStream else connection.errorStream)
                    ?.readBytes()?.toString(Charsets.UTF_8) ?: ""
                if (status !in 200..299) {
                    // The Core's refusal is a plain sentence — in
                    // an `error` field when the answer is JSON, or
                    // the whole body when it is not. Either way it
                    // is carried back whole and shown as-is.
                    val sentence = runCatching { JSONObject(text.trim()) }
                        .getOrNull()?.optString("error")?.ifBlank { null }
                        ?: text.trim().ifBlank { "The server said no." }
                    throw IOException(sentence)
                }
                text.ifBlank { "{}" }
            } finally {
                connection.disconnect()
            }
        }
}
