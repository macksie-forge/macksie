package com.macksie.app.ivy

import android.util.Base64
import com.macksie.app.auth.SessionManager
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.io.File
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder

/**
 * The Ivy commons roads, ridden with the member's session in the
 * MemberRepository pattern: the feeds, a creator's page, follows,
 * comments, the Rise (like) road, upload, and publish — all against
 * the member's own Core, under /api/v1/ivy. A refusal comes back in
 * the Core's own words.
 *
 * Streams and covers are plain GET roads with no session check on
 * the Core's side, so the house player and the cover frames ride
 * their addresses directly; the stream road honours Range, which
 * is what the next clip's head prefetch spends.
 */
class IvyRepository(
    private val sessionManager: SessionManager,
    private val baseUrl: String = "http://127.0.0.1:7331",
) {
    private val root: String get() = baseUrl.trimEnd('/')

    fun streamUrl(videoId: String): String =
        "$root/api/v1/ivy/videos/${URLEncoder.encode(videoId, "UTF-8")}/stream"

    fun coverUrl(videoId: String): String =
        "$root/api/v1/ivy/videos/${URLEncoder.encode(videoId, "UTF-8")}/cover"

    suspend fun feed(kind: IvyFeedKind, cursor: String?, limit: Int = 20): IvyFeedPage {
        val clamped = limit.coerceIn(1, 50)
        val query = StringBuilder("?limit=$clamped")
        if (!cursor.isNullOrBlank()) {
            query.append("&cursor=").append(URLEncoder.encode(cursor, "UTF-8"))
        }
        return IvyFeedPage.parse(JSONObject(request("GET", kind.path + query, null)))
    }

    suspend fun creatorPage(creator: String, cursor: String?, limit: Int = 20): IvyCreatorPage {
        val clamped = limit.coerceIn(1, 50)
        val query = StringBuilder("?limit=$clamped")
        if (!cursor.isNullOrBlank()) {
            query.append("&cursor=").append(URLEncoder.encode(cursor, "UTF-8"))
        }
        val path = "/api/v1/ivy/creators/${URLEncoder.encode(creator, "UTF-8")}$query"
        return IvyCreatorPage.parse(JSONObject(request("GET", path, null)))
    }

    suspend fun follows(): List<String> =
        IvyFollows.parse(JSONObject(request("GET", "/api/v1/ivy/follows", null)))

    suspend fun follow(creator: String): List<String> {
        val body = JSONObject().put("creator", creator).toString()
        return IvyFollows.parse(JSONObject(request("POST", "/api/v1/ivy/follows", body)))
    }

    suspend fun unfollow(creator: String): List<String> {
        val path = "/api/v1/ivy/follows/${URLEncoder.encode(creator, "UTF-8")}"
        return IvyFollows.parse(JSONObject(request("DELETE", path, null)))
    }

    suspend fun comments(videoId: String): List<IvyComment> {
        val body = request("GET", "/api/v1/ivy/videos/${URLEncoder.encode(videoId, "UTF-8")}/comments", null)
        val array = org.json.JSONArray(body)
        return (0 until array.length()).mapNotNull { array.optJSONObject(it) }
            .map { IvyComment.parse(it) }
    }

    /** The held comments on one of the member's own clips (Run
     *  #9, Lane C). The Core answers 404 for a clip that is not the
     *  member's own, exactly as for a clip that does not exist —
     *  that refusal arrives here in the Core's own words. */
    suspend fun heldComments(videoId: String): List<IvyComment> {
        val body = request("GET", IvyHeld.heldCommentsPath(videoId), null)
        val array = org.json.JSONArray(body)
        return (0 until array.length()).mapNotNull { array.optJSONObject(it) }
            .map { IvyComment.parse(it) }
    }

    /** Place a held comment on the member's own clip (publishes
     *  it for every reader), or refuse it (removes it whole). */
    suspend fun placeHeldComment(videoId: String, commentId: String, place: Boolean): IvyComment {
        val path = IvyHeld.placeHeldCommentPath(videoId, commentId)
        return IvyComment.parse(
            JSONObject(request("POST", path, IvyHeld.placeBody(place).toString())),
        )
    }

    suspend fun postComment(videoId: String, text: String): IvyComment {
        val payload = JSONObject().put("body", text.trim()).toString()
        val path = "/api/v1/ivy/videos/${URLEncoder.encode(videoId, "UTF-8")}/comments"
        return IvyComment.parse(JSONObject(request("POST", path, payload)))
    }

    /** A like, by its plain name: the Core toggles a 👍 Rise. */
    suspend fun like(videoId: String): IvyLikeResult {
        val path = "/api/v1/ivy/videos/${URLEncoder.encode(videoId, "UTF-8")}/like"
        return IvyLikeResult.parse(JSONObject(request("POST", path, JSONObject().toString())))
    }

    /**
     * Warm the next clip's head: one Range ask for its first bytes.
     * Returns the status the Core answered (206 is the honest yes),
     * or -1 when the road could not be walked at all. The bytes are
     * read and let go — the player will ask for them again in its
     * own time; this only proves the road and warms the way.
     */
    suspend fun prefetchHead(videoId: String): Int = withContext(Dispatchers.IO) {
        runCatching {
            val connection = (URL(streamUrl(videoId)).openConnection() as HttpURLConnection).apply {
                requestMethod = "GET"
                connectTimeout = 5_000
                readTimeout = 5_000
                setRequestProperty("Range", IvyPreload.rangeHeader())
            }
            val code = connection.responseCode
            if (code in 200..299) {
                connection.inputStream.use { stream ->
                    val buffer = ByteArray(8192)
                    while (stream.read(buffer) != -1) { /* read and let go */ }
                }
            }
            code
        }.getOrDefault(-1)
    }

    /** Upload a picked video file (and an optional picked cover
     *  frame) as one create ask. The file is read whole — the Core's
     *  create road takes base64 — and the 64 MiB guard stands first. */
    suspend fun upload(
        title: String,
        description: String,
        durationSeconds: Long,
        audience: String,
        rightsAttested: Boolean,
        file: File,
        width: Int,
        height: Int,
        cover: File?,
    ): IvyClip {
        val problem = IvyUpload.problem(
            title, file.name, file.length(), durationSeconds, audience, rightsAttested,
        )
        if (problem != null) throw IllegalStateException(problem)
        val fileBase64 = withContext(Dispatchers.IO) {
            Base64.encodeToString(file.readBytes(), Base64.NO_WRAP)
        }
        val coverBase64 = if (cover != null) withContext(Dispatchers.IO) {
            Base64.encodeToString(cover.readBytes(), Base64.NO_WRAP)
        } else null
        val body = IvyUpload.buildBody(
            title = title,
            description = description,
            durationSeconds = durationSeconds,
            audience = audience,
            rightsAttested = rightsAttested,
            fileName = file.name,
            fileBase64 = fileBase64,
            width = width,
            height = height,
            coverBase64 = coverBase64,
            coverFileName = cover?.name,
        )
        val answer = JSONObject(request("POST", "/api/v1/ivy/videos", body.toString()))
        // The create road answers the signed video alone; counts start at none.
        return IvyClip.parse(answer)
    }

    /** Publish a clip that stands private: the explicit creator act. */
    suspend fun publish(videoId: String, rightsAttested: Boolean): IvyClip {
        val path = "/api/v1/ivy/videos/${URLEncoder.encode(videoId, "UTF-8")}/publish"
        val answer = JSONObject(
            request("POST", path, IvyUpload.publishBody(rightsAttested).toString()),
        )
        return IvyClip.parse(answer)
    }

    private suspend fun request(method: String, path: String, payload: String?): String =
        withContext(Dispatchers.IO) {
            val session = sessionManager.current()
                ?: throw IllegalStateException("No session — the door is closed.")
            val connection = (URL(root + path).openConnection() as HttpURLConnection).apply {
                requestMethod = method
                connectTimeout = 10_000
                // Uploads carry a whole clip as base64; give them room.
                readTimeout = 120_000
                setRequestProperty("Authorization", "Bearer ${session.tokens.accessToken}")
                if (payload != null) {
                    doOutput = true
                    setRequestProperty("Content-Type", "application/json")
                }
            }
            if (payload != null) {
                connection.outputStream.use { it.write(payload.toByteArray(Charsets.UTF_8)) }
            }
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
        }
}
