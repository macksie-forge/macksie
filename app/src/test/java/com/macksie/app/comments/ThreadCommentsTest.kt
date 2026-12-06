package com.macksie.app.comments

import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * Comments everywhere pins (Run #10, Lane C2): the shared
 * thread's wire shapes, parsed and built exactly as
 * core/src/routes/comments.rs speaks them — one road per
 * surface, the speak body, and the valve's place body.
 */
class ThreadCommentsTest {

    private fun commentJson(id: String, held: Boolean = false, parent: String? = null) = JSONObject(
        """
        {"comment_id":"$id","surface":"work","target_id":"w-1","target_owner":"dame",
         "parent_comment_id":${parent?.let { "\"$it\"" } ?: "null"},
         "body":"words $id","author_identity":"knight","created_at_unix":1795000100,
         "held":$held,"signature":"sig"}
        """.trimIndent(),
    )

    @Test
    fun commentParsesTheCoresShape() {
        val comment = ThreadComment.parse(commentJson("c-1", parent = "c-0"))
        assertEquals("c-1", comment.commentId)
        assertEquals("work", comment.surface)
        assertEquals("w-1", comment.targetId)
        assertEquals("dame", comment.targetOwner)
        assertEquals("c-0", comment.parentCommentId)
        assertEquals("words c-1", comment.body)
        assertEquals("knight", comment.authorIdentity)
        assertEquals(1795000100L, comment.createdAtUnix)
        assertFalse(comment.held)
        val held = ThreadComment.parse(commentJson("c-2", held = true))
        assertTrue(held.held)
        assertNull(held.parentCommentId)
        val list = ThreadComment.parseList(JSONArray("[${commentJson("c-1")},${commentJson("c-2", held = true)}]"))
        assertEquals(2, list.size)
        assertEquals("c-2", list[1].commentId)
    }

    @Test
    fun roadsNameEverySurface() {
        assertEquals("/api/v1/herald/publications/pub%201/comments", ThreadCommentRoads.basePath("herald", "pub 1"))
        assertEquals("/api/v1/harp/shows/show-1/comments", ThreadCommentRoads.basePath("harp", "show-1"))
        assertEquals("/api/v1/library/plaza/pic-1/comments", ThreadCommentRoads.basePath("library", "pic-1"))
        assertEquals("/api/v1/work/w-1/comments", ThreadCommentRoads.basePath("work", "w-1"))
        assertEquals("/api/v1/forge/repos/knight/my%20repo/comments", ThreadCommentRoads.basePath("forge", "knight", "my repo"))
        assertEquals("", ThreadCommentRoads.basePath("nowhere", "x"))
        assertEquals("/api/v1/work/w-1/comments/held", ThreadCommentRoads.heldPath("work", "w-1"))
        assertEquals(
            "/api/v1/forge/repos/knight/repo/comments/c%209/place",
            ThreadCommentRoads.placePath("forge", "knight", "repo", "c 9"),
        )
    }

    @Test
    fun bodiesCarryTheCoresExactWords() {
        val plain = ThreadCommentRoads.postBody("  hello  ")
        assertEquals("hello", plain.getString("body"))
        assertFalse(plain.has("parent_comment_id"))
        val reply = ThreadCommentRoads.postBody("reply", "c-1")
        assertEquals("c-1", reply.getString("parent_comment_id"))
        assertTrue(ThreadCommentRoads.placeBody(true).getBoolean("place"))
        assertFalse(ThreadCommentRoads.placeBody(false).getBoolean("place"))
    }

    @Test
    fun panelWordsFollowThePostSweepStandard() {
        assertEquals("Add a comment", ThreadCommentRoads.BOX_LABEL)
        assertEquals("Write a comment first — the comment box is empty.", ThreadCommentRoads.EMPTY_REFUSAL)
        assertTrue(ThreadCommentRoads.HELD_LINE.contains("Release one to publish it"))
    }
}
