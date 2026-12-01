package com.macksie.app.rooms

import com.macksie.app.auth.SessionManager
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder

/** The Rooms roads over the member session (the
 *  HttpBoardsRepository transport idiom). Topic ids ride
 *  the path URL-encoded, their characters standing. */
class HttpRoomsRepository(
    private val baseUrl: String,
    private val sessionManager: SessionManager,
) : RoomsRepository {

    override suspend fun rooms(): RoomsList =
        RoomsWire.parseList(request("GET", "/api/v1/rooms", null))

    override suspend fun room(topicId: String): ChatRoom =
        RoomsWire.parseRead(request("GET", "/api/v1/rooms/${enc(topicId)}", null))

    override suspend fun open(
        topicId: String,
        door: String,
        invited: List<String>,
        allowTrolls: Boolean,
        slowSeconds: Long,
    ): ChatRoom = RoomsWire.parseRead(
        request(
            "POST",
            "/api/v1/rooms/${enc(topicId)}/open",
            RoomsWire.buildOpenBody(door, invited, allowTrolls, slowSeconds),
        ),
    )

    override suspend fun close(topicId: String): ChatRoom =
        RoomsWire.parseRead(request("POST", "/api/v1/rooms/${enc(topicId)}/close", JSONObject()))

    override suspend fun join(topicId: String, wornName: String) {
        request("POST", "/api/v1/rooms/${enc(topicId)}/join", RoomsWire.buildJoinBody(wornName))
    }

    override suspend fun leave(topicId: String) {
        request("POST", "/api/v1/rooms/${enc(topicId)}/leave", JSONObject())
    }

    override suspend fun heartbeat(topicId: String) {
        request("POST", "/api/v1/rooms/${enc(topicId)}/heartbeat", JSONObject())
    }

    override suspend fun post(topicId: String, body: String): RoomMessage =
        RoomsWire.parseMessage(
            request("POST", "/api/v1/rooms/${enc(topicId)}/posts", RoomsWire.buildPostBody(body)),
        )

    override suspend fun pin(topicId: String, messageId: Long) {
        request("POST", "/api/v1/rooms/${enc(topicId)}/pin", RoomsWire.buildPinBody(messageId))
    }

    override suspend fun mark(topicId: String, messageId: Long, mark: String) {
        request("POST", "/api/v1/rooms/${enc(topicId)}/marks", RoomsWire.buildMarkBody(messageId, mark))
    }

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
