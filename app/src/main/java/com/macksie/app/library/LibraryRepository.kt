package com.macksie.app.library

import com.macksie.app.auth.SessionManager
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import java.io.InputStream
import java.io.OutputStream
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder

/**
 * The house Library on the home Core (PHOTOS-AND-FILES.md §2):
 * two shelves over the node's own synced folders, read and
 * added to through the member's session. A refusal arrives in
 * the Core's own plain words and is carried back whole
 * ([LibraryFailure]). Bytes ride their own roads — the listing
 * roads are JSON; the picture/file bytes and the uploads are
 * raw streams, never whole files in memory on the way up.
 */
class LibraryRepository(
    private val sessionManager: SessionManager,
    private val baseUrl: String,
) : PlazaActs {
    class LibraryFailure(message: String) : Exception(message)

    suspend fun summary(): LibrarySummary =
        LibraryWire.parseSummary(requestJson("GET", "/api/v1/library", null))

    /** The pictures timeline, newest first; [query] matches
     *  names, folders, and the member's own labels; [album]
     *  narrows to one album's paths. */
    suspend fun photos(
        offset: Int = 0,
        limit: Int = 60,
        query: String = "",
        album: String? = null,
    ): Pair<List<LibraryEntry>, Int> {
        val params = StringBuilder("?offset=$offset&limit=$limit")
        if (query.isNotBlank()) params.append("&q=").append(enc(query))
        if (album != null) params.append("&album=").append(enc(album))
        return LibraryWire.parseEntries(
            requestJson("GET", "/api/v1/library/photos$params", null),
        )
    }

    /** One folder of the files shelf, folders first. */
    suspend fun files(folder: String = ""): Pair<List<LibraryEntry>, Int> {
        val path = if (folder.isBlank()) {
            "/api/v1/library/files"
        } else {
            "/api/v1/library/files?folder=${enc(folder)}"
        }
        return LibraryWire.parseEntries(requestJson("GET", path, null))
    }

    /** One folder of the music shelf, folders first — the
     *  files road's own shape, over the songs. */
    suspend fun music(folder: String = ""): Pair<List<LibraryEntry>, Int> {
        val path = if (folder.isBlank()) {
            "/api/v1/library/music"
        } else {
            "/api/v1/library/music?folder=${enc(folder)}"
        }
        return LibraryWire.parseEntries(requestJson("GET", path, null))
    }

    suspend fun albums(): List<LibraryAlbum> =
        LibraryWire.parseAlbums(requestJson("GET", "/api/v1/library/albums", null))

    /* The mutation roads answer the album itself (or a plain
       ok for the drop) — the built Core's shape, which wins.
       The list the faces stand on is re-read whole after every
       change, so what the room shows is always the house's
       own current word. */
    suspend fun makeAlbum(name: String): List<LibraryAlbum> {
        requestJson("POST", "/api/v1/library/albums", JSONObject().put("name", name))
        return albums()
    }

    suspend fun albumAdd(albumId: String, path: String): List<LibraryAlbum> {
        requestJson(
            "POST", "/api/v1/library/albums/${enc(albumId)}/add",
            JSONObject().put("path", path),
        )
        return albums()
    }

    suspend fun albumRemove(albumId: String, path: String): List<LibraryAlbum> {
        requestJson(
            "POST", "/api/v1/library/albums/${enc(albumId)}/remove",
            JSONObject().put("path", path),
        )
        return albums()
    }

    suspend fun albumDrop(albumId: String): List<LibraryAlbum> {
        requestJson("POST", "/api/v1/library/albums/${enc(albumId)}/drop", JSONObject())
        return albums()
    }

    /** Set one entry's whole label set — the member's own words
     *  on their own picture. */
    suspend fun setLabels(shelf: String, path: String, labels: List<String>) {
        val payload = JSONObject()
            .put("shelf", shelf)
            .put("path", path)
            .put("labels", JSONArray().apply { labels.forEach { put(it) } })
        requestJson("POST", "/api/v1/library/label", payload)
    }

    suspend fun rescan() {
        requestJson("POST", "/api/v1/library/rescan", JSONObject())
    }

    // -- the Plaza wall (space 12) ---------------------------
    //
    // Pictures are private by default. The owner picks one,
    // the Core strips a copy at publish and hangs only that
    // copy on the wall; unpublishing takes the copy down. The
    // gates are the Core's (family, then the owner, then the
    // kind), and every refusal is carried back whole in
    // [LibraryFailure], as everywhere in this room. The wall
    // itself — the list and the copies' bytes — is readable
    // by every member of the node.

    /** Put one pictures-shelf picture on the Plaza wall. */
    override suspend fun publish(path: String): PlazaEntry =
        PlazaWire.parsePublishAnswer(
            requestJson("POST", "/api/v1/library/publish", PlazaWire.buildPathBody(path)),
        )

    /** Take one picture down from the Plaza wall: the wall
     *  entry goes and the stripped copy is deleted. */
    override suspend fun unpublish(path: String): PlazaEntry =
        PlazaWire.parseUnpublishAnswer(
            requestJson("POST", "/api/v1/library/unpublish", PlazaWire.buildPathBody(path)),
        )

    /** The wall as it stands: every published picture,
     *  newest first. */
    override suspend fun plazaWall(): PlazaWall =
        PlazaWire.parseWall(requestJson("GET", "/api/v1/library/plaza", null))

    /** One wall picture's bytes: the stripped copy alone,
     *  through the wall's own bytes road — never the
     *  original's bytes from the shelf. */
    override suspend fun plazaBytes(id: String): ByteArray {
        val session = sessionManager.current()
            ?: throw LibraryFailure("There is no session to speak with.")
        return withContext(Dispatchers.IO) {
            val connection = open(PlazaWire.plazaBytesPath(id), session.tokens.accessToken)
            try {
                connection.requestMethod = "GET"
                val code = connection.responseCode
                if (code !in 200..299) throw failureOf(connection, code)
                connection.inputStream.use { it.readBytes() }
            } catch (e: LibraryFailure) {
                throw e
            } catch (e: java.io.IOException) {
                throw LibraryFailure("The road home is closed just now.")
            } finally {
                connection.disconnect()
            }
        }
    }

    // -- the Workbench versions (§4.4, W3) --------------------
    //
    // A version is a snapshot of one file's bytes, resting in
    // the node's own keeping. The versions roads are a work
    // room: a family account is refused on every one of them
    // with the Versions sentence (LibraryWords), while the
    // shelves themselves stand. Every refusal is carried back
    // whole in [LibraryFailure], as everywhere in this room.

    /** Take a version of one file as it stands now, named
     *  in my own plain words. [shelf] is said only when the
     *  path stands on both shelves and the Core asks which. */
    suspend fun takeVersion(path: String, note: String, shelf: String? = null): FileVersion =
        LibraryWire.parseVersionAnswer(
            requestJson(
                "POST", "/api/v1/library/versions",
                LibraryWire.buildVersionBody(path, note, shelf),
            ),
        )

    /** One file's versions, newest first. */
    suspend fun versions(path: String): List<FileVersion> =
        LibraryWire.parseVersionList(
            requestJson("GET", "/api/v1/library/versions?path=${enc(path)}", null),
        )

    /** Write one version's bytes back over its file: the
     *  file's words become the version's words. */
    suspend fun restoreVersion(id: String): FileVersion =
        LibraryWire.parseVersionAnswer(
            requestJson("POST", "/api/v1/library/versions/${enc(id)}/restore", JSONObject()),
        )

    /** Forget one version: its card and its bytes are
     *  dropped. The file stands untouched. */
    suspend fun forgetVersion(id: String): FileVersion =
        LibraryWire.parseForgotten(
            requestJson("POST", "/api/v1/library/versions/${enc(id)}/forget", JSONObject()),
        )

    /** A picture's or file's bytes, whole. (v1 has no server
     *  thumbnails — the wall samples what it fetches; the
     *  design names the limit.) */
    suspend fun bytes(shelf: String, path: String): ByteArray {
        val session = sessionManager.current()
            ?: throw LibraryFailure("There is no session to speak with.")
        return withContext(Dispatchers.IO) {
            val connection = open(
                "/api/v1/library/bytes?shelf=${enc(shelf)}&path=${enc(path)}",
                session.tokens.accessToken,
            )
            try {
                connection.requestMethod = "GET"
                val code = connection.responseCode
                if (code !in 200..299) throw failureOf(connection, code)
                connection.inputStream.use { it.readBytes() }
            } catch (e: java.io.IOException) {
                throw LibraryFailure("The road home is closed just now.")
            } finally {
                connection.disconnect()
            }
        }
    }

    /** Stream a file up to the house. [length] is the source's
     *  byte count when known (−1 when not; the shelves cap the
     *  road either way, and the door streams the body whole,
     *  at home or away). */
    suspend fun upload(
        shelf: String,
        name: String,
        folder: String?,
        source: InputStream,
        length: Long,
    ): UploadAnswer {
        val session = sessionManager.current()
            ?: throw LibraryFailure("There is no session to speak with.")
        val params = StringBuilder("?shelf=${enc(shelf)}&name=${enc(name)}")
        if (!folder.isNullOrBlank()) params.append("&folder=").append(enc(folder))
        return withContext(Dispatchers.IO) {
            val connection = open("/api/v1/library/upload$params", session.tokens.accessToken)
            try {
                connection.requestMethod = "POST"
                connection.doOutput = true
                connection.setRequestProperty("Content-Type", "application/octet-stream")
                if (length > 0) {
                    connection.setFixedLengthStreamingMode(length)
                } else {
                    connection.setChunkedStreamingMode(64 * 1024)
                }
                connection.outputStream.use { out -> copy(source, out) }
                val code = connection.responseCode
                val text = (if (code in 200..299) connection.inputStream else connection.errorStream)
                    ?.bufferedReader()?.readText().orEmpty()
                if (code !in 200..299) {
                    val message = runCatching { JSONObject(text).optString("error") }
                        .getOrNull()?.takeIf { it.isNotBlank() }
                        ?: if (code == 413) {
                            // A size refusal with no words of its
                            // own: the door streams now, so this is
                            // a shelf's own bound, not a door
                            // ceiling — spoken in the Library's words.
                            LibraryWords.UPLOAD_TOO_LARGE_WORDS
                        } else {
                            "The Core answered $code."
                        }
                    throw LibraryFailure(message)
                }
                LibraryWire.parseUploadAnswer(JSONObject(text.ifBlank { "{}" }))
            } catch (e: LibraryFailure) {
                throw e
            } catch (e: java.io.IOException) {
                throw LibraryFailure("The road home is closed just now.")
            } finally {
                connection.disconnect()
            }
        }
    }

    private fun copy(source: InputStream, out: OutputStream) {
        val buffer = ByteArray(64 * 1024)
        while (true) {
            val read = source.read(buffer)
            if (read < 0) break
            out.write(buffer, 0, read)
        }
        out.flush()
    }

    private fun enc(value: String): String = URLEncoder.encode(value, "UTF-8")

    private fun open(path: String, accessToken: String): HttpURLConnection {
        val connection = URL(baseUrl.trimEnd('/') + path).openConnection() as HttpURLConnection
        connection.connectTimeout = 15_000
        connection.readTimeout = 60_000
        connection.setRequestProperty("Authorization", "Bearer $accessToken")
        return connection
    }

    private fun failureOf(connection: HttpURLConnection, code: Int): LibraryFailure {
        val text = runCatching {
            connection.errorStream?.bufferedReader()?.readText().orEmpty()
        }.getOrDefault("")
        val message = runCatching { JSONObject(text).optString("error") }
            .getOrNull()?.takeIf { it.isNotBlank() }
            ?: "The Core answered $code."
        return LibraryFailure(message)
    }

    private suspend fun requestJson(method: String, path: String, payload: JSONObject?): JSONObject {
        val session = sessionManager.current()
            ?: throw LibraryFailure("There is no session to speak with.")
        return withContext(Dispatchers.IO) {
            val connection = open(path, session.tokens.accessToken)
            try {
                connection.requestMethod = method
                if (payload != null) {
                    connection.doOutput = true
                    connection.setRequestProperty("Content-Type", "application/json")
                    connection.outputStream.use {
                        it.write(payload.toString().toByteArray(Charsets.UTF_8))
                    }
                }
                val code = connection.responseCode
                val text = (if (code in 200..299) connection.inputStream else connection.errorStream)
                    ?.bufferedReader()?.readText().orEmpty()
                if (code !in 200..299) {
                    val message = runCatching { JSONObject(text).optString("error") }
                        .getOrNull()?.takeIf { it.isNotBlank() }
                        ?: "The Core answered $code."
                    throw LibraryFailure(message)
                }
                JSONObject(text.ifBlank { "{}" })
            } catch (e: LibraryFailure) {
                throw e
            } catch (e: java.io.IOException) {
                throw LibraryFailure("The road home is closed just now.")
            } finally {
                connection.disconnect()
            }
        }
    }
}
