package com.macksie.app.game

import com.macksie.app.auth.SessionManager
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL

/**
 * The Field's roads on the home Core (GPS-GAME.md): waystones,
 * the rendezvous, and the Bloom's member read. The member's own
 * session names the actor on every road; refusals arrive in the
 * Core's plain words and are carried back whole ([GameFailure]).
 *
 * The Bloom contribution is the one anonymous road: it rides a
 * separate hand that holds NO session (the ProbeSender's
 * precedent) — nothing in a contribution can name a member, so
 * no credential may touch it.
 */
class GameRepository(
    private val sessionManager: SessionManager,
    private val baseUrl: String,
    private val bloomSecret: String,
) {
    class GameFailure(message: String) : Exception(message)

    suspend fun mine(): GameMine = GameWire.parseMine(request("GET", "/api/v1/game/mine", null))

    suspend fun plant(kind: String, note: String, fix: GameFix, dwellSeconds: Long): Stone {
        val payload = fix.toJson()
            .put("kind", kind)
            .put("note", note)
            .put("dwell_seconds", dwellSeconds)
        val answer = request("POST", "/api/v1/game/stones", payload)
        return GameWire.parseStone(answer.getJSONObject("stone"))
    }

    suspend fun near(lat: Double, lon: Double, radiusM: Double): List<StoneNear> {
        val answer = request(
            "GET",
            "/api/v1/game/stones?lat=$lat&lon=$lon&radius_m=$radiusM",
            null,
        )
        val array = answer.optJSONArray("stones") ?: return emptyList()
        return (0 until array.length()).map { GameWire.parseStoneNear(array.getJSONObject(it)) }
    }

    /** Open a stone: the fix proves the 33 paces and is never
     *  stored by the Core. Returns the signed gift. */
    suspend fun open(id: String, fix: GameFix): Stone {
        val payload = fix.toJson().put("id", id)
        val answer = request("POST", "/api/v1/game/stones/open", payload)
        return GameWire.parseStone(answer.getJSONObject("gift"))
    }

    suspend fun rendezvous(): RvView =
        GameWire.parseRv(request("GET", "/api/v1/game/rendezvous", null).optJSONObject("rendezvous"))

    suspend fun rendezvousAsk(to: String) {
        request("POST", "/api/v1/game/rendezvous/ask", JSONObject().put("to", to))
    }

    suspend fun rendezvousAnswer(yes: Boolean) {
        request("POST", "/api/v1/game/rendezvous/answer", JSONObject().put("yes", yes))
    }

    suspend fun rendezvousFix(fix: GameFix) {
        request("POST", "/api/v1/game/rendezvous/fix", fix.toJson())
    }

    suspend fun rendezvousLeave() {
        request("POST", "/api/v1/game/rendezvous/leave", JSONObject())
    }

    suspend fun bloomFlowers(lat: Double, lon: Double, radiusM: Double): List<Flower> {
        val answer = request(
            "GET",
            "/api/v1/game/bloom?lat=$lat&lon=$lon&radius_m=$radiusM",
            null,
        )
        val array = answer.optJSONArray("flowers") ?: return emptyList()
        return (0 until array.length()).map {
            val flower = array.getJSONObject(it)
            Flower(flower.getDouble("lat"), flower.getDouble("lon"))
        }
    }

    /** One anonymous Bloom contribution for the cell the phone
     *  stands in. The token is computed here, from the phone's
     *  own Bloom secret; the request carries no session, no
     *  name, nothing finer than the cell. A refusal (rate bound,
     *  a bad shape) is the caller's to shrug at — the Bloom
     *  catches up on the next walk. */
    suspend fun bloomContribute(lat: Double, lon: Double) {
        val cell = GameMath.cellOf(lat, lon)
        val payload = JSONObject()
            .put("cell", JSONArray().put(cell.first).put(cell.second))
            .put("token", GameMath.bloomToken(bloomSecret, cell))
        anonymousPost("/api/v1/game/bloom", payload)
    }

    private suspend fun request(method: String, path: String, payload: JSONObject?): JSONObject {
        val session = sessionManager.current()
            ?: throw GameFailure("There is no session to speak with.")
        return withContext(Dispatchers.IO) {
            val connection = URL(baseUrl.trimEnd('/') + path).openConnection() as HttpURLConnection
            try {
                connection.requestMethod = method
                connection.connectTimeout = 10_000
                connection.readTimeout = 15_000
                connection.setRequestProperty("Authorization", "Bearer ${session.tokens.accessToken}")
                if (payload != null) {
                    connection.doOutput = true
                    connection.setRequestProperty("Content-Type", "application/json")
                    connection.outputStream.use { it.write(payload.toString().toByteArray(Charsets.UTF_8)) }
                }
                val code = connection.responseCode
                val text = (if (code in 200..299) connection.inputStream else connection.errorStream)
                    ?.bufferedReader()?.readText().orEmpty()
                if (code !in 200..299) {
                    val message = runCatching { JSONObject(text).optString("error") }
                        .getOrNull()?.takeIf { it.isNotBlank() }
                        ?: "The Core answered $code."
                    throw GameFailure(message)
                }
                JSONObject(text.ifBlank { "{}" })
            } finally {
                connection.disconnect()
            }
        }
    }

    /** The credential-free hand (the ProbeSender's shape): no
     *  Authorization header exists on this road to forget. */
    private suspend fun anonymousPost(path: String, payload: JSONObject) {
        withContext(Dispatchers.IO) {
            val connection = URL(baseUrl.trimEnd('/') + path).openConnection() as HttpURLConnection
            try {
                connection.requestMethod = "POST"
                connection.connectTimeout = 10_000
                connection.readTimeout = 15_000
                connection.doOutput = true
                connection.setRequestProperty("Content-Type", "application/json")
                connection.outputStream.use { it.write(payload.toString().toByteArray(Charsets.UTF_8)) }
                connection.responseCode // read to complete the exchange; the answer is not ours to need
            } finally {
                connection.disconnect()
            }
        }
    }
}
