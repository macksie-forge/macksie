package com.macksie.app.lantern

import com.macksie.app.auth.SessionManager
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL

/**
 * Lantern's road home to the Core's public-pages proxy
 * (Run #4, Lane 4): `POST /api/v1/lantern/proxy`, the Core
 * road behind step 4 of Lantern's ranking.
 *
 * The member's session rides this request to the member's OWN
 * Core — that is how the Core knows who is asking — and stops
 * there: the Core's fetch of the page is built from scratch and
 * forwards no Authorization, no Cookie, and no session header
 * of any kind. What comes back is the page itself (or the
 * Core's plain-words refusal, which arrives as the thrown
 * message), carried as a [ProxiedPage].
 */
class LanternRepository(
    private val sessionManager: SessionManager,
    private val baseUrl: String = "http://127.0.0.1:7331",
) {
    data class ProxiedPage(val url: String, val status: Int, val contentType: String?, val body: String)

    /** Carry one public, logged-out page through the proxy. */
    suspend fun fetchPublicPage(url: String): ProxiedPage {
        val body = JSONObject().put("url", url)
        val root = JSONObject(requestWithBody("POST", "/api/v1/lantern/proxy", body))
        return ProxiedPage(
            url = root.optString("url").ifBlank { url },
            status = root.optInt("status"),
            contentType = root.optString("contentType").takeIf { it.isNotBlank() },
            body = root.optString("body"),
        )
    }

    private suspend fun requestWithBody(
        method: String,
        path: String,
        body: JSONObject?,
    ): String =
        withContext(Dispatchers.IO) {
            val session = sessionManager.current()
                ?: throw IllegalStateException("No session — the door is closed.")
            val connection = (URL(baseUrl + path).openConnection() as HttpURLConnection).apply {
                requestMethod = method
                connectTimeout = 10_000
                readTimeout = 30_000
                setRequestProperty("Authorization", "Bearer ${session.tokens.accessToken}")
                if (body != null) {
                    doOutput = true
                    setRequestProperty("Content-Type", "application/json")
                }
            }
            if (body != null) {
                connection.outputStream.use { it.write(body.toString().toByteArray(Charsets.UTF_8)) }
            }
            try {
                val code = connection.responseCode
                val text = (if (code in 200..299) connection.inputStream else connection.errorStream)
                    ?.bufferedReader()?.use { it.readText() }.orEmpty()
                if (code !in 200..299) {
                    val message = runCatching { JSONObject(text).optString("error") }
                        .getOrNull()?.takeIf { it.isNotBlank() }
                        ?: "The Core answered $code."
                    throw IllegalStateException(message)
                }
                text
            } finally {
                connection.disconnect()
            }
        }
}
