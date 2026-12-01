package com.macksie.app.auth

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL

/**
 * Minimal JSON-over-HTTP client for the account door — the only server
 * surface the v1 app speaks. Hand-rolled on [HttpURLConnection] on
 * purpose: at this scale a networking library is more dependency than
 * the whole client. Errors surface as [ApiException] carrying the
 * server's own plain-language message (the `{ "error": ... }` envelope
 * every Core route returns), so the UI can show it verbatim.
 */
class ApiClient(val baseUrl: String) {

    class ApiException(val status: Int, message: String) : Exception(message)

    suspend fun post(path: String, body: JSONObject): JSONObject =
        withContext(Dispatchers.IO) {
            val connection =
                (URL(baseUrl.trimEnd('/') + path).openConnection() as HttpURLConnection).apply {
                    requestMethod = "POST"
                    connectTimeout = CONNECT_TIMEOUT_MS
                    readTimeout = READ_TIMEOUT_MS
                    doOutput = true
                    setRequestProperty("Content-Type", "application/json")
                }
            try {
                connection.outputStream.use {
                    it.write(body.toString().toByteArray(Charsets.UTF_8))
                }
                val status = connection.responseCode
                val text = (if (status in 200..299) connection.inputStream else connection.errorStream)
                    ?.readBytes()?.toString(Charsets.UTF_8) ?: ""
                val json = if (text.isBlank()) JSONObject() else JSONObject(text)
                if (status !in 200..299) {
                    throw ApiException(
                        status,
                        json.optString("error").ifBlank { "The server said no." },
                    )
                }
                json
            } catch (e: IOException) {
                throw ApiException(0, "Could not reach the server.")
            } finally {
                connection.disconnect()
            }
        }

    private companion object {
        const val CONNECT_TIMEOUT_MS = 10_000
        const val READ_TIMEOUT_MS = 15_000
    }
}

/** The session shape every account endpoint answers with. */
fun JSONObject.toSession(): Session = Session(
    accountName = getString("account_name"),
    tokens = SessionTokens(
        accessToken = getString("access_token"),
        refreshToken = getString("refresh_token"),
        familyId = getString("family_id"),
        accessExpiresAtMillis = getLong("access_expires_at_ms"),
        refreshExpiresAtMillis = getLong("refresh_expires_at_ms"),
    ),
)
