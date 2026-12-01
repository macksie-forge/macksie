package com.macksie.app.directory

import com.macksie.app.auth.SessionManager
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder

/** The directory roads over the member session (Places
 *  pattern). Business and place ids ride the path with their
 *  colons standing, as the Core's own wire tests speak them. */
class HttpDirectoryRepository(
    private val sessionManager: SessionManager,
    private val baseUrl: String,
) : DirectoryRepository {

    override suspend fun coverage(): DirectoryCoverage =
        DirectoryWire.parseCoverage(request("GET", "/api/v1/directory/coverage", null))

    override suspend fun businessesInPlace(
        placeId: String,
        discussed: Boolean,
        limit: Int,
        before: String?,
    ): BusinessList {
        val path = StringBuilder("/api/v1/directory/places/${enc(placeId)}?limit=$limit")
        if (discussed) path.append("&order=discussed")
        if (before != null) path.append("&before=${enc(before)}")
        return DirectoryWire.parseList(request("GET", path.toString(), null))
    }

    override suspend fun search(
        query: String,
        placeId: String?,
        limit: Int,
        before: String?,
    ): BusinessList {
        val path = StringBuilder("/api/v1/directory/search?q=${enc(query)}&limit=$limit")
        if (placeId != null) path.append("&place=${enc(placeId)}")
        if (before != null) path.append("&before=${enc(before)}")
        return DirectoryWire.parseList(request("GET", path.toString(), null))
    }

    override suspend fun business(bizId: String): BusinessPage =
        DirectoryWire.parsePage(request("GET", "/api/v1/directory/businesses/${enc(bizId)}", null))

    override suspend fun comments(bizId: String, limit: Int, before: String?): DirectoryThread {
        val path = StringBuilder("/api/v1/directory/businesses/${enc(bizId)}/comments?limit=$limit")
        if (before != null) path.append("&before=${enc(before)}")
        return DirectoryWire.parseThread(request("GET", path.toString(), null))
    }

    override suspend fun postComment(
        bizId: String,
        body: String,
        correction: Boolean,
    ): DirectoryComment =
        DirectoryWire.parseSpokenComment(
            request(
                "POST",
                "/api/v1/directory/businesses/${enc(bizId)}/comments",
                DirectoryWire.buildCommentBody(body, correction),
            ),
        )

    override suspend fun mark(bizId: String, postId: String, mark: String): DirectoryMarkAnswer =
        DirectoryWire.parseMarkAnswer(
            request(
                "POST",
                "/api/v1/directory/businesses/${enc(bizId)}/comments/${enc(postId)}/mark",
                DirectoryWire.buildMarkBody(mark),
            ),
        )

    /** URL-encode, keeping the ids' colons standing. */
    private fun enc(value: String): String =
        URLEncoder.encode(value, "UTF-8").replace("%3A", ":").replace("+", "%20")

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
