package com.macksie.app.joining

import java.io.IOException

/**
 * Offline stand-in in the Core's own fixture voice: a new
 * member whose door has opened, whose step stands until their
 * first comment posts. A member the Core never marked is
 * modelled by [required] = false: no step, and posting one is
 * refused in the Core's own sentence.
 */
class FakeJoiningRepository(
    var required: Boolean = true,
    var ready: Boolean = true,
) : JoiningRepository {

    private var done = false
    private var commentNo = 1

    override suspend fun firstCommentState(): FirstCommentState =
        if (!required) {
            FirstCommentState(required = false, done = true, ready = false)
        } else {
            FirstCommentState(
                required = !done,
                done = done,
                ready = ready,
                topicId = "fake-board-time",
                postId = "fake-seed-fake-board-time",
                firstCommentId = if (done) "fake-first-comment-1" else null,
            )
        }

    override suspend fun postFirstComment(body: String): FirstCommentState {
        if (!required || done) throw IOException(JoiningWords.NO_STEP_SENTENCE)
        if (!ready) throw IOException(JoiningWords.NOT_READY_SENTENCE)
        if (body.isBlank()) throw IOException("Comment body must be between 1 and 8192 bytes")
        done = true
        return FirstCommentState(
            required = false,
            done = true,
            ready = true,
            topicId = "fake-board-time",
            postId = "fake-seed-fake-board-time",
            firstCommentId = "fake-first-comment-${commentNo++}",
        )
    }
}
