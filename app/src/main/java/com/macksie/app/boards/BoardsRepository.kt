package com.macksie.app.boards

import com.macksie.app.auth.SessionManager
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL

/**
 * A board founded by a seed, as the list speaks of it: the gift it
 * grew from, the Plaza topic it lives in, and the pair whose seed
 * and answer founded it.
 */
data class BoardSummary(
    /** The gift's wire word: "Time", "Talent", or "Treasure". */
    val gift: String,
    val topicId: String,
    val name: String,
    val inviter: String,
    val invitee: String,
    val foundedAtUnix: Long,
)

/** One post on a board, in the order it was spoken. */
data class BoardPost(
    val postId: String,
    val author: String,
    val body: String,
    val createdAtUnix: Long,
)

/** A board read whole: its standing, its rules, and its posts —
 *  the seed first, the answer second, then whatever grows. */
data class BoardDetail(
    val summary: BoardSummary,
    val rules: String,
    val posts: List<BoardPost>,
)

/**
 * The seed boards — the commons reading space. Boards are the
 * Core's public record inside the kingdom (every member reads the
 * same boards), so, like the Table, this repository keeps no Room
 * table of its own: reads go to the Core each time and a per-phone
 * copy could only drift from the common truth.
 */
interface BoardsRepository {
    /** Every board a seed has founded, in founding order. */
    suspend fun boards(): List<BoardSummary>

    /** One board read whole. Throws if no seed founded it. */
    suspend fun board(topicId: String): BoardDetail
}

class HttpBoardsRepository(
    private val baseUrl: String,
    private val sessionManager: SessionManager,
) : BoardsRepository {

    override suspend fun boards(): List<BoardSummary> {
        val json = get("/api/v1/boards")
        val boardsJson = json.getJSONArray("boards")
        return (0 until boardsJson.length()).map { index ->
            parseSummary(boardsJson.getJSONObject(index))
        }
    }

    override suspend fun board(topicId: String): BoardDetail {
        val json = get("/api/v1/boards/$topicId")
        val topic = json.getJSONObject("topic")
        val postsJson = json.getJSONArray("posts")
        return BoardDetail(
            summary = parseSummary(json.getJSONObject("board")),
            rules = topic.optString("rules"),
            posts = (0 until postsJson.length()).map { index ->
                val post = postsJson.getJSONObject(index)
                BoardPost(
                    postId = post.getString("post_id"),
                    author = post.getString("author"),
                    body = post.optString("body"),
                    createdAtUnix = post.optLong("created_at_unix"),
                )
            },
        )
    }

    private fun parseSummary(json: JSONObject): BoardSummary = BoardSummary(
        gift = json.optString("gift"),
        topicId = json.getString("topic_id"),
        name = json.optString("name"),
        inviter = json.getString("inviter"),
        invitee = json.getString("invitee"),
        foundedAtUnix = json.optLong("founded_at_unix"),
    )

    private suspend fun get(path: String): JSONObject {
        val session = sessionManager.current()
            ?: throw HttpFailure(401, "There is no session to read with.")
        return withContext(Dispatchers.IO) {
            val connection = URL(baseUrl.trimEnd('/') + path)
                .openConnection() as HttpURLConnection
            try {
                connection.requestMethod = "GET"
                connection.connectTimeout = 10_000
                connection.readTimeout = 10_000
                connection.setRequestProperty(
                    "Authorization",
                    "Bearer ${session.tokens.accessToken}",
                )
                val code = connection.responseCode
                val text = (
                    if (code in 200..299) connection.inputStream else connection.errorStream
                    )?.bufferedReader()?.readText().orEmpty()
                if (code !in 200..299) {
                    val message = runCatching {
                        JSONObject(text).optString("error")
                    }.getOrNull()?.takeIf { it.isNotBlank() }
                        ?: "The boards answered $code."
                    throw HttpFailure(code, message)
                }
                JSONObject(text)
            } finally {
                connection.disconnect()
            }
        }
    }

    class HttpFailure(val code: Int, message: String) : Exception(message)
}

/**
 * Offline stand-in: the founding pair's three boards, with the
 * founding words standing where the real ones will be read.
 */
class FakeBoardsRepository : BoardsRepository {

    private val summaries = listOf(
        BoardSummary("Time", "fake-board-time", "TIME", "knight", "dame", 1_700_000_000),
        BoardSummary("Talent", "fake-board-talent", "TALENT", "knight", "dame", 1_700_000_000),
        BoardSummary("Treasure", "fake-board-treasure", "TREASURE", "knight", "dame", 1_700_000_000),
    )

    private val words = mapOf(
        "fake-board-time" to (
            "I give my hours. This place was built by hand, and my hands stay on it." +
                "\n\nWhere will your hours go?" to
                "My hours go where they are needed. I come when I am called."),
        "fake-board-talent" to (
            "I give my craft. Machines, games, broken things — I take them apart, and they work again." +
                "\n\nWhat can your hands do?" to
                "My hands mend and make. What is broken, I can often mend."),
        "fake-board-treasure" to (
            "I give my treasure. Three dollars of my own coin is planted first in the Bank." +
                "\n\nWhat is your treasure — the thing you would plant first?" to
                "A small thing, kept long: my grandfather's ring."),
    )

    override suspend fun boards(): List<BoardSummary> = summaries

    override suspend fun board(topicId: String): BoardDetail {
        val summary = summaries.firstOrNull { it.topicId == topicId }
            ?: throw NoSuchElementException("No board stands under that name.")
        val (seed, answer) = words.getValue(topicId)
        return BoardDetail(
            summary = summary,
            rules = "Founded by a seed. The seed was a gift; the answer was a gift. Build here.",
            posts = listOf(
                BoardPost("fake-seed-$topicId", summary.inviter, seed, summary.foundedAtUnix),
                BoardPost("fake-answer-$topicId", summary.invitee, answer, summary.foundedAtUnix),
            ),
        )
    }
}
