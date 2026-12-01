package com.macksie.app.places

import com.macksie.app.auth.SessionManager
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder

/** The places roads over the member session (Planner pattern).
 *  Place ids ride the path with their colons standing, as the
 *  Core's own wire tests speak them. */
class HttpPlacesRepository(
    private val sessionManager: SessionManager,
    private val baseUrl: String,
) : PlacesRepository {

    override suspend fun tree(from: String): PlaceTree =
        PlacesWire.parseTree(request("GET", "/api/v1/places/tree?from=${enc(from)}", null))

    override suspend fun room(placeId: String): PlaceRoom =
        PlacesWire.parseRoom(request("GET", "/api/v1/places/${enc(placeId)}", null))

    override suspend fun mine(): MyPlaces =
        PlacesWire.parseMine(request("GET", "/api/v1/places/mine", null))

    override suspend fun declareHome(placeId: String): DeclareAnswer =
        PlacesWire.parseDeclareAnswer(
            request("POST", "/api/v1/places/declare", PlacesWire.buildDeclareBody(placeId)),
        )

    override suspend fun board(placeId: String): PlaceBoard =
        PlacesWire.parseBoard(request("GET", "/api/v1/places/${enc(placeId)}/board", null))

    override suspend fun postToBoard(placeId: String, body: String): PlacePost =
        PlacesWire.parsePost(
            request(
                "POST",
                "/api/v1/places/${enc(placeId)}/board",
                PlacesWire.buildBoardPostBody(body),
            ),
        )

    override suspend fun petitions(): List<Petition> =
        PlacesWire.parsePetitions(request("GET", "/api/v1/places/petitions", null))

    override suspend fun propose(name: String, parentId: String): Petition =
        PlacesWire.parsePetition(
            request("POST", "/api/v1/places/petitions", PlacesWire.buildProposeBody(name, parentId)),
        )

    override suspend fun decide(id: Long, place: Boolean, words: String): Petition =
        PlacesWire.parsePetition(
            request(
                "POST",
                "/api/v1/places/petitions/decide",
                PlacesWire.buildDecideBody(id, place, words),
            ),
        )

    override suspend fun volunteer(placeId: String, stand: Boolean): PlaceChapter =
        PlacesWire.parseChapter(
            request(
                "POST",
                "/api/v1/places/${enc(placeId)}/chapter/volunteer",
                PlacesWire.buildStandBody(stand),
            ),
        )

    override suspend fun standAsSteward(placeId: String, stand: Boolean): PlaceChapter =
        PlacesWire.parseChapter(
            request(
                "POST",
                "/api/v1/places/${enc(placeId)}/chapter/steward",
                PlacesWire.buildStandBody(stand),
            ),
        )

    override suspend fun setWelcome(placeId: String, words: String): PlaceChapter =
        PlacesWire.parseChapter(
            request(
                "POST",
                "/api/v1/places/${enc(placeId)}/chapter/welcome",
                PlacesWire.buildWelcomeBody(words),
            ),
        )

    override suspend fun pinPost(placeId: String, postId: String, pinned: Boolean): PlaceChapter =
        PlacesWire.parseChapter(
            request(
                "POST",
                "/api/v1/places/${enc(placeId)}/chapter/pin",
                PlacesWire.buildPinBody(postId, pinned),
            ),
        )

    override suspend fun seatDuty(placeId: String, member: String, seat: Boolean): PlaceChapter =
        PlacesWire.parseChapter(
            request(
                "POST",
                "/api/v1/places/${enc(placeId)}/chapter/duty",
                PlacesWire.buildDutyBody(member, seat),
            ),
        )

    /** URL-encode, keeping the place id's colons standing. */
    private fun enc(value: String): String =
        URLEncoder.encode(value, "UTF-8").replace("%3A", ":").replace("+", "%20")

    private suspend fun request(method: String, path: String, body: JSONObject?): JSONObject =
        withContext(Dispatchers.IO) {
            val session = sessionManager.current() ?: throw IOException("No session.")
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
                if (status !in 200..299) {
                    val sentence = runCatching { JSONObject(text.trim()) }
                        .getOrNull()?.optString("error")?.ifBlank { null }
                        ?: text.trim().ifBlank { "The server said no." }
                    throw IOException(sentence)
                }
                val trimmed = text.trim()
                if (trimmed.isBlank()) JSONObject() else JSONObject(trimmed)
            } finally {
                connection.disconnect()
            }
        }
}
