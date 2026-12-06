package com.macksie.app.joining

/**
 * The first-comment step of joining. The step is the Core's
 * record, not a phone-side flag: this repository keeps no copy
 * of its own, so a member who finished the step on another
 * device is finished here too, and a member the Core never
 * marked reads `required = false` and is never asked.
 */
interface JoiningRepository {
    /** The signed-in member's first-comment step, as the Core
     *  speaks it. Throws on transport failure. */
    suspend fun firstCommentState(): FirstCommentState

    /** Leave the first comment on the welcome post, through
     *  the normal Plaza comment road the Core keeps. The
     *  answer is the completed step. */
    suspend fun postFirstComment(body: String): FirstCommentState
}
