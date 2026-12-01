package com.macksie.app.location

import com.macksie.app.auth.SessionManager
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL

/** One position: where, how sure, and when (unix seconds). */
data class PositionFix(
    val lat: Double,
    val lon: Double,
    val accuracyM: Double,
    val atSeconds: Long,
)

/** A circle member's standing fix, with their name on it. */
data class CirclePerson(
    val name: String,
    val fix: PositionFix,
)

/** The member's own location standing, as the Core tells it:
 *  the switch, the kept fix (only ever present while the switch
 *  stands on), and the names of the whole circle — everyone who
 *  can see the member while they share. */
data class LocationMe(
    val sharing: Boolean,
    val position: PositionFix?,
    val visibleTo: List<String>,
)

/**
 * The Sentry's road home: the home Core's /api/v1/location
 * endpoints, ridden with the member's own session — the same
 * shape as the MemberRepository's road. The Core keeps the
 * consent law (nothing is accepted while the switch is off; off
 * wipes what was kept; the circle is the invite tree), and a
 * refusal comes back in the Core's own words.
 */
class LocationRepository(
    private val sessionManager: SessionManager,
    private val baseUrl: String = "http://127.0.0.1:7331",
) {
    suspend fun me(): LocationMe {
        val root = JSONObject(request("GET", "/api/v1/location/me", null))
        return LocationMe(
            sharing = root.optBoolean("sharing"),
            position = parseFix(root.optJSONObject("position")),
            visibleTo = parseNames(root.optJSONArray("visible_to")),
        )
    }

    /** The circle's standing fixes — only the members who are
     *  sharing right now appear at all. */
    suspend fun circle(): List<CirclePerson> {
        val root = JSONObject(request("GET", "/api/v1/location/circle", null))
        val people = root.optJSONArray("people") ?: return emptyList()
        return (0 until people.length()).mapNotNull { index ->
            val entry = people.optJSONObject(index) ?: return@mapNotNull null
            val fix = parseFix(entry) ?: return@mapNotNull null
            val name = entry.optString("name").takeIf { it.isNotBlank() }
                ?: return@mapNotNull null
            CirclePerson(name, fix)
        }
    }

    /** The member's own hand on the switch. Turning off wipes the
     *  kept fix on the Core in the same write. */
    suspend fun setSharing(on: Boolean): LocationMe {
        val body = request(
            "POST", "/api/v1/location/share",
            JSONObject().put("on", on).toString(),
        )
        val root = JSONObject(body)
        return LocationMe(
            sharing = root.optBoolean("sharing"),
            position = parseFix(root.optJSONObject("position")),
            // The share answer carries no circle; the standing
            // names are re-read by the next me().
            visibleTo = emptyList(),
        )
    }

    /** Offer this phone's position. The Core accepts it only
     *  while the switch stands on; a refusal (403) is the Core's
     *  word that sharing is off, and it comes back whole. */
    suspend fun publish(fix: PositionFix) {
        val payload = JSONObject()
            .put("lat", fix.lat)
            .put("lon", fix.lon)
            .put("accuracy_m", fix.accuracyM)
            .put("at", fix.atSeconds)
        request("POST", "/api/v1/location/publish", payload.toString())
    }

    private fun parseFix(json: JSONObject?): PositionFix? {
        if (json == null || !json.has("lat") || !json.has("lon")) return null
        return PositionFix(
            lat = json.optDouble("lat"),
            lon = json.optDouble("lon"),
            accuracyM = json.optDouble("accuracy_m"),
            atSeconds = json.optLong("at"),
        )
    }

    private fun parseNames(array: org.json.JSONArray?): List<String> {
        if (array == null) return emptyList()
        return (0 until array.length()).mapNotNull { index ->
            array.optString(index).takeIf { it.isNotBlank() }
        }
    }

    /** One road for every call, with the Core's refusals carried
     *  back in its own words — on a safety surface the member
     *  should meet the refusal whole, not as a status number. */
    private suspend fun request(method: String, path: String, payload: String?): String =
        withContext(Dispatchers.IO) {
            val session = sessionManager.current()
                ?: throw IllegalStateException("No session — the door is closed.")
            val connection = (URL(baseUrl + path).openConnection() as HttpURLConnection).apply {
                requestMethod = method
                connectTimeout = 10_000
                readTimeout = 15_000
                setRequestProperty("Authorization", "Bearer ${session.tokens.accessToken}")
                if (payload != null) {
                    doOutput = true
                    setRequestProperty("Content-Type", "application/json")
                }
            }
            if (payload != null) {
                connection.outputStream.use { it.write(payload.toByteArray(Charsets.UTF_8)) }
            }
            val code = connection.responseCode
            val text = (if (code in 200..299) connection.inputStream else connection.errorStream)
                ?.bufferedReader()?.use { it.readText() }.orEmpty()
            if (code !in 200..299) {
                val message = runCatching { JSONObject(text).optString("error") }
                    .getOrNull()?.takeIf { it.isNotBlank() }
                    ?: "The Core answered $code."
                throw LocationRefusal(code, message)
            }
            text
        }
}

/** A refusal from the Core, with its status kept: the sharing
 *  service stops on a 403 (the switch is off — the server's word
 *  is final), while the room shows the words. */
class LocationRefusal(val code: Int, message: String) : IllegalStateException(message)
