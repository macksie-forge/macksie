package com.macksie.app.contacts

import com.macksie.app.auth.SessionManager
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder

/** The contacts roads over the member session (Planner pattern). */
class HttpContactsRepository(
    private val sessionManager: SessionManager,
    private val baseUrl: String,
) : ContactsRepository {

    override suspend fun contacts(): List<Contact> =
        ContactsWire.parseContacts(request("GET", "/api/v1/contacts", null))

    override suspend fun create(input: ContactInput): Contact =
        ContactsWire.parseContact(
            request("POST", "/api/v1/contacts", ContactsWire.buildInputBody(input)),
        )

    override suspend fun edit(id: String, input: ContactInput): Contact =
        ContactsWire.parseContact(
            request(
                "POST",
                "/api/v1/contacts/${enc(id)}/edit",
                ContactsWire.buildInputBody(input),
            ),
        )

    override suspend fun remove(id: String) {
        request("POST", "/api/v1/contacts/${enc(id)}/remove", JSONObject())
    }

    override suspend fun importChunk(chunk: List<ContactInput>): Int =
        ContactsWire.parseImportedCount(
            request("POST", "/api/v1/contacts/import", ContactsWire.buildImportBody(chunk)),
        )

    private fun enc(value: String): String = URLEncoder.encode(value, "UTF-8")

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
