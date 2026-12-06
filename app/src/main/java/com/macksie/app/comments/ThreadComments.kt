package com.macksie.app.comments

import com.macksie.app.auth.SessionManager
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder

/**
 * COMMENTS EVERYWHERE (Run #10, Lane C2): the shared comment
 * substrate the Core grew in Lane C (core/src/routes/comments.rs)
 * — one thread shape on five surfaces: Herald publications, Harp
 * created shows, Library Plaza wall pictures, Work posts, and
 * Forge repos. Reading a thread, speaking on it, the owner's
 * held list, and the owner's release valve (Run #9's valve:
 * place publishes a held comment for every reader, refuse
 * removes it) — exactly the shape Ivy's own comments already
 * speak, now standing on every surface that carries words.
 * Nothing here leaves the member's own Core.
 */

/** One comment on a shared thread (the Core's ThreadComment). */
data class ThreadComment(
    val commentId: String,
    val surface: String,
    val targetId: String,
    val targetOwner: String,
    val parentCommentId: String?,
    val body: String,
    val authorIdentity: String,
    val createdAtUnix: Long,
    val held: Boolean,
) {
    companion object {
        fun parse(json: JSONObject): ThreadComment = ThreadComment(
            commentId = json.optString("comment_id"),
            surface = json.optString("surface"),
            targetId = json.optString("target_id"),
            targetOwner = json.optString("target_owner"),
            parentCommentId = if (json.isNull("parent_comment_id")) null
                else json.optString("parent_comment_id").takeIf { it.isNotBlank() },
            body = json.optString("body"),
            authorIdentity = json.optString("author_identity"),
            createdAtUnix = json.optLong("created_at_unix"),
            held = json.optBoolean("held"),
        )

        fun parseList(array: JSONArray): List<ThreadComment> =
            (0 until array.length()).map { parse(array.optJSONObject(it) ?: JSONObject()) }
    }
}

/** The five surfaces' roads and request bodies, in one place so
 *  the faces and the wire tests read the same words. */
object ThreadCommentRoads {
    const val HERALD = "herald"
    const val HARP = "harp"
    const val LIBRARY = "library"
    const val WORK = "work"
    const val FORGE = "forge"

    /** The words the panel speaks, in the post-sweep voice. */
    const val INTRO = "Comments — what members have said about this, in the order they said it."
    const val EMPTY_WORDS = "No words yet. Speak the first one."
    const val BOX_LABEL = "Add a comment"
    const val BOX_HINT = "Write your comment…"
    const val EMPTY_REFUSAL = "Write a comment first — the comment box is empty."
    const val HELD_HEADING = "Held comments — waiting for you"
    const val HELD_LINE = "Moderation held these words back. Release one to publish it for every reader, or refuse it to remove it."
    const val RELEASE_WORDS = "Release — publish this comment"
    const val REFUSE_WORDS = "Refuse — remove this comment"

    private fun enc(value: String): String = URLEncoder.encode(value, "UTF-8").replace("+", "%20")

    /** The base road of one surface's thread. Forge names its
     *  target with two words (owner and repo name); every other
     *  surface names it with one. */
    fun basePath(surface: String, first: String, second: String = ""): String = when (surface) {
        HERALD -> "/api/v1/herald/publications/${enc(first)}/comments"
        HARP -> "/api/v1/harp/shows/${enc(first)}/comments"
        LIBRARY -> "/api/v1/library/plaza/${enc(first)}/comments"
        WORK -> "/api/v1/work/${enc(first)}/comments"
        FORGE -> "/api/v1/forge/repos/${enc(first)}/${enc(second)}/comments"
        else -> ""
    }

    fun heldPath(surface: String, first: String, second: String = ""): String =
        basePath(surface, first, second) + "/held"

    fun placePath(surface: String, first: String, second: String = "", commentId: String): String =
        basePath(surface, first, second) + "/${enc(commentId)}/place"

    fun postBody(body: String, parentCommentId: String? = null): JSONObject {
        val payload = JSONObject().put("body", body.trim())
        if (!parentCommentId.isNullOrBlank()) payload.put("parent_comment_id", parentCommentId)
        return payload
    }

    fun placeBody(place: Boolean): JSONObject = JSONObject().put("place", place)
}

/** The member's own Core, asked for thread work. One repository
 *  serves every surface; the faces name the surface and target. */
class ThreadCommentsRepository(
    private val sessionManager: SessionManager,
    baseUrl: String,
) {
    private val root = baseUrl.trimEnd('/')

    suspend fun comments(surface: String, first: String, second: String = ""): List<ThreadComment> =
        ThreadComment.parseList(JSONArray(request("GET", ThreadCommentRoads.basePath(surface, first, second), null)))

    /** The owner's held list. The Core answers it only to the
     *  target's owner — anyone else is answered 404, exactly
     *  like a target that does not stand — so a failure here
     *  reads as an empty valve, never as an error to show. */
    suspend fun heldComments(surface: String, first: String, second: String = ""): List<ThreadComment> =
        runCatching {
            ThreadComment.parseList(JSONArray(request("GET", ThreadCommentRoads.heldPath(surface, first, second), null)))
        }.getOrDefault(emptyList())

    suspend fun postComment(
        surface: String,
        first: String,
        second: String = "",
        body: String,
        parentCommentId: String? = null,
    ): ThreadComment = ThreadComment.parse(
        JSONObject(
            request(
                "POST",
                ThreadCommentRoads.basePath(surface, first, second),
                ThreadCommentRoads.postBody(body, parentCommentId).toString(),
            ),
        ),
    )

    suspend fun placeComment(
        surface: String,
        first: String,
        second: String = "",
        commentId: String,
        place: Boolean,
    ): ThreadComment = ThreadComment.parse(
        JSONObject(
            request(
                "POST",
                ThreadCommentRoads.placePath(surface, first, second, commentId),
                ThreadCommentRoads.placeBody(place).toString(),
            ),
        ),
    )

    private suspend fun request(method: String, path: String, payload: String?): String =
        withContext(Dispatchers.IO) {
            val session = sessionManager.current()
                ?: throw IllegalStateException("No session — the door is closed.")
            val connection = (URL(root + path).openConnection() as HttpURLConnection).apply {
                requestMethod = method
                connectTimeout = 10_000
                readTimeout = 30_000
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
