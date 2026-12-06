package com.macksie.app.phone

import com.macksie.app.auth.SessionManager
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL

/** The Core phone roads over the member session (the Split
 *  pattern). Refusals carry the road's plain sentence back
 *  whole — a troll account meets the road's own refusal,
 *  never a hidden section. */
class HttpPhoneRepository(
    private val sessionManager: SessionManager,
    private val baseUrl: String,
) : PhoneRepository {

    override suspend fun phoneState(): PhoneState =
        PhoneState.parse(request("GET", "/api/v1/accounts/phone", null))

    override suspend fun addPhone(number: String): PhoneResult = act {
        request("POST", "/api/v1/accounts/phone", JSONObject().put("number", number.trim()))
    }

    override suspend fun verifyPhone(code: String): PhoneResult = act {
        request("POST", "/api/v1/accounts/phone/confirm", JSONObject().put("code", code.trim()))
    }

    override suspend fun removePhone(): PhoneResult = act {
        request("POST", "/api/v1/accounts/phone/remove", JSONObject())
    }

    private suspend fun act(call: suspend () -> JSONObject): PhoneResult =
        try {
            PhoneResult.Done(PhoneState.parse(call()))
        } catch (e: IOException) {
            PhoneResult.Refused(e.message ?: "The phone road said no.")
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
