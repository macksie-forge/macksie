package com.macksie.app.play

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import com.macksie.app.auth.SessionManager
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.io.InputStream
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder

/** One shelf of the member's library, as the Core's scan tells it. */
data class PlaySystem(
    val system: String,
    val name: String,
    val total: Int,
    val ready: Int,
    val dim: Int,
)

/** One game on a shelf. `state` is "ready" or "dim"; a dim game
 *  carries the plain-words reason it cannot be played on this node. */
data class PlayEntry(
    val id: String,
    val system: String,
    val title: String,
    val state: String,
    val dimReason: String?,
    val hasMedia: Boolean,
    val lastPlayedUnix: Long?,
    val playCount: Long?,
) {
    val ready: Boolean get() = state == "ready"
}

/** One file waiting in the doorstep tray, and why. */
data class TrayItem(
    val id: String,
    val filename: String,
    val reason: String,
)

/** How an upload landed: on a shelf, or in the tray with its reason. */
sealed interface UploadOutcome {
    data class Shelved(val system: String) : UploadOutcome
    data class Tray(val id: String, val reason: String) : UploadOutcome
}

/**
 * The Melee Arcade — the member's own library on their own node,
 * served by their home Core. Like the boards, this repository keeps
 * no copy of its own: the shelf is the node's truth, read fresh
 * each time, and a phone-side copy could only drift from it.
 */
interface PlayRepository {
    /** Every shelf on this node, in the node's own order. */
    suspend fun systems(): List<PlaySystem>

    /** One shelf whole. Throws when no shelf stands under the name. */
    suspend fun shelf(system: String): List<PlayEntry>

    /** The art the node holds for an entry, decoded; null when none. */
    suspend fun media(entryId: String): Bitmap?

    /** Speak a launch to the node. Returns the Core's own word —
     *  "launched" — or throws with the reason it could not. */
    suspend fun launch(entryId: String): String

    /**
     * Carry one file to the node in resumable chunks, then let the
     * node shelve it. [openStream] is called once per attempt from
     * the start; a resumed upload asks the node where it stands and
     * continues from there. [onProgress] hears (sent, total) as the
     * file travels.
     */
    suspend fun upload(
        filename: String,
        size: Long,
        systemHint: String?,
        openStream: () -> InputStream,
        onProgress: (sent: Long, total: Long) -> Unit,
    ): UploadOutcome

    /** What waits in the doorstep tray. */
    suspend fun tray(): List<TrayItem>

    /** Name a tray item's shelf; it goes there, or stays with a
     *  fresher reason (returned as an [UploadOutcome.Tray]). */
    suspend fun shelveTray(id: String, system: String): UploadOutcome

    /** Take a tray item back; it was never shelved. */
    suspend fun takeBackTray(id: String)
}

class HttpPlayRepository(
    private val baseUrl: String,
    private val sessionManager: SessionManager,
) : PlayRepository {

    class HttpFailure(val code: Int, message: String) : Exception(message)

    override suspend fun systems(): List<PlaySystem> {
        val json = get("/api/v1/play/systems")
        val systemsJson = json.getJSONArray("systems")
        return (0 until systemsJson.length()).map { index ->
            val system = systemsJson.getJSONObject(index)
            PlaySystem(
                system = system.getString("system"),
                name = system.optString("name"),
                total = system.optInt("total"),
                ready = system.optInt("ready"),
                dim = system.optInt("dim"),
            )
        }
    }

    override suspend fun shelf(system: String): List<PlayEntry> {
        val json = get("/api/v1/play/systems/${encode(system)}")
        val entriesJson = json.getJSONArray("entries")
        return (0 until entriesJson.length()).map { index ->
            val entry = entriesJson.getJSONObject(index)
            PlayEntry(
                id = entry.getString("id"),
                system = entry.optString("system", system),
                title = entry.optString("title"),
                state = entry.optString("state", "dim"),
                dimReason = entry.optString("dim_reason").takeIf { it.isNotBlank() },
                hasMedia = entry.optBoolean("has_media"),
                lastPlayedUnix = entry.optLong("last_played_unix").takeIf { entry.has("last_played_unix") },
                playCount = entry.optLong("play_count").takeIf { entry.has("play_count") },
            )
        }
    }

    override suspend fun media(entryId: String): Bitmap? {
        val session = sessionManager.current() ?: return null
        return withContext(Dispatchers.IO) {
            val connection = URL(baseUrl.trimEnd('/') + "/api/v1/play/media/" + encodePath(entryId))
                .openConnection() as HttpURLConnection
            try {
                connection.requestMethod = "GET"
                connection.connectTimeout = 10_000
                connection.readTimeout = 15_000
                connection.setRequestProperty(
                    "Authorization",
                    "Bearer ${session.tokens.accessToken}",
                )
                if (connection.responseCode !in 200..299) return@withContext null
                connection.inputStream.use { BitmapFactory.decodeStream(it) }
            } catch (e: Exception) {
                null
            } finally {
                connection.disconnect()
            }
        }
    }

    override suspend fun launch(entryId: String): String {
        val body = JSONObject().put("entry_id", entryId)
        val json = post("/api/v1/play/launch", body)
        return json.optString("status", "launched")
    }

    override suspend fun upload(
        filename: String,
        size: Long,
        systemHint: String?,
        openStream: () -> InputStream,
        onProgress: (sent: Long, total: Long) -> Unit,
    ): UploadOutcome {
        val session = sessionManager.current()
            ?: throw HttpFailure(401, "There is no session to upload with.")
        return withContext(Dispatchers.IO) {
            var uploadId: String? = null
            var sent = 0L
            openStream().use { stream ->
                val buffer = ByteArray(CHUNK_BYTES)
                while (true) {
                    val read = stream.read(buffer)
                    if (read < 0) break
                    val chunk = if (read == buffer.size) buffer else buffer.copyOf(read)
                    val json = postChunk(
                        token = session.tokens.accessToken,
                        uploadId = uploadId,
                        filename = filename,
                        size = size,
                        systemHint = systemHint,
                        offset = sent,
                        chunk = chunk,
                    )
                    uploadId = json.getString("upload_id")
                    sent = json.getLong("received")
                    onProgress(sent, size)
                }
            }
            if (uploadId == null) {
                // An empty file still has to be named to the node.
                val json = postChunk(
                    token = session.tokens.accessToken,
                    uploadId = null,
                    filename = filename,
                    size = size,
                    systemHint = systemHint,
                    offset = 0,
                    chunk = ByteArray(0),
                )
                uploadId = json.getString("upload_id")
            }
            val body = JSONObject()
            if (systemHint != null) body.put("system", systemHint)
            val done = post("/api/v1/play/uploads/$uploadId/complete", body)
            parseOutcome(done)
        }
    }

    override suspend fun tray(): List<TrayItem> {
        val json = get("/api/v1/play/tray")
        val itemsJson = json.getJSONArray("tray")
        return (0 until itemsJson.length()).map { index ->
            val item = itemsJson.getJSONObject(index)
            TrayItem(
                id = item.getString("id"),
                filename = item.optString("filename"),
                reason = item.optString("reason"),
            )
        }
    }

    override suspend fun shelveTray(id: String, system: String): UploadOutcome {
        val body = JSONObject().put("system", system)
        val json = post("/api/v1/play/tray/${encode(id)}/shelve", body)
        return parseOutcome(json)
    }

    override suspend fun takeBackTray(id: String) {
        delete("/api/v1/play/tray/${encode(id)}")
    }

    private fun parseOutcome(json: JSONObject): UploadOutcome =
        if (json.has("shelved")) {
            UploadOutcome.Shelved(json.getString("shelved"))
        } else {
            UploadOutcome.Tray(
                id = json.optString("tray"),
                reason = json.optString("reason"),
            )
        }

    private suspend fun postChunk(
        token: String,
        uploadId: String?,
        filename: String,
        size: Long,
        systemHint: String?,
        offset: Long,
        chunk: ByteArray,
    ): JSONObject = withContext(Dispatchers.IO) {
        val connection = URL(baseUrl.trimEnd('/') + "/api/v1/play/uploads")
            .openConnection() as HttpURLConnection
        try {
            connection.requestMethod = "POST"
            connection.connectTimeout = 10_000
            connection.readTimeout = 30_000
            connection.doOutput = true
            connection.setRequestProperty("Authorization", "Bearer $token")
            connection.setRequestProperty("Content-Type", "application/octet-stream")
            connection.setRequestProperty("x-upload-offset", offset.toString())
            if (uploadId != null) {
                connection.setRequestProperty("x-upload-id", uploadId)
            } else {
                connection.setRequestProperty("x-upload-name", filename)
                connection.setRequestProperty("x-upload-size", size.toString())
                if (systemHint != null) {
                    connection.setRequestProperty("x-upload-system", systemHint)
                }
            }
            connection.outputStream.use { it.write(chunk) }
            readJson(connection)
        } finally {
            connection.disconnect()
        }
    }

    private suspend fun get(path: String): JSONObject {
        val session = sessionManager.current()
            ?: throw HttpFailure(401, "There is no session to read with.")
        return withContext(Dispatchers.IO) {
            val connection = URL(baseUrl.trimEnd('/') + path)
                .openConnection() as HttpURLConnection
            try {
                connection.requestMethod = "GET"
                connection.connectTimeout = 10_000
                connection.readTimeout = 15_000
                connection.setRequestProperty(
                    "Authorization",
                    "Bearer ${session.tokens.accessToken}",
                )
                readJson(connection)
            } finally {
                connection.disconnect()
            }
        }
    }

    private suspend fun post(path: String, body: JSONObject): JSONObject {
        val session = sessionManager.current()
            ?: throw HttpFailure(401, "There is no session to speak with.")
        return withContext(Dispatchers.IO) {
            val connection = URL(baseUrl.trimEnd('/') + path)
                .openConnection() as HttpURLConnection
            try {
                connection.requestMethod = "POST"
                connection.connectTimeout = 10_000
                connection.readTimeout = 30_000
                connection.doOutput = true
                connection.setRequestProperty(
                    "Authorization",
                    "Bearer ${session.tokens.accessToken}",
                )
                connection.setRequestProperty("Content-Type", "application/json")
                connection.outputStream.use {
                    it.write(body.toString().toByteArray(Charsets.UTF_8))
                }
                readJson(connection)
            } finally {
                connection.disconnect()
            }
        }
    }

    private suspend fun delete(path: String): JSONObject {
        val session = sessionManager.current()
            ?: throw HttpFailure(401, "There is no session to speak with.")
        return withContext(Dispatchers.IO) {
            val connection = URL(baseUrl.trimEnd('/') + path)
                .openConnection() as HttpURLConnection
            try {
                connection.requestMethod = "DELETE"
                connection.connectTimeout = 10_000
                connection.readTimeout = 15_000
                connection.setRequestProperty(
                    "Authorization",
                    "Bearer ${session.tokens.accessToken}",
                )
                readJson(connection)
            } finally {
                connection.disconnect()
            }
        }
    }

    private fun readJson(connection: HttpURLConnection): JSONObject {
        val code = connection.responseCode
        val text = (
            if (code in 200..299) connection.inputStream else connection.errorStream
            )?.bufferedReader()?.readText().orEmpty()
        if (code !in 200..299) {
            val message = runCatching { JSONObject(text).optString("error") }
                .getOrNull()?.takeIf { it.isNotBlank() }
                ?: "The library answered $code."
            throw HttpFailure(code, message)
        }
        return if (text.isBlank()) JSONObject() else JSONObject(text)
    }

    private fun encode(value: String): String =
        URLEncoder.encode(value, "UTF-8").replace("+", "%20")

    /** Entry ids carry their own slashes (`system/sub/game.z64`);
     *  each segment is encoded, the slashes stand. */
    private fun encodePath(value: String): String =
        value.split('/').joinToString("/") { encode(it) }

    private companion object {
        const val CHUNK_BYTES = 256 * 1024
    }
}

/**
 * Offline stand-in: two shelves in the founding shape — one ready,
 * one dim for its missing BIOS — so the room can be walked with no
 * node awake.
 */
class FakePlayRepository : PlayRepository {

    private val shelves = mapOf(
        "n64" to PlaySystem("n64", "Nintendo 64", 2, 2, 0),
        "dreamcast" to PlaySystem("dreamcast", "Dreamcast", 1, 0, 1),
    )

    private val entries = mapOf(
        "n64" to listOf(
            PlayEntry("n64/Test Kart.z64", "n64", "Test Kart 64", "ready", null, true, 1_764_000_000, 3),
            PlayEntry("n64/Star Fox.z64", "n64", "Star Fox 64", "ready", null, false, null, null),
        ),
        "dreamcast" to listOf(
            PlayEntry(
                "dreamcast/Test Racer.cdi", "dreamcast", "Test Racer", "dim",
                "This shelf waits on its BIOS — dc_boot.bin is not on this desk.",
                false, null, null,
            ),
        ),
    )

    private val trayItems = mutableListOf<TrayItem>()

    override suspend fun systems(): List<PlaySystem> = shelves.values.toList()

    override suspend fun shelf(system: String): List<PlayEntry> =
        entries[system] ?: throw NoSuchElementException("No shelf stands under that name.")

    override suspend fun media(entryId: String): Bitmap? = null

    override suspend fun launch(entryId: String): String {
        val entry = entries.values.flatten().firstOrNull { it.id == entryId }
            ?: throw NoSuchElementException("No game stands under that name.")
        if (!entry.ready) throw IllegalStateException(entry.dimReason ?: "It cannot be played here.")
        return "launched"
    }

    override suspend fun upload(
        filename: String,
        size: Long,
        systemHint: String?,
        openStream: () -> InputStream,
        onProgress: (sent: Long, total: Long) -> Unit,
    ): UploadOutcome {
        onProgress(size, size)
        return if (filename.endsWith(".gb")) {
            UploadOutcome.Shelved("gb")
        } else {
            val item = TrayItem("fake-tray-${trayItems.size}", filename, "No shelf takes it by that name.")
            trayItems.add(item)
            UploadOutcome.Tray(item.id, item.reason)
        }
    }

    override suspend fun tray(): List<TrayItem> = trayItems.toList()

    override suspend fun shelveTray(id: String, system: String): UploadOutcome {
        trayItems.removeAll { it.id == id }
        return UploadOutcome.Shelved(system)
    }

    override suspend fun takeBackTray(id: String) {
        trayItems.removeAll { it.id == id }
    }
}
