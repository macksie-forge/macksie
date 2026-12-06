package com.macksie.app.saves

import com.macksie.app.auth.SessionManager
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder

/** The game-saves roads over the member session (the Contacts pattern). */
class HttpSavesRepository(
    private val sessionManager: SessionManager,
    private val baseUrl: String,
) : SavesRepository {

    override suspend fun games(): List<SaveGame> =
        SavesWire.parseGames(request("GET", "/api/v1/saves/games", null))

    override suspend fun status(): List<SaveStatus> =
        SavesWire.parseStatus(request("GET", "/api/v1/saves/status", null))

    override suspend fun backups(gameId: String): List<SaveBackup> =
        SavesWire.parseBackups(request("GET", "/api/v1/saves/backups?game=${enc(gameId)}", null))

    override suspend fun restore(gameId: String, backupId: String) {
        request("POST", "/api/v1/saves/restore", SavesWire.buildRestoreBody(gameId, backupId))
    }

    override suspend fun syncNow(): String? =
        SavesWire.parseSyncNote(request("POST", "/api/v1/saves/sync-now", JSONObject()))

    override suspend fun multiplayer(): MultiplayerStatus =
        SavesWire.parseMultiplayer(request("GET", "/api/v1/saves/multiplayer", null))

    override suspend fun selectPretendo(): MultiplayerStatus =
        SavesWire.parseMultiplayer(
            request("POST", "/api/v1/saves/multiplayer/select-pretendo", JSONObject()),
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
