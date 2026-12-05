package com.macksie.app.ivy

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * Ivy logic pins (Run #3, Lane 1b): feed parsing in the Core's own
 * shapes (core/src/routes/ivy.rs — FeedClip is the signed video
 * flattened, plus mark_counts and comment_count), cursor paging
 * with no repeats or loops, follow state, the Rise toggle, the
 * preload window, and upload shaping against the Core's refusals.
 */
class IvyWireTest {

    private fun clipJson(id: String, at: Long, rise: Int = 0, comments: Int = 0) = JSONObject(
        """
        {"video_id":"$id","title":"Clip $id","description":"words $id","format":"short",
         "duration_seconds":12,"file_name":"$id.mp4","file_size_bytes":1000,
         "audience":"public","rights_attested":true,"adult_content":false,
         "author_identity":"ana.macksie.local","created_at_unix":$at,
         "width":720,"height":1280,"cover_file_name":null,"held":false,
         "signature":"sig",
         "mark_counts":{"rise":$rise,"sink":0,"witness":1,"protect":0,"flag":0,
           "dispute":0,"appeal":0,"validate":0,"quarantine":0,"redeem":0},
         "comment_count":$comments}
        """.trimIndent(),
    )

    private fun pageJson(ids: List<Pair<String, Long>>, nextCursor: String?): JSONObject {
        val items = ids.joinToString(",") { (id, at) -> clipJson(id, at).toString() }
        val cursor = nextCursor?.let { "\"$it\"" } ?: "null"
        return JSONObject("""{"items":[$items],"next_cursor":$cursor}""")
    }

    @Test
    fun feedPageParsesTheCoresShape() {
        val page = IvyFeedPage.parse(pageJson(listOf("v2" to 200L, "v1" to 100L), "100:v1"))
        assertEquals(2, page.items.size)
        assertEquals("v2", page.items[0].videoId)
        assertEquals("ana.macksie.local", page.items[0].authorIdentity)
        assertEquals("Clip v2 — words v2", page.items[0].caption)
        assertTrue(page.items[0].isVertical)
        assertEquals("100:v1", page.nextCursor)
        val noCursor = IvyFeedPage.parse(pageJson(listOf("v1" to 100L), null))
        assertNull(noCursor.nextCursor)
    }

    @Test
    fun cursorParsesAndRefusesGarbage() {
        assertEquals(123L to "abc", IvyCursor.parse("123:abc"))
        assertNull(IvyCursor.parse("abc"))
        assertNull(IvyCursor.parse("123:"))
        assertNull(IvyCursor.parse(":abc"))
        assertNull(IvyCursor.parse(null))
        assertNull(IvyCursor.parse(""))
        assertTrue(IvyCursor.isValid("5:v9"))
        assertFalse(IvyCursor.isValid("v9"))
    }

    @Test
    fun pagingAppendsWithoutRepeatsAndEndsOnARepeatedCursor() {
        val state = IvyFeedState()
        val first = IvyFeedPage.parse(pageJson(listOf("v3" to 300L, "v2" to 200L), "200:v2"))
        assertEquals(2, state.applyPage(first, null))
        assertTrue(state.hasMore)
        // The same clip arriving again on the next page never stands twice.
        val second = IvyFeedPage.parse(pageJson(listOf("v2" to 200L, "v1" to 100L), "100:v1"))
        assertEquals(1, state.applyPage(second, "200:v2"))
        assertEquals(listOf("v3", "v2", "v1"), state.items.map { it.videoId })
        // A page that hands back the very cursor we spent ends the road.
        val loop = IvyFeedPage.parse(pageJson(listOf("v0" to 50L), "100:v1"))
        state.applyPage(loop, "100:v1")
        assertFalse(state.hasMore)
    }

    @Test
    fun shouldLoadMoreOnlyNearTheEndWithARoadOn() {
        val state = IvyFeedState()
        assertFalse(state.shouldLoadMore(0))
        state.applyPage(IvyFeedPage.parse(pageJson((1..10).map { "v$it" to it * 100L }, "100:v1")), null)
        assertFalse(state.shouldLoadMore(0))
        assertTrue(state.shouldLoadMore(8))
        assertTrue(state.shouldLoadMore(9))
    }

    @Test
    fun riseToggleMovesTheCountAndTheCoreAnswerSettlesIt() {
        val state = IvyFeedState()
        state.applyPage(
            IvyFeedPage.parse(pageJson(listOf("v1" to 100L), null)),
            null,
        )
        val risen = state.optimisticRise("v1")
        assertEquals(1, risen!!.markCounts.rise)
        assertTrue("v1" in state.risen)
        val unrisen = state.optimisticRise("v1")
        assertEquals(0, unrisen!!.markCounts.rise)
        assertFalse("v1" in state.risen)
        // The Core's answer carries the whole counts and the viewer's marks.
        state.applyLikeResult(
            "v1",
            IvyLikeResult.parse(
                JSONObject(
                    """{"video_id":"v1","mark":"rise","placed":true,
                        "counts":{"rise":7,"sink":1,"witness":0,"protect":0,"flag":0,
                          "dispute":0,"appeal":0,"validate":0,"quarantine":0,"redeem":0},
                        "viewer_marks":["rise"]}""",
                ),
            ),
        )
        assertEquals(7, state.items[0].markCounts.rise)
        assertEquals(1, state.items[0].markCounts.sink)
        assertTrue("v1" in state.risen)
        assertNull(state.optimisticRise("nope"))
    }

    @Test
    fun commentPostedRaisesTheStandingCount() {
        val state = IvyFeedState()
        state.applyPage(IvyFeedPage.parse(pageJson(listOf("v1" to 100L), null)), null)
        assertEquals(0, state.items[0].commentCount)
        state.noteCommentPosted("v1")
        assertEquals(1, state.items[0].commentCount)
        state.noteCommentPosted("nope")
        assertEquals(1, state.items[0].commentCount)
    }

    @Test
    fun followsParseToggleAndRefuseSelfFollow() {
        val follows = IvyFollows.parse(JSONObject("""{"follows":["ana","bo"]}"""))
        assertEquals(listOf("ana", "bo"), follows)
        assertTrue(IvyFollows.isFollowing(follows, "ana"))
        assertFalse(IvyFollows.isFollowing(follows, "cy"))
        assertEquals("You cannot follow yourself.", IvyFollows.followProblem(follows, "me", "me"))
        assertNull(IvyFollows.followProblem(follows, "ana", "me")) // idempotent, like the Core
        assertNull(IvyFollows.followProblem(follows, "cy", "me"))
        assertEquals("No creator was named.", IvyFollows.followProblem(follows, " ", "me"))
    }

    @Test
    fun preloadWindowIsTheClipAndItsSuccessorOnly() {
        val state = IvyFeedState()
        state.applyPage(
            IvyFeedPage.parse(pageJson(listOf("v3" to 300L, "v2" to 200L, "v1" to 100L), null)),
            null,
        )
        val items = state.items
        assertEquals(listOf("v3", "v2"), IvyPreload.window(items, 0).map { it.videoId })
        assertEquals(listOf("v1"), IvyPreload.window(items, 2).map { it.videoId })
        assertEquals(emptyList<IvyClip>(), IvyPreload.window(items, 5))
        assertEquals("v2", IvyPreload.prefetchTarget(items, 0)?.videoId)
        assertNull(IvyPreload.prefetchTarget(items, 2))
        assertEquals("bytes=0-262143", IvyPreload.rangeHeader())
    }

    @Test
    fun uploadGuardsMirrorTheCore() {
        assertNull(IvyUpload.problem("T", "a.mp4", 100, 12, "private", false))
        assertNull(IvyUpload.problem("T", "a.webm", 100, 12, "public", true))
        assertTrue(IvyUpload.problem(" ", "a.mp4", 100, 12, "private", false)!!.contains("title"))
        assertTrue(IvyUpload.problem("T", "a.mov", 100, 12, "private", false)!!.contains("MP4"))
        assertTrue(
            IvyUpload.problem("T", "a.mp4", IvyUpload.MAX_VIDEO_BYTES + 1, 12, "private", false)!!
                .contains("64 MiB"),
        )
        assertTrue(IvyUpload.problem("T", "a.mp4", 100, 12, "public", false)!!.contains("rights"))
        assertEquals("short", IvyUpload.formatForDuration(30))
        assertEquals("medium", IvyUpload.formatForDuration(31))
        assertEquals("medium", IvyUpload.formatForDuration(300))
        assertEquals("long", IvyUpload.formatForDuration(301))
    }

    @Test
    fun uploadBodySpeaksTheCreateRoadsShape() {
        val body = IvyUpload.buildBody(
            title = "  Hello  ",
            description = "words",
            durationSeconds = 42,
            audience = "public",
            rightsAttested = true,
            fileName = "clip.mp4",
            fileBase64 = "AAAA",
            width = 720,
            height = 1280,
            coverBase64 = "BBBB",
            coverFileName = "cover.jpg",
        )
        assertEquals("Hello", body.getString("title"))
        assertEquals("medium", body.getString("format"))
        assertEquals(42L, body.getLong("duration_seconds"))
        assertEquals("public", body.getString("audience"))
        assertTrue(body.getBoolean("rights_attested"))
        assertEquals("BBBB", body.getString("cover_base64"))
        val bare = IvyUpload.buildBody("T", "", 5, "private", false, "a.mp4", "AA", 0, 0, null, null)
        assertFalse(bare.has("cover_base64"))
        assertEquals("short", bare.getString("format"))
    }

    @Test
    fun commentsAndCreatorPagesParse() {
        val comment = IvyComment.parse(
            JSONObject(
                """{"comment_id":"c1","video_id":"v1","parent_comment_id":null,
                    "body":"well climbed","author_identity":"bo.macksie.local",
                    "created_at_unix":9,"held":false,"signature":"s"}""",
            ),
        )
        assertEquals("well climbed", comment.body)
        assertNull(comment.parentCommentId)
        val creator = IvyCreatorPage.parse(
            JSONObject(
                """{"creator":"ana.macksie.local","follower_count":3,
                    "items":[${clipJson("v1", 100L)}],"next_cursor":null}""",
            ),
        )
        assertEquals(3, creator.followerCount)
        assertEquals(1, creator.page.items.size)
    }

    // -- Run #9, Lane C: the held-comment owner's release valve --

    @Test
    fun heldRoadsAreTheCoresOwnRoads() {
        assertEquals(
            "/api/v1/ivy/videos/v1/comments/held",
            IvyHeld.heldCommentsPath("v1"),
        )
        assertEquals(
            "/api/v1/ivy/videos/v1/comments/c1/place",
            IvyHeld.placeHeldCommentPath("v1", "c1"),
        )
        assertTrue(IvyHeld.placeBody(true).getBoolean("place"))
        assertFalse(IvyHeld.placeBody(false).getBoolean("place"))
    }

    @Test
    fun heldValveStandsOnlyOnTheOwnersOwnClip() {
        val clip = IvyClip.parse(clipJson("v1", 10))
        assertTrue(IvyHeld.canReview(clip, clip.authorIdentity))
        assertFalse(IvyHeld.canReview(clip, "someone-else.macksie.local"))
        assertFalse(IvyHeld.canReview(clip, null))
        assertFalse(IvyHeld.canReview(clip, ""))
    }

    @Test
    fun heldOnlyKeepsTheHeldWordsInOrder() {
        fun comment(id: String, held: Boolean) = IvyComment(
            commentId = id,
            videoId = "v1",
            parentCommentId = null,
            body = "words $id",
            authorIdentity = "masked",
            createdAtUnix = 20,
            held = held,
        )
        val all = listOf(comment("a", true), comment("b", false), comment("c", true))
        assertEquals(listOf("a", "c"), IvyHeld.heldOnly(all).map { it.commentId })
    }

    @Test
    fun feedKindsSpeakFollowingFirst() {
        assertEquals(listOf("Following", "Latest"), IvyFeedKind.entries.map { it.label })
        assertEquals("/api/v1/ivy/feed/following", IvyFeedKind.FOLLOWING.path)
        assertEquals("/api/v1/ivy/feed/latest", IvyFeedKind.LATEST.path)
    }
}
