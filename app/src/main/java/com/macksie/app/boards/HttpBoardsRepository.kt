package com.macksie.app.boards

import com.macksie.app.auth.SessionManager
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder

/** The boards roads over the member session (the
 *  HttpPlacesRepository transport idiom). Topic ids ride
 *  the path URL-encoded, their characters standing. */
class HttpBoardsRepository(
    private val baseUrl: String,
    private val sessionManager: SessionManager,
) : BoardsRepository {

    override suspend fun boards(): List<BoardSummary> =
        BoardsWire.parseList(request("GET", "/api/v1/boards", null))

    override suspend fun board(topicId: String): BoardDetail =
        BoardsWire.parseBoard(request("GET", "/api/v1/boards/${enc(topicId)}", null))

    override suspend fun post(topicId: String, body: String, parentPostId: String?): BoardPost =
        BoardsWire.parsePost(
            request(
                "POST",
                "/api/v1/boards/${enc(topicId)}",
                BoardsWire.buildPostBody(body, parentPostId),
            ),
        )

    /** URL-encode, keeping the id's own characters standing. */
    private fun enc(value: String): String =
        URLEncoder.encode(value, "UTF-8").replace("+", "%20")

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
