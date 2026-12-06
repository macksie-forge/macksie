package com.macksie.app.joining

import org.json.JSONObject

/**
 * THE FIRST COMMENT — the last step of joining (Run #10, Lane C;
 * core/src/routes/joining.rs, read whole). A member who joined
 * from this run on is asked — as a real step in the joining
 * sequence, after the door opens — to leave a first comment on
 * the first post of the first board their seeds founded: the
 * welcome surface the joining flow already lands on.
 *
 * Wire shapes (joining.rs, field for field):
 *  state  GET /api/v1/joining/first-comment ->
 *         {member, required, done, ready, topic_id, post_id,
 *          first_comment_id}
 *  post   POST /api/v1/joining/first-comment {body} ->
 *         {member, required: false, done: true,
 *          comment: {comment_id, post_id, author, body,
 *          created_at_unix}, completed_at_unix}
 *
 * `required` is the Core's word, and it is false for every
 * member who joined before this run: the Core lays the step's
 * record only when an activation completes through the accounts
 * door, so an existing member is never asked and never gated —
 * this face renders the step only when the Core says it stands.
 * `ready` says the door has opened and the welcome surface
 * stands; before that the step waits, and posting is refused
 * in the Core's own words.
 */
data class FirstCommentState(
    val required: Boolean,
    val done: Boolean,
    val ready: Boolean,
    val topicId: String? = null,
    val postId: String? = null,
    val firstCommentId: String? = null,
)

object JoiningWords {
    const val TITLE = "YOUR FIRST WORDS"

    /** The one plain sentence the face opens with. */
    const val INTRO =
        "Your door is open and your first board stands. Leave a first comment on its first post — a hello to the commons — and your joining is done."

    /** The composer field's label. */
    const val HINT = "Say hello here"

    /** The post button's word. */
    const val POST_BUTTON = "POST YOUR FIRST COMMENT"

    /** The Core's sentence when no step stands for the member, whole. */
    const val NO_STEP_SENTENCE =
        "No first-comment step stands for you — it belongs to new joins, and yours is done or was never laid."

    /** The Core's sentence when the door has not opened yet, whole. */
    const val NOT_READY_SENTENCE =
        "Your door has not opened yet — answer your seeds first, and your first board will be waiting."
}

object JoiningWire {

    fun parseState(json: JSONObject): FirstCommentState = FirstCommentState(
        required = json.optBoolean("required"),
        done = json.optBoolean("done"),
        ready = json.optBoolean("ready"),
        topicId = json.optString("topic_id").ifBlank { null },
        postId = json.optString("post_id").ifBlank { null },
        firstCommentId = json.optString("first_comment_id").ifBlank { null },
    )

    /** The post road's body: the words alone — the session
     *  names the author and the Core names the welcome post. */
    fun buildPostBody(body: String): JSONObject =
        JSONObject().put("body", body)

    /** A completed step, from the post road's answer. */
    fun parsePosted(json: JSONObject): FirstCommentState = FirstCommentState(
        required = json.optBoolean("required"),
        done = json.optBoolean("done"),
        ready = true,
        firstCommentId = json.optJSONObject("comment")?.optString("comment_id")?.ifBlank { null },
    )
}
