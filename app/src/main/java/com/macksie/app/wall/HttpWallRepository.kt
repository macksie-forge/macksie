package com.macksie.app.wall

import com.macksie.app.auth.SessionManager
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL

/** The Wall's roads over the member session (the fair/
 *  plumbing pattern): the token is the credential, and a
 *  refusal's plain sentence is carried back whole. */
class HttpWallRepository(
    private val sessionManager: SessionManager,
    private val baseUrl: String,
) : WallRepository {

    private val installed = MutableStateFlow(WallRepository.DEFAULT_INSTALLED)

    override val installedKits: StateFlow<Set<String>> = installed

    override suspend fun shelf(): WallShelf {
        val shelf = WallWire.parseWall(request("GET", "/api/v1/wall", null))
        installed.value = shelf.installed
        return shelf
    }

    override suspend fun refreshInstalled() {
        runCatching { shelf() }
    }

    override suspend fun install(kit: String): Set<String> {
        val answer = WallWire.parseInstalled(
            request("POST", "/api/v1/wall/install", WallWire.buildInstallBody(kit)),
        )
        installed.value = answer
        return answer
    }

    override suspend fun remove(kit: String): Set<String> {
        val answer = WallWire.parseInstalled(
            request("POST", "/api/v1/wall/remove", WallWire.buildRemoveBody(kit)),
        )
        installed.value = answer
        return answer
    }

    override suspend fun kartBoard(): KartAnswer =
        WallWire.parseKart(request("GET", "/api/v1/play/kart", null))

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
                    // The Core's refusal is a plain sentence —
                    // in an `error` field when the answer is
                    // JSON, or the whole body when it is not.
                    // Either way it is carried back whole.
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
