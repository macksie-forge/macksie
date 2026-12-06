package com.macksie.app.boards

import java.io.IOException

/**
 * Offline stand-in: the founding pair's three boards in the
 * Core's own fixture voice (the http_shops planting: knight
 * plants for pia, and her answers found the boards), with
 * the founding words standing where the real ones will be
 * read. Speaking appends the member's own post, standing in
 * the open, exactly as the Core allows; a frozen stand-in
 * is refused in the Table's own sentence, reads untouched.
 */
class FakeBoardsRepository(
    private val me: String = "maxwell",
    var frozen: Boolean = false,
) : BoardsRepository {

    private val summaries = listOf(
        BoardSummary("time", "fake-board-time", "TIME", "knight", "pia", 1_700_000_000),
        BoardSummary("talent", "fake-board-talent", "TALENT", "knight", "pia", 1_700_000_000),
        BoardSummary("treasure", "fake-board-treasure", "TREASURE", "knight", "pia", 1_700_000_000),
    )

    private val words = mapOf(
        "fake-board-time" to ("An hour, freely.\n\nWhat is your hour?" to "My answer, spoken plainly."),
        "fake-board-talent" to ("A skill, shared.\n\nWhat is your skill?" to "My answer, spoken plainly."),
        "fake-board-treasure" to ("A thing, kept.\n\nWhat is your treasure?" to "My answer, spoken plainly."),
    )

    private val spoken = mutableMapOf<String, MutableList<BoardPost>>()
    private var nextPost = 1
    private var clock = 1_700_000_000L

    override suspend fun boards(): List<BoardSummary> = summaries

    override suspend fun board(topicId: String): BoardDetail {
        val summary = summaries.firstOrNull { it.topicId == topicId }
            ?: throw IOException(BoardsWords.NOT_A_BOARD_SENTENCE)
        val (seed, answer) = words.getValue(topicId)
        return BoardDetail(
            summary = summary,
            rules = "Founded by a seed. The seed was a gift; the answer was a gift. Build here.",
            posts = listOf(
                BoardPost(postId = "fake-seed-$topicId", author = summary.inviter, body = seed, createdAtUnix = summary.foundedAtUnix),
                BoardPost(postId = "fake-answer-$topicId", author = summary.invitee, body = answer, createdAtUnix = summary.foundedAtUnix),
            ) + spoken[topicId].orEmpty(),
        )
    }

    override suspend fun post(topicId: String, body: String, parentPostId: String?): BoardPost {
        if (frozen) throw IOException(BoardsWords.FROZEN_SENTENCE)
        if (topicId !in words) throw IOException(BoardsWords.NOT_A_BOARD_SENTENCE)
        if (body.isEmpty() || body.toByteArray(Charsets.UTF_8).size > 16_384) {
            throw IOException(BoardsWords.EMPTY_POST_SENTENCE)
        }
        if (parentPostId != null) {
            val parent = board(topicId).posts.firstOrNull { it.postId == parentPostId }
                ?: throw IOException("Parent post not found")
            if (parent.parentPostId != null) throw IOException(BoardsWords.TOO_DEEP_SENTENCE)
        }
        clock += 60
        val post = BoardPost("fake-post-${nextPost++}", parentPostId, me, body, clock)
        spoken.getOrPut(topicId) { mutableListOf() }.add(post)
        return post
    }
}
