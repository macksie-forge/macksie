package com.macksie.app.ivy

import org.json.JSONObject
import java.net.URLEncoder

/**
 * Ivy on the phone (Run #3, Lane 1b): the pure shape of the Core's
 * Ivy commons roads (core/src/routes/ivy.rs, landed in Lane 1a).
 *
 * The feeds are Following and Latest only — newest first, cursor
 * paginated, no ranking of any kind. A like is a 👍 Rise through the
 * Ten Marks; there is no separate like counter, so a clip carries
 * the whole MarkCounts and the Rise count is the one the button
 * speaks. Everything in this file is plain logic — parsing, paging,
 * follow state, Rise toggling, preload windows, upload shaping —
 * so it can be pinned by unit tests without a phone or a Core.
 */

/** The two feeds, in the order the switcher speaks them. */
enum class IvyFeedKind(val label: String, val path: String) {
    FOLLOWING("Following", "/api/v1/ivy/feed/following"),
    LATEST("Latest", "/api/v1/ivy/feed/latest"),
}

/** The Ten Marks' counts, raw and never blended (table.rs MarkCounts). */
data class IvyMarkCounts(
    val rise: Int = 0,
    val sink: Int = 0,
    val witness: Int = 0,
    val protect: Int = 0,
    val flag: Int = 0,
    val dispute: Int = 0,
    val appeal: Int = 0,
    val validate: Int = 0,
    val quarantine: Int = 0,
    val redeem: Int = 0,
) {
    companion object {
        fun parse(json: JSONObject?): IvyMarkCounts {
            if (json == null) return IvyMarkCounts()
            return IvyMarkCounts(
                rise = json.optInt("rise"),
                sink = json.optInt("sink"),
                witness = json.optInt("witness"),
                protect = json.optInt("protect"),
                flag = json.optInt("flag"),
                dispute = json.optInt("dispute"),
                appeal = json.optInt("appeal"),
                validate = json.optInt("validate"),
                quarantine = json.optInt("quarantine"),
                redeem = json.optInt("redeem"),
            )
        }
    }
}

/** One clip as a feed speaks of it: the signed video record, flat,
 *  plus its mark counts and standing comment count (FeedClip). */
data class IvyClip(
    val videoId: String,
    val title: String,
    val description: String,
    val format: String,
    val durationSeconds: Long,
    val fileName: String,
    val audience: String,
    val authorIdentity: String,
    val createdAtUnix: Long,
    val width: Int,
    val height: Int,
    val coverFileName: String?,
    val markCounts: IvyMarkCounts,
    val commentCount: Int,
) {
    /** The caption the overlay speaks: the title, then the words. */
    val caption: String get() = if (description.isBlank()) title else "$title — $description"

    val isVertical: Boolean get() = height > width

    companion object {
        fun parse(json: JSONObject): IvyClip = IvyClip(
            videoId = json.optString("video_id"),
            title = json.optString("title"),
            description = json.optString("description"),
            format = json.optString("format"),
            durationSeconds = json.optLong("duration_seconds"),
            fileName = json.optString("file_name"),
            audience = json.optString("audience", "private"),
            authorIdentity = json.optString("author_identity"),
            createdAtUnix = json.optLong("created_at_unix"),
            width = json.optInt("width"),
            height = json.optInt("height"),
            coverFileName = json.optString("cover_file_name").takeIf {
                it.isNotBlank() && it != "null" && !json.isNull("cover_file_name")
            },
            markCounts = IvyMarkCounts.parse(json.optJSONObject("mark_counts")),
            commentCount = json.optInt("comment_count"),
        )
    }
}

/** One comment on a clip (IvyComment). */
data class IvyComment(
    val commentId: String,
    val videoId: String,
    val parentCommentId: String?,
    val body: String,
    val authorIdentity: String,
    val createdAtUnix: Long,
    val held: Boolean,
) {
    companion object {
        fun parse(json: JSONObject): IvyComment = IvyComment(
            commentId = json.optString("comment_id"),
            videoId = json.optString("video_id"),
            parentCommentId = if (json.isNull("parent_comment_id")) null
                else json.optString("parent_comment_id").takeIf { it.isNotBlank() },
            body = json.optString("body"),
            authorIdentity = json.optString("author_identity"),
            createdAtUnix = json.optLong("created_at_unix"),
            held = json.optBoolean("held"),
        )
    }
}

/** One page of a feed: its clips and the cursor that names its end. */
data class IvyFeedPage(
    val items: List<IvyClip>,
    val nextCursor: String?,
) {
    companion object {
        fun parse(json: JSONObject): IvyFeedPage {
            val array = json.optJSONArray("items")
            val items = if (array == null) emptyList()
                else (0 until array.length()).mapNotNull { array.optJSONObject(it) }
                    .map { IvyClip.parse(it) }
            return IvyFeedPage(
                items = items,
                nextCursor = if (json.isNull("next_cursor")) null
                    else json.optString("next_cursor").takeIf { it.isNotBlank() },
            )
        }
    }
}

/** A creator's page: the creator, their follower count, their clips. */
data class IvyCreatorPage(
    val creator: String,
    val followerCount: Int,
    val page: IvyFeedPage,
) {
    companion object {
        fun parse(json: JSONObject): IvyCreatorPage = IvyCreatorPage(
            creator = json.optString("creator"),
            followerCount = json.optInt("follower_count"),
            page = IvyFeedPage.parse(json),
        )
    }
}

/** The like road's answer: whether the Rise now stands, the whole
 *  counts after the toggle, and the marks this viewer has placed. */
data class IvyLikeResult(
    val placed: Boolean,
    val counts: IvyMarkCounts,
    val viewerMarks: List<String>,
) {
    companion object {
        fun parse(json: JSONObject): IvyLikeResult {
            val marks = json.optJSONArray("viewer_marks")
            return IvyLikeResult(
                placed = json.optBoolean("placed"),
                counts = IvyMarkCounts.parse(json.optJSONObject("counts")),
                viewerMarks = if (marks == null) emptyList()
                    else (0 until marks.length()).map { marks.optString(it) },
            )
        }
    }
}

/** Cursor handling, in the Core's own shape: "{created_at}:{video_id}". */
object IvyCursor {
    fun parse(cursor: String?): Pair<Long, String>? {
        if (cursor.isNullOrBlank()) return null
        val at = cursor.substringBefore(':', "").toLongOrNull() ?: return null
        val id = cursor.substringAfter(':', "")
        if (id.isBlank()) return null
        return at to id
    }

    fun isValid(cursor: String?): Boolean = parse(cursor) != null

    /** The cursor a clip leaves behind it, for building the next ask. */
    fun of(clip: IvyClip): String = "${clip.createdAtUnix}:${clip.videoId}"
}

/** Feed paging state: the clips in hand, in the Core's order, and
 *  the cursor for the next page. Pages append; a clip never stands
 *  twice; a page whose cursor repeats the one in hand ends the road
 *  instead of looping forever. */
class IvyFeedState {
    var items: List<IvyClip> = emptyList()
        private set
    var nextCursor: String? = null
        private set
    /** The clips this viewer has Risen, by video id. */
    var risen: Set<String> = emptySet()
        private set

    val hasMore: Boolean get() = nextCursor != null

    fun reset() {
        items = emptyList()
        nextCursor = null
    }

    /** Lay a page down. Returns how many clips were genuinely new. */
    fun applyPage(page: IvyFeedPage, usedCursor: String?): Int {
        val seen = items.map { it.videoId }.toHashSet()
        val fresh = page.items.filter { seen.add(it.videoId) }
        items = items + fresh
        // A next cursor that merely repeats the cursor we just spent
        // would page in circles — the road ends there, honestly.
        nextCursor = page.nextCursor?.takeIf { it != usedCursor }
        return fresh.size
    }

    /** Should the next page be asked for? Near the end, with a road on. */
    fun shouldLoadMore(currentIndex: Int, threshold: Int = 2): Boolean =
        hasMore && items.isNotEmpty() && currentIndex >= items.size - 1 - threshold

    /** The optimistic Rise toggle, before the Core answers: the
     *  count moves by one in the direction the toggle will land. */
    fun optimisticRise(videoId: String): IvyClip? {
        val clip = items.firstOrNull { it.videoId == videoId } ?: return null
        val nowRisen = videoId !in risen
        risen = if (nowRisen) risen + videoId else risen - videoId
        val updated = clip.copy(
            markCounts = clip.markCounts.copy(
                rise = (clip.markCounts.rise + if (nowRisen) 1 else -1).coerceAtLeast(0),
            ),
        )
        items = items.map { if (it.videoId == videoId) updated else it }
        return updated
    }

    /** The Core's word after a Rise toggle: counts and standing, whole. */
    fun applyLikeResult(videoId: String, result: IvyLikeResult) {
        risen = if ("rise" in result.viewerMarks) risen + videoId else risen - videoId
        items = items.map {
            if (it.videoId == videoId) it.copy(markCounts = result.counts) else it
        }
    }

    /** A comment landed: the standing count rises by one. */
    fun noteCommentPosted(videoId: String) {
        items = items.map {
            if (it.videoId == videoId) it.copy(commentCount = it.commentCount + 1) else it
        }
    }
}

/** Follow state: the creators this member follows, as the Core lists them. */
object IvyFollows {
    fun parse(json: JSONObject): List<String> {
        val array = json.optJSONArray("follows") ?: return emptyList()
        return (0 until array.length()).map { array.optString(it) }.filter { it.isNotBlank() }
    }

    fun isFollowing(follows: List<String>, creator: String): Boolean = creator in follows

    /** The Core refuses a self-follow; the client says so first, plainly. */
    fun followProblem(follows: List<String>, creator: String, ownName: String?): String? = when {
        creator.isBlank() -> "No creator was named."
        ownName != null && creator == ownName -> "You cannot follow yourself."
        creator in follows -> null // already following: the Core's follow is idempotent
        else -> null
    }
}

/** The preload plan: which clip plays, which one the player queues
 *  behind it, and which head the Range prefetch warms. One clip
 *  ahead — the next one only, never a speculative binge. */
object IvyPreload {
    /** The head the prefetch asks for: the first 256 KiB, by Range. */
    const val HEAD_BYTES: Long = 256 * 1024

    fun rangeHeader(): String = "bytes=0-${HEAD_BYTES - 1}"

    /** The playlist window for the player: the clip itself, then the
     *  next clip when one stands — ExoPlayer buffers a queued item
     *  ahead, which is the preload the house player already knows. */
    fun window(items: List<IvyClip>, index: Int): List<IvyClip> {
        if (index !in items.indices) return emptyList()
        return listOfNotNull(items[index], items.getOrNull(index + 1))
    }

    /** The clip whose head the Range prefetch warms: the next one. */
    fun prefetchTarget(items: List<IvyClip>, index: Int): IvyClip? =
        if (index in items.indices) items.getOrNull(index + 1) else null
}

/** Upload shaping: the create road's body, exactly as the Core reads
 *  it (CreateVideoRequest), plus the client-side guards that mirror
 *  the Core's own refusals so the member hears them before the road. */
object IvyUpload {
    const val MAX_VIDEO_BYTES: Long = 64L * 1024 * 1024

    /** The format a measured length belongs to, by the Core's limits. */
    fun formatForDuration(durationSeconds: Long): String = when {
        durationSeconds <= 30 -> "short"
        durationSeconds <= 300 -> "medium"
        else -> "long"
    }

    fun extensionOf(fileName: String): String =
        fileName.substringAfterLast('.', "").lowercase()

    /** A plain refusal, or null when the upload may go. Mirrors the
     *  Core: MP4/WebM/Ogg only, 64 MiB at most, and a public clip
     *  needs the rights attestation spoken first. */
    fun problem(
        title: String,
        fileName: String,
        fileBytes: Long,
        durationSeconds: Long,
        audience: String,
        rightsAttested: Boolean,
    ): String? = when {
        title.isBlank() -> "Give the clip a title — its caption starts there."
        fileBytes <= 0 -> "That video could not be read."
        fileBytes > MAX_VIDEO_BYTES -> "Video exceeds the 64 MiB upload limit."
        durationSeconds <= 0 -> "The clip's length could not be measured."
        extensionOf(fileName) !in setOf("mp4", "webm", "ogv", "ogg") ->
            "Ivy takes MP4, WebM, or Ogg video."
        audience == "public" && !rightsAttested ->
            "Confirm that you have the rights or permission to share a public video."
        else -> null
    }

    fun buildBody(
        title: String,
        description: String,
        durationSeconds: Long,
        audience: String,
        rightsAttested: Boolean,
        fileName: String,
        fileBase64: String,
        width: Int,
        height: Int,
        coverBase64: String?,
        coverFileName: String?,
    ): JSONObject {
        val body = JSONObject()
            .put("title", title.trim())
            .put("description", description.trim())
            .put("format", formatForDuration(durationSeconds))
            .put("duration_seconds", durationSeconds)
            .put("audience", audience)
            .put("rights_attested", rightsAttested)
            .put("adult_content", false)
            .put("file_name", fileName)
            .put("file_base64", fileBase64)
            .put("width", width)
            .put("height", height)
        if (coverBase64 != null && coverFileName != null) {
            body.put("cover_base64", coverBase64)
            body.put("cover_file_name", coverFileName)
        }
        return body
    }

    /** The publish road's body: the attestation, spoken at publish. */
    fun publishBody(rightsAttested: Boolean): JSONObject =
        JSONObject().put("rights_attested", rightsAttested)
}

/** Held comments and the owner's release valve (Run #9, Lane C):
 *  the roads the Core grew for the clip's owner, and the one rule
 *  the face follows — the valve stands only on your own clips.
 *  The Core enforces the same rule: another member's held list
 *  answers 404, exactly like a clip that does not exist. */
object IvyHeld {
    fun heldCommentsPath(videoId: String): String =
        "/api/v1/ivy/videos/${URLEncoder.encode(videoId, "UTF-8")}/comments/held"

    fun placeHeldCommentPath(videoId: String, commentId: String): String =
        "/api/v1/ivy/videos/${URLEncoder.encode(videoId, "UTF-8")}/comments/" +
            "${URLEncoder.encode(commentId, "UTF-8")}/place"

    /** The place road's body, the held video road's own shape:
     *  place publishes the comment; refusing removes it. */
    fun placeBody(place: Boolean): JSONObject = JSONObject().put("place", place)

    /** The valve stands only where the signed-in member owns the
     *  clip — the screen asks before it ever calls the road. */
    fun canReview(clip: IvyClip, ownName: String?): Boolean =
        !ownName.isNullOrBlank() && clip.authorIdentity == ownName

    /** The held words out of a comment list, in the order spoken. */
    fun heldOnly(comments: List<IvyComment>): List<IvyComment> =
        comments.filter { it.held }
}
