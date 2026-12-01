package com.macksie.app.bond

import com.macksie.app.auth.SessionManager
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL

/**
 * The bond roads on the home Core (MEET-COURTING-PROPOSAL §§6–7):
 * ask / answer / end, propose / propose-answer, the standing, and
 * the Meet pass mint. The member's own session names the actor on
 * every road — a request names only the other member, never the
 * actor. Refusals arrive in the Core's plain words and are carried
 * back whole ([BondFailure]).
 */
class BondRepository(
    private val sessionManager: SessionManager,
    private val baseUrl: String,
) {
    class BondFailure(message: String) : Exception(message)

    suspend fun standing(): BondStanding =
        BondWire.parseStanding(request("GET", "/api/v1/bond", null))

    suspend fun ask(to: String): BondStanding =
        BondWire.parseStanding(request("POST", "/api/v1/bond/ask", JSONObject().put("to", to.trim())))

    suspend fun answer(yes: Boolean): BondStanding =
        BondWire.parseStanding(request("POST", "/api/v1/bond/answer", JSONObject().put("yes", yes)))

    suspend fun end() {
        request("POST", "/api/v1/bond/end", JSONObject())
    }

    suspend fun propose(stone: String, letter: String?): JSONObject {
        val payload = JSONObject().put("stone", stone)
        if (!letter.isNullOrBlank()) payload.put("letter", letter.trim())
        return request("POST", "/api/v1/bond/propose", payload)
    }

    suspend fun proposeAnswer(yes: Boolean): JSONObject =
        request("POST", "/api/v1/bond/propose/answer", JSONObject().put("yes", yes))

    /** The member's short-lived road into Meet: an `mkp1.…` pass. */
    suspend fun meetPass(): String =
        request("POST", "/api/v1/meet/pass", JSONObject()).getString("pass")

    private suspend fun request(method: String, path: String, payload: JSONObject?): JSONObject {
        val session = sessionManager.current()
            ?: throw BondFailure("There is no session to speak with.")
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
                    throw BondFailure(message)
                }
                JSONObject(text.ifBlank { "{}" })
            } finally {
                connection.disconnect()
            }
        }
    }
}
