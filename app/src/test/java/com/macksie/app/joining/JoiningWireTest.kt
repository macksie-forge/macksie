package com.macksie.app.joining

import kotlinx.coroutines.runBlocking
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test
import java.io.IOException

/**
 * The first-comment wire, against the Core roads' response
 * shapes (core/src/routes/joining.rs, field for field), in the
 * BoardsWireTest pattern.
 */
class JoiningWireTest {

    @Test fun aNewMembersStandingStepParses() {
        val state = JoiningWire.parseState(JSONObject(
            """{"member":"labpia","required":true,"done":false,"ready":true,"topic_id":"topic-1","post_id":"post-1","first_comment_id":null}"""
        ))
        assertTrue(state.required)
        assertFalse(state.done)
        assertTrue(state.ready)
        assertEquals("topic-1", state.topicId)
        assertEquals("post-1", state.postId)
        assertNull(state.firstCommentId)
    }

    @Test fun anExistingMembersStateAsksNothing() {
        // The answer every member who joined before the step
        // existed reads: no record, no step, nothing asked.
        val state = JoiningWire.parseState(JSONObject(
            """{"member":"labknight","required":false,"done":true,"ready":false,"topic_id":null,"post_id":null}"""
        ))
        assertFalse(state.required)
        assertTrue(state.done)
        assertNull(state.topicId)
        assertNull(state.postId)
    }

    @Test fun postBodyCarriesOnlyTheWords() {
        val body = JoiningWire.buildPostBody("Hello — I am new here.")
        assertEquals(1, body.length())
        assertEquals("Hello — I am new here.", body.getString("body"))
    }

    @Test fun aPostedAnswerParsesAsTheCompletedStep() {
        val state = JoiningWire.parsePosted(JSONObject(
            """{"member":"labpia","required":false,"done":true,"comment":{"comment_id":"c-1","post_id":"post-1","author":"labpia","body":"Hello.","created_at_unix":1796151078},"completed_at_unix":1796151078}"""
        ))
        assertFalse(state.required)
        assertTrue(state.done)
        assertEquals("c-1", state.firstCommentId)
    }

    @Test fun theCoresSentencesStandWhole() {
        assertEquals(
            "No first-comment step stands for you — it belongs to new joins, and yours is done or was never laid.",
            JoiningWords.NO_STEP_SENTENCE,
        )
        assertEquals(
            "Your door has not opened yet — answer your seeds first, and your first board will be waiting.",
            JoiningWords.NOT_READY_SENTENCE,
        )
    }

    @Test fun fakeStepStandsUntilTheFirstCommentPosts() = runBlocking {
        val fake = FakeJoiningRepository()
        val before = fake.firstCommentState()
        assertTrue(before.required)
        assertFalse(before.done)
        val after = fake.postFirstComment("Hello — I am new here.")
        assertTrue(after.done)
        assertFalse(after.required)
        assertEquals("fake-first-comment-1", after.firstCommentId)
        assertFalse(fake.firstCommentState().required)
    }

    @Test fun fakeUnmarkedMemberHasNoStepAndCannotPostOne() = runBlocking {
        val fake = FakeJoiningRepository(required = false)
        val state = fake.firstCommentState()
        assertFalse(state.required)
        assertTrue(state.done)
        try {
            fake.postFirstComment("I was never asked.")
            fail("no step stands for an unmarked member")
        } catch (error: IOException) {
            assertEquals(JoiningWords.NO_STEP_SENTENCE, error.message)
        }
    }
}
