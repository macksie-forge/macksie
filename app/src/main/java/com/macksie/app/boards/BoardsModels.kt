package com.macksie.app.boards

import org.json.JSONObject

/**
 * THE BOARDS — the commons reading-and-speaking space
 * (core/src/routes/boards.rs, read whole). Every seed+answer
 * pair founds a board at the door: the seed text is its first
 * post and the answer its second, exactly as they were
 * planted. Any member may read any founded board, and any
 * member may speak on one — the session names the author, no
 * name travels in the body. A topic id no seed founded is not
 * a board and answers with the Core's own 404 sentence.
 *
 * Wire shapes (boards.rs, field for field):
 *  list  {member, boards: [{gift, topic_id, name, inviter,
 *         invitee, founded_at_unix}]} — the gift rides as the
 *         Core's small word: "time", "talent", "treasure".
 *  read  {member, board: <the same summary>, topic: {name,
 *         rules}, posts: [{post_id, author, body,
 *         created_at_unix, held, placed_by, refused_by}]}
 *  post answer: one post, in the read's post shape.
 *
 * Moderation rides the shapes, never a second surface: a
 * demoted member's post is born held — it stands in the
 * record, marked, for its author to see, and is withheld
 * from every other reader until a seated Table member
 * places it (placed_by names the placer). A frozen account
 * may read but may not speak, in the Table's own sentence.
 * Replies (Run #10, Lane C): a post may name the post it
 * answers in `parent_post_id` — one level deep, as comments
 * stand everywhere in the kingdom. A reply is a post in its
 * own right in the board's flat line; the face nests it under
 * its parent by the field. Posts written before replies
 * existed carry no parent field at all and parse parentless.
 * There is no pagination: a read carries the board's whole
 * standing line of posts.
 *
 * Family: the Core speaks no family refusal on these roads,
 * and the face stands in the KNOW space (space 4), which
 * stands PRESENT in the family version — the BoardsPanel
 * renders for a kid exactly as for a grown-up, by design.
 * A kid's own answers found no public boards (their gifts
 * stay inside the family), but the founded boards are the
 * commons, and the Core lets every member read them.
 * Parsed null-tolerantly, house style.
 */

/** A board founded by a seed, as the list speaks of it: the
 *  gift it grew from, the Plaza topic it lives in, and the
 *  pair whose seed and answer founded it. */
data class BoardSummary(
    /** The gift's wire word: "time", "talent", or "treasure". */
    val gift: String,
    val topicId: String,
    val name: String,
    val inviter: String,
    val invitee: String,
    val foundedAtUnix: Long,
)

/** One post on a board, in the order it was spoken. A held
 *  post reaches a reader only when the reader is its author;
 *  [placedBy] names the seated member who placed a held post
 *  into the open, [refusedBy] the one who refused it. */
data class BoardPost(
    val postId: String,
    /** The post this post replies to; null for a top-level
     *  post, including every post written before replies. */
    val parentPostId: String? = null,
    val author: String,
    val body: String,
    val createdAtUnix: Long,
    val held: Boolean = false,
    val placedBy: String? = null,
    val refusedBy: String? = null,
)

/** A board read whole: its standing, its rules, and its
 *  posts — the seed first, the answer second, then whatever
 *  grows. */
data class BoardDetail(
    val summary: BoardSummary,
    val rules: String,
    val posts: List<BoardPost>,
)

object BoardsWords {
    const val TITLE = "THE BOARDS"

    /** The one plain sentence the face opens with. */
    const val INTRO =
        "Every board was founded at the door by a gift and its answer. Every member may read a board and speak on it."

    /** The Core's sentence for a topic no seed founded, whole. */
    const val NOT_A_BOARD_SENTENCE = "No board stands under that name."

    /** The Core's one vague refusal for a session it does not
     *  accept, whole — the same on every member road. */
    const val NO_SESSION_SENTENCE = "Name or word not accepted."

    /** The Plaza's refusal for a post with no words, or too
     *  many, whole — no full stop, as the Core speaks it. */
    const val EMPTY_POST_SENTENCE = "Post body must be between 1 and 16384 bytes"

    /** The Table's frozen sentence on every speaking road, whole. */
    const val FROZEN_SENTENCE =
        "Your account stands frozen under a Hunt case. You may read, and you may appeal — but you may not speak until the Table has reviewed it."

    /** The list's honest empty state. */
    const val LIST_EMPTY =
        "No boards stand yet. A board is founded at the door, when the third answer lands."

    /** Plain words under the reader's own held post: the Core
     *  withholds it from everyone else until the Table places it. */
    const val HELD_LINE = "Held. Only you can see these words until the Table places them."

    /** The composer field's label (the Commons board face's words). */
    const val POST_HINT = "Say something here"

    /** Who placed a once-held post into the open. */
    fun placedLine(placedBy: String): String = "Placed by $placedBy."

    /** The reply button's plain word. */
    const val REPLY_BUTTON = "REPLY"

    /** The composer's label while a reply stands aimed. */
    const val REPLY_HINT = "Reply here"

    /** Standing over the composer while a reply is aimed. */
    fun replyingLine(author: String): String = "Replying to $author."

    /** Over a reply, naming the post it answers. */
    fun replyLine(author: String): String = "A reply to $author."

    /** Un-aim the composer: the words become a top-level post. */
    const val NOT_A_REPLY = "NOT A REPLY"

    /** The Core's refusal for a reply aimed at a reply, whole. */
    const val TOO_DEEP_SENTENCE = "Replies stand one level deep"
}

object BoardsWire {

    fun parseSummary(json: JSONObject): BoardSummary = BoardSummary(
        gift = json.optString("gift"),
        topicId = json.getString("topic_id"),
        name = json.optString("name"),
        inviter = json.optString("inviter"),
        invitee = json.optString("invitee"),
        foundedAtUnix = json.optLong("founded_at_unix"),
    )

    fun parsePost(json: JSONObject): BoardPost = BoardPost(
        postId = json.getString("post_id"),
        parentPostId = json.optString("parent_post_id").ifBlank { null },
        author = json.getString("author"),
        body = json.optString("body"),
        createdAtUnix = json.optLong("created_at_unix"),
        held = json.optBoolean("held"),
        placedBy = json.optString("placed_by").ifBlank { null },
        refusedBy = json.optString("refused_by").ifBlank { null },
    )

    fun parseList(json: JSONObject): List<BoardSummary> {
        val boardsJson = json.getJSONArray("boards")
        return (0 until boardsJson.length()).map { index ->
            parseSummary(boardsJson.getJSONObject(index))
        }
    }

    fun parseBoard(json: JSONObject): BoardDetail {
        val topic = json.getJSONObject("topic")
        val postsJson = json.getJSONArray("posts")
        return BoardDetail(
            summary = parseSummary(json.getJSONObject("board")),
            rules = topic.optString("rules"),
            posts = (0 until postsJson.length()).map { index ->
                parsePost(postsJson.getJSONObject(index))
            },
        )
    }

    /** The post road's body: the words alone — the session
     *  names the author, no name travels in the body. A reply
     *  adds only its parent's id. */
    fun buildPostBody(body: String, parentPostId: String? = null): JSONObject {
        val json = JSONObject().put("body", body)
        if (parentPostId != null) json.put("parent_post_id", parentPostId)
        return json
    }
}
