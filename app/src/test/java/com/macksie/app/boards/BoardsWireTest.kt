package com.macksie.app.boards

import com.macksie.app.familymode.FamilyMode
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
 * The boards wire, against the Core roads' ACTUAL response
 * bodies — captured 2026-12-01 from a lab Core (temp state,
 * lab accounts labknight/labpia/labmabel only) driven through
 * plant → answer → list → read → post → re-read, in the
 * PlacesWireTest pattern. The same flow was then driven end
 * to end by the app's own HttpBoardsRepository against that
 * lab Core (scratch live test, passed; not committed — the
 * lab Core does not outlive the run).
 */
class BoardsWireTest {

    private val topicId = "1f53f49c-168f-493d-b8af-6e0e1c4d640c"

    private val listBody = """{"boards":[
      {"founded_at_unix":1796151078,"gift":"time","invitee":"labpia","inviter":"labknight","name":"TIME","topic_id":"$topicId"},
      {"founded_at_unix":1796151078,"gift":"talent","invitee":"labpia","inviter":"labknight","name":"TALENT","topic_id":"c5fa4511-37f9-42bd-93a0-dd2ab7057900"},
      {"founded_at_unix":1796151078,"gift":"treasure","invitee":"labpia","inviter":"labknight","name":"TREASURE","topic_id":"7362fe7c-de4a-4021-8ec1-c9f61c8762a6"}],
      "member":"labknight"}"""

    private val readBeforeBody = """{"board":{"founded_at_unix":1796151078,"gift":"time","invitee":"labpia","inviter":"labknight","name":"TIME","topic_id":"$topicId"},
      "member":"labknight",
      "posts":[
        {"author":"labknight","body":"An hour, freely given.\n\nWhat is your hour?","created_at_unix":1796151078,"held":false,"placed_by":null,"post_id":"0ab65d2b-3ba9-4aab-9b43-d8cf9bb28e73","refused_by":null},
        {"author":"labpia","body":"My answer, spoken plainly.","created_at_unix":1796151078,"held":false,"placed_by":null,"post_id":"deb7c0de-d805-48cc-a559-35370111541f","refused_by":null}],
      "topic":{"name":"TIME","rules":"Founded by a seed. The seed was a gift; the answer was a gift. Build here."}}"""

    private val postBody = """{"author":"labmabel","body":"Words from a third member, standing in the open.","created_at_unix":1796151078,"held":false,"placed_by":null,"post_id":"da918f15-8a16-46fd-91cf-53ed00b53b9b","refused_by":null}"""

    @Test fun listParsesBoardsInFoundingOrderWithTheCoresGiftWords() {
        val boards = BoardsWire.parseList(JSONObject(listBody))
        assertEquals(3, boards.size)
        assertEquals(listOf("time", "talent", "treasure"), boards.map { it.gift })
        assertEquals(listOf("TIME", "TALENT", "TREASURE"), boards.map { it.name })
        assertEquals(topicId, boards[0].topicId)
        assertEquals("labknight", boards[0].inviter)
        assertEquals("labpia", boards[0].invitee)
        assertEquals(1796151078L, boards[0].foundedAtUnix)
    }

    @Test fun readParsesTheSeedTheAnswerAndTheRules() {
        val detail = BoardsWire.parseBoard(JSONObject(readBeforeBody))
        assertEquals("TIME", detail.summary.name)
        assertEquals("time", detail.summary.gift)
        assertEquals(
            "Founded by a seed. The seed was a gift; the answer was a gift. Build here.",
            detail.rules,
        )
        assertEquals(2, detail.posts.size)
        assertEquals("labknight", detail.posts[0].author)
        assertEquals("An hour, freely given.\n\nWhat is your hour?", detail.posts[0].body)
        assertEquals("labpia", detail.posts[1].author)
        assertEquals("My answer, spoken plainly.", detail.posts[1].body)
        assertFalse(detail.posts[0].held)
        assertNull(detail.posts[0].placedBy)
        assertNull(detail.posts[0].refusedBy)
    }

    @Test fun postAnswerParsesAsOneStandingPost() {
        val post = BoardsWire.parsePost(JSONObject(postBody))
        assertEquals("da918f15-8a16-46fd-91cf-53ed00b53b9b", post.postId)
        assertEquals("labmabel", post.author)
        assertEquals("Words from a third member, standing in the open.", post.body)
        assertFalse(post.held)
        assertNull(post.placedBy)
    }

    @Test fun heldAndPlacedPostsParseMarkedAsTheCoreSendsThem() {
        // The shapes the demotion walk proved on the wire
        // (core/tests/http_shops.rs): a post born held, then
        // the same post placed by a seated member.
        val held = BoardsWire.parsePost(JSONObject(
            """{"author":"labmabel","body":"Words from behind the mask.","created_at_unix":1796151078,"held":true,"placed_by":null,"post_id":"p-held","refused_by":null}"""
        ))
        assertTrue(held.held)
        assertNull(held.placedBy)
        val placed = BoardsWire.parsePost(JSONObject(
            """{"author":"labmabel","body":"Words from behind the mask.","created_at_unix":1796151078,"held":false,"placed_by":"dame","post_id":"p-held","refused_by":null}"""
        ))
        assertFalse(placed.held)
        assertEquals("dame", placed.placedBy)
        assertEquals("Placed by dame.", BoardsWords.placedLine(placed.placedBy!!))
    }

    @Test fun postBodyCarriesOnlyTheWords() {
        val body = BoardsWire.buildPostBody("Standing proof.")
        assertEquals(1, body.length())
        assertEquals("Standing proof.", body.getString("body"))
    }

    @Test fun theCoresSentencesStandWhole() {
        // Captured from the lab Core's own error bodies.
        assertEquals("No board stands under that name.", BoardsWords.NOT_A_BOARD_SENTENCE)
        assertEquals("Name or word not accepted.", BoardsWords.NO_SESSION_SENTENCE)
        assertEquals("Post body must be between 1 and 16384 bytes", BoardsWords.EMPTY_POST_SENTENCE)
        // The frozen sentence, from boards.rs itself (the
        // Table's own, the same on every speaking road).
        assertEquals(
            "Your account stands frozen under a Hunt case. You may read, and you may appeal — but you may not speak until the Table has reviewed it.",
            BoardsWords.FROZEN_SENTENCE,
        )
    }

    @Test fun boardsStandInTheFamilyVersion() {
        // The census: boards.rs speaks no family refusal, and
        // the face stands in the KNOW space (4), which stands
        // PRESENT in the family version — the panel renders
        // for a kid exactly as for a grown-up, by design.
        // (The Commons/directory precedent does not apply:
        // space 15 is absent; space 4 is not.)
        assertEquals(FamilyMode.State.PRESENT, FamilyMode.state(4))
        assertFalse(4 in FamilyMode.ABSENT)
    }

    @Test fun fakeListsTheThreeFoundedBoards() = runBlocking {
        val fake = FakeBoardsRepository(me = "labmabel")
        val boards = fake.boards()
        assertEquals(3, boards.size)
        assertEquals(listOf("time", "talent", "treasure"), boards.map { it.gift })
        assertEquals("knight", boards[0].inviter)
        assertEquals("pia", boards[0].invitee)
    }

    @Test fun fakeReadsTheSeedAndTheAnswer() = runBlocking {
        val fake = FakeBoardsRepository(me = "labmabel")
        val detail = fake.board("fake-board-time")
        assertEquals("TIME", detail.summary.name)
        assertEquals(2, detail.posts.size)
        assertEquals("An hour, freely.\n\nWhat is your hour?", detail.posts[0].body)
        assertEquals("My answer, spoken plainly.", detail.posts[1].body)
    }

    @Test fun fakePostStandsOnTheReReadWithTheMemberAsAuthor() = runBlocking {
        val fake = FakeBoardsRepository(me = "labmabel")
        val post = fake.post("fake-board-time", "Words from a third member, standing in the open.")
        assertEquals("labmabel", post.author)
        assertFalse(post.held)
        val detail = fake.board("fake-board-time")
        assertEquals(3, detail.posts.size)
        assertEquals("Words from a third member, standing in the open.", detail.posts.last().body)
        assertEquals("labmabel", detail.posts.last().author)
    }

    @Test fun fakeRefusesAnUnknownBoardInTheCoresSentence() = runBlocking {
        val fake = FakeBoardsRepository(me = "labmabel")
        try {
            fake.board("no-such-topic")
            fail("an unfounded topic is not a board")
        } catch (error: IOException) {
            assertEquals(BoardsWords.NOT_A_BOARD_SENTENCE, error.message)
        }
        try {
            fake.post("no-such-topic", "Nowhere to stand.")
            fail("an unfounded topic takes no post")
        } catch (error: IOException) {
            assertEquals(BoardsWords.NOT_A_BOARD_SENTENCE, error.message)
        }
    }

    @Test fun fakeRefusesEmptyWordsInThePlazasSentence() = runBlocking {
        val fake = FakeBoardsRepository(me = "labmabel")
        try {
            fake.post("fake-board-time", "")
            fail("empty words are refused")
        } catch (error: IOException) {
            assertEquals(BoardsWords.EMPTY_POST_SENTENCE, error.message)
        }
    }

    @Test fun oldPostsWithoutAParentFieldParseParentless() {
        // The founding posts of readBeforeBody were captured
        // before replies existed: no parent_post_id stands in
        // the body, and both parse parentless.
        val detail = BoardsWire.parseBoard(JSONObject(readBeforeBody))
        assertNull(detail.posts[0].parentPostId)
        assertNull(detail.posts[1].parentPostId)
    }

    @Test fun aReplyParsesWithItsParentAndBuildsWithIt() {
        val reply = BoardsWire.parsePost(JSONObject(
            """{"author":"labpia","body":"An hour on Saturday, then.","created_at_unix":1796151078,"held":false,"placed_by":null,"parent_post_id":"0ab65d2b-3ba9-4aab-9b43-d8cf9bb28e73","post_id":"p-reply","refused_by":null}"""
        ))
        assertEquals("0ab65d2b-3ba9-4aab-9b43-d8cf9bb28e73", reply.parentPostId)
        val body = BoardsWire.buildPostBody("An hour on Saturday, then.", reply.parentPostId)
        assertEquals(2, body.length())
        assertEquals("0ab65d2b-3ba9-4aab-9b43-d8cf9bb28e73", body.getString("parent_post_id"))
        // A top-level post's body is unchanged: the words alone.
        assertEquals(1, BoardsWire.buildPostBody("Standing proof.").length())
    }

    @Test fun fakeReplyStandsUnderItsParentAndRepliesStandOneLevelDeep() = runBlocking {
        val fake = FakeBoardsRepository(me = "labmabel")
        val detail = fake.board("fake-board-time")
        val seedPost = detail.posts[0]
        val reply = fake.post("fake-board-time", "An hour on Saturday, then.", seedPost.postId)
        assertEquals(seedPost.postId, reply.parentPostId)
        val reRead = fake.board("fake-board-time")
        assertEquals(3, reRead.posts.size)
        assertEquals(seedPost.postId, reRead.posts.last().parentPostId)
        try {
            fake.post("fake-board-time", "Too deep.", reply.postId)
            fail("a reply to a reply is refused")
        } catch (error: IOException) {
            assertEquals(BoardsWords.TOO_DEEP_SENTENCE, error.message)
        }
    }

    @Test fun fakeFrozenMemberMayReadButNotSpeak() = runBlocking {
        val fake = FakeBoardsRepository(me = "labmabel", frozen = true)
        assertEquals(3, fake.boards().size)
        assertEquals(2, fake.board("fake-board-time").posts.size)
        try {
            fake.post("fake-board-time", "Words behind the freeze.")
            fail("a frozen member may not speak")
        } catch (error: IOException) {
            assertEquals(BoardsWords.FROZEN_SENTENCE, error.message)
        }
    }
}
