package com.macksie.app.calls

import com.macksie.app.auth.SessionManager
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL

/** One call, as the Core's ledger speaks of it. */
data class CallDto(
    val id: Long,
    val from: String,
    val to: String,
    val kind: String,
    val state: String,
    val createdAt: Long,
)

/** The house relay's short-lived credentials for one member. */
data class IceDto(
    val urls: List<String>,
    val username: String,
    val credential: String,
    val expiresAt: Long,
)

data class SignalDto(
    val id: Long,
    val callId: Long,
    val from: String,
    val kind: String,
    val payload: String,
)

/**
 * Calls over the wire — Talk's signaling road (calls-v1). The Core
 * holds the call ledger and passes sealed envelopes; the media
 * itself travels peer to peer (see [CallEngine]), over the house
 * relay when the Core hands out credentials. Identity is the
 * member's own session, exactly as Talk's messages: the access
 * token rides every request and the Core resolves who speaks.
 */
class CallsRepository(
    private val baseUrl: String,
    private val sessionManager: SessionManager,
) {
    suspend fun invite(to: String, kind: String): Pair<CallDto, IceDto?> {
        val json = request("POST", "/api/v1/talk/call", JSONObject().apply {
            put("to", to)
            put("kind", kind)
        })
        return callFrom(json.getJSONObject("call")) to iceFrom(json.optJSONObject("ice"))
    }

    suspend fun listCalls(since: Long): List<CallDto> {
        val json = request("GET", "/api/v1/talk/call?since=$since", null)
        val calls = json.getJSONArray("calls")
        return (0 until calls.length()).map { callFrom(calls.getJSONObject(it)) }
    }

    suspend fun respond(callId: Long, action: String): Pair<CallDto, IceDto?> {
        val json = request("POST", "/api/v1/talk/call/respond", JSONObject().apply {
            put("call_id", callId)
            put("action", action)
        })
        return callFrom(json.getJSONObject("call")) to iceFrom(json.optJSONObject("ice"))
    }

    suspend fun sendSignal(callId: Long, kind: String, payload: String) {
        request("POST", "/api/v1/talk/call/signal", JSONObject().apply {
            put("call_id", callId)
            put("kind", kind)
            put("payload", payload)
        })
    }

    suspend fun listSignals(since: Long): List<SignalDto> {
        val json = request("GET", "/api/v1/talk/call/signal?since=$since", null)
        val events = json.getJSONArray("events")
        return (0 until events.length()).map {
            val e = events.getJSONObject(it)
            SignalDto(
                id = e.getLong("id"),
                callId = e.getLong("call_id"),
                from = e.getString("from"),
                kind = e.getString("kind"),
                payload = e.getString("payload"),
            )
        }
    }

    suspend fun freshIce(): IceDto? {
        val json = request("GET", "/api/v1/talk/call/ice", null)
        return iceFrom(json.optJSONObject("ice"))
    }

    private fun callFrom(json: JSONObject): CallDto = CallDto(
        id = json.getLong("id"),
        from = json.getString("from"),
        to = json.getString("to"),
        kind = json.getString("kind"),
        state = json.getString("state"),
        createdAt = json.optLong("created_at"),
    )

    private fun iceFrom(json: JSONObject?): IceDto? {
        if (json == null) return null
        val urls = json.getJSONArray("urls")
        return IceDto(
            urls = (0 until urls.length()).map { urls.getString(it) },
            username = json.getString("username"),
            credential = json.getString("credential"),
            expiresAt = json.optLong("expires_at"),
        )
    }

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
                val json = if (text.isBlank()) JSONObject() else JSONObject(text)
                if (status !in 200..299) {
                    throw IOException(json.optString("error").ifBlank { "The server said no." })
                }
                json
            } finally {
                connection.disconnect()
            }
        }
}
