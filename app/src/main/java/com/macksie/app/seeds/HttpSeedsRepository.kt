package com.macksie.app.seeds

import com.macksie.app.auth.SessionManager
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder

/**
 * The seeds service over plain HTTP. No client library: at three
 * endpoints, HttpURLConnection and org.json are the whole need.
 *
 * Identity is the member's own session (SEEDING.md §8, closed): every
 * request carries the access token from [SessionManager] — which
 * refreshes it when needed — and no member name travels in paths or
 * bodies. The server resolves who is asking from the token and only
 * ever shows a member their own seeds.
 */
class HttpSeedsRepository(
    private val baseUrl: String,
    private val sessionManager: SessionManager,
) : SeedsRepository {

    override suspend fun entryState(): EntryState {
        val json = get("/api/v1/seeds/entry-state")
        return EntryState.fromWire(json.getString("state"))
    }

    override suspend fun pendingSeeds(): List<Seed> {
        val json = try {
            get("/api/v1/seeds/pending")
        } catch (error: HttpFailure) {
            if (error.code == 404) return emptyList()
            throw error
        }
        val seeds = json.getJSONArray("seeds")
        return List(seeds.length()) { index -> parseSeed(seeds.getJSONObject(index)) }
    }

    override suspend fun answer(
        seedId: String,
        kind: AnswerKind,
        body: String,
    ): AnswerOutcome {
        val payload = JSONObject()
            .put("kind", kind.name.lowercase())
            .put("body", body)
        val json = post("/api/v1/seeds/${seedId.urlEncode()}/answer", payload)
        val boardsJson = json.getJSONArray("boards")
        val boards = List(boardsJson.length()) { index ->
            val board = boardsJson.getJSONObject(index)
            SeedBoard(
                gift = Gift.fromWire(board.getString("gift"))
                    ?: error("Unknown gift in board"),
                topicId = board.getString("topic_id"),
            )
        }
        val placement = json.optJSONObject("set")
            ?.takeIf { !it.isNull("placement") }
            ?.getJSONObject("placement")
            ?.let { parsePlacement(it) }
        return AnswerOutcome(
            state = EntryState.fromWire(json.getString("state")),
            answered = json.getInt("answered"),
            total = json.getInt("total"),
            boards = boards,
            placement = placement,
        )
    }

    override suspend fun placement(): Placement? {
        val json = get("/api/v1/seeds/entry-state")
        if (json.isNull("placement")) return null
        return parsePlacement(json.getJSONObject("placement"))
    }

    private fun parsePlacement(json: JSONObject): Placement {
        val leaningJson = json.getJSONArray("leaning")
        val spacesJson = json.getJSONArray("first_spaces")
        return Placement(
            leaning = List(leaningJson.length()) { leaningJson.getString(it) },
            firstSpaces = List(spacesJson.length()) { spacesJson.getInt(it) },
            centreShade = json.getString("centre_shade"),
            sentence = json.getString("sentence"),
        )
    }

    private fun parseSeed(json: JSONObject): Seed {
        val answerJson = if (json.isNull("answer")) null else json.getJSONObject("answer")
        return Seed(
            seedId = json.getString("seed_id"),
            gift = Gift.fromWire(json.getString("gift")) ?: error("Unknown gift in seed"),
            declaration = json.getString("declaration"),
            question = json.getString("question"),
            answer = answerJson?.let {
                SeedAnswer(
                    kind = AnswerKind.fromWire(it.getString("kind")) ?: AnswerKind.TEXT,
                    body = it.getString("body"),
                    answeredAtMillis = it.getLong("answered_at_unix") * 1000,
                )
            },
        )
    }

    private suspend fun get(path: String): JSONObject =
        request("GET", path, null)

    private suspend fun post(path: String, payload: JSONObject): JSONObject =
        request("POST", path, payload)

    private suspend fun request(method: String, path: String, payload: JSONObject?): JSONObject {
        val session = sessionManager.current()
            ?: throw HttpFailure(401, "There is no session to speak with.")
        return withContext(Dispatchers.IO) {
            val connection = URL(baseUrl.trimEnd('/') + path)
                .openConnection() as HttpURLConnection
            try {
                connection.requestMethod = method
                connection.connectTimeout = 10_000
                connection.readTimeout = 10_000
                connection.setRequestProperty(
                    "Authorization",
                    "Bearer ${session.tokens.accessToken}",
                )
                if (payload != null) {
                    connection.doOutput = true
                    connection.setRequestProperty("Content-Type", "application/json")
                    connection.outputStream.use { stream ->
                        stream.write(payload.toString().toByteArray(Charsets.UTF_8))
                    }
                }
                val code = connection.responseCode
                val text = (
                    if (code in 200..299) connection.inputStream else connection.errorStream
                    )?.bufferedReader()?.readText().orEmpty()
                if (code !in 200..299) {
                    val message = runCatching {
                        JSONObject(text).optString("error")
                    }.getOrNull()?.takeIf { it.isNotBlank() }
                        ?: "The seeds service answered $code."
                    throw HttpFailure(code, message)
                }
                JSONObject(text)
            } finally {
                connection.disconnect()
            }
        }
    }

    private fun String.urlEncode(): String =
        URLEncoder.encode(this, Charsets.UTF_8.name()).replace("+", "%20")

    class HttpFailure(val code: Int, message: String) : Exception(message)
}
