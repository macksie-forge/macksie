package com.macksie.app.nav

import com.macksie.app.auth.SessionManager
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder

/**
 * The Road's way home: the home Core's pack shelf
 * (`/api/v1/nav/packs`), the pack downloads themselves
 * (resumable, by range), and the live-traffic read
 * (`/api/v1/nav/traffic`) — all ridden with the member's own
 * session, the same shape as the Sentry's road.
 *
 * The probe sender below is a different creature on purpose:
 * it is its own class, takes no session, and never sees one.
 */
class NavRepository(
    private val sessionManager: SessionManager,
    private val baseUrl: String = "http://127.0.0.1:7331",
) {
    /** The shelf: every pack the node holds. */
    suspend fun packs(): List<PackInfo> {
        val root = JSONObject(request("GET", "/api/v1/nav/packs"))
        val packs = root.optJSONArray("packs") ?: return emptyList()
        return (0 until packs.length()).mapNotNull { index ->
            val entry = packs.optJSONObject(index) ?: return@mapNotNull null
            val id = entry.optString("id").takeIf { it.isNotBlank() }
                ?: return@mapNotNull null
            PackInfo(
                id = id,
                name = entry.optString("name").ifBlank { id },
                sizeBytes = entry.optLong("size_bytes"),
                builtAtSeconds = entry.optLong("built_at"),
                profiles = entry.optJSONArray("profiles").toStrings(),
                placesIndexed = entry.optInt("places_indexed"),
            )
        }
    }

    /** The pack's live traffic — only segments where at least
     *  three distinct trips spoke; silence otherwise. */
    suspend fun traffic(pack: String): List<TrafficSegment> {
        val root = JSONObject(
            request("GET", "/api/v1/nav/traffic?pack=${URLEncoder.encode(pack, "UTF-8")}"),
        )
        val segments = root.optJSONArray("segments") ?: return emptyList()
        return (0 until segments.length()).mapNotNull { index ->
            val entry = segments.optJSONObject(index) ?: return@mapNotNull null
            TrafficSegment(
                edgeId = entry.optInt("edge"),
                speedKmh = entry.optInt("speed_kmh"),
                probes = entry.optInt("probes"),
            )
        }
    }

    /** The member's own region asks, oldest first. */
    suspend fun requests(): List<RegionRequest> {
        val root = JSONObject(request("GET", "/api/v1/nav/requests"))
        return RegionRequest.parseList(root)
    }

    /**
     * Leave an ask at the bench: a region's name, and a note
     * if the road needs one. The Core speaks its refusals
     * (already standing, already asked, a full bench) in its
     * own words, and they arrive as the thrown message.
     */
    suspend fun requestRegion(region: String, note: String): RegionRequest {
        val body = JSONObject()
            .put("region", region)
            .put("note", note)
        val root = JSONObject(requestWithBody("POST", "/api/v1/nav/requests", body))
        return RegionRequest.fromJson(root)
            ?: throw IllegalStateException("The bench answered without an ask to show.")
    }

    /**
     * Download a pack into `dest`, resuming where a dropped
     * road left it: bytes already on disk are kept, the request
     * asks for the rest by range, and a node that answers with
     * the whole body anyway simply restarts the file. Progress
     * is reported as (bytes on disk, total bytes when known).
     * Returns the total bytes on disk when the body is whole.
     */
    suspend fun downloadPack(
        id: String,
        dest: File,
        onProgress: (Long, Long) -> Unit,
    ): Long = withContext(Dispatchers.IO) {
        val session = sessionManager.current()
            ?: throw IllegalStateException("No session — the door is closed.")
        var have = if (dest.isFile) dest.length() else 0L
        val connection = (URL("$baseUrl/api/v1/nav/packs/$id").openConnection()
            as HttpURLConnection).apply {
            requestMethod = "GET"
            connectTimeout = 15_000
            readTimeout = 60_000
            setRequestProperty("Authorization", "Bearer ${session.tokens.accessToken}")
            if (have > 0) setRequestProperty("Range", "bytes=$have-")
        }
        try {
            val code = connection.responseCode
            if (code != 200 && code != 206) {
                val text = connection.errorStream?.bufferedReader()?.use { it.readText() }.orEmpty()
                val message = runCatching { JSONObject(text).optString("error") }
                    .getOrNull()?.takeIf { it.isNotBlank() }
                    ?: "The Core answered $code."
                throw IllegalStateException(message)
            }
            // A 200 to a ranged request means the whole body is
            // coming — start the file over.
            val append = code == 206 && have > 0
            if (!append) have = 0
            val total = connection.getHeaderField("Content-Range")
                ?.substringAfter('/')?.toLongOrNull()
                ?: (have + connection.contentLengthLong.coerceAtLeast(0))
            dest.parentFile?.mkdirs()
            connection.inputStream.use { input ->
                java.io.RandomAccessFile(dest, "rw").use { out ->
                    out.seek(have)
                    val buffer = ByteArray(256 * 1024)
                    var read = input.read(buffer)
                    while (read >= 0) {
                        out.write(buffer, 0, read)
                        have += read
                        onProgress(have, total)
                        read = input.read(buffer)
                    }
                    out.setLength(have)
                }
            }
            have
        } finally {
            connection.disconnect()
        }
    }

    private suspend fun request(method: String, path: String): String =
        requestWithBody(method, path, null)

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

/**
 * The probe channel — anonymous by construction.
 *
 * This sender is deliberately NOT the repository: it holds no
 * SessionManager, sets no Authorization header, and its payload
 * (see Probe) holds nothing that can name a member. Probes ride
 * while navigating, only from trips whose driver turned the
 * traffic switch on, trimmed away from every trip's start and
 * end. The Core aggregates them in memory, publishes a segment
 * only at three distinct trips, and forgets within fifteen
 * minutes. Sending is fire-and-forget: a failed probe is a
 * dropped pebble, never an error the driver sees.
 */
class ProbeSender(private val baseUrl: String = "http://127.0.0.1:7331") {

    suspend fun send(pack: String, probes: List<Probe>) {
        if (probes.isEmpty()) return
        withContext(Dispatchers.IO) {
            runCatching {
                val array = JSONArray()
                for (probe in probes) {
                    array.put(
                        JSONObject()
                            .put("edge", probe.edgeId)
                            .put("speed_kmh", probe.speedKmh)
                            .put("bucket", probe.bucket)
                            .put("salt", probe.salt),
                    )
                }
                val body = JSONObject().put("pack", pack).put("probes", array).toString()
                val connection = (URL("$baseUrl/api/v1/nav/probes").openConnection()
                    as HttpURLConnection).apply {
                    requestMethod = "POST"
                    connectTimeout = 5_000
                    readTimeout = 5_000
                    doOutput = true
                    setRequestProperty("Content-Type", "application/json")
                    // No Authorization. Ever. That is the point.
                }
                try {
                    connection.outputStream.use { it.write(body.toByteArray(Charsets.UTF_8)) }
                    connection.responseCode // read to complete the exchange
                } finally {
                    connection.disconnect()
                }
            }
        }
    }
}

private fun JSONArray?.toStrings(): List<String> {
    if (this == null) return emptyList()
    return (0 until length()).mapNotNull { optString(it).takeIf { s -> s.isNotBlank() } }
}
