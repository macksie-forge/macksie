package com.macksie.app.work

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The Work Board wire, held to the W1 Core contract's exact
 * shapes (coordinator-proven 13/13 against the live Core):
 * the post, the list, the two-step close (a pending answer,
 * then the record answer), the withdraw, the records, mine,
 * and the family refusal sentence carried whole.
 */
class WorkWireTest {

    private val postJson = """
        {"id":"w-1","author":"knight","kind":"need","title":"Fix the gate hinge",
         "body":"The hinge is bent. The gate will not close.",
         "price":"fifty dollars","where":"The house on Pine Street",
         "when_text":"Saturday morning","state":"open","taken_by":null,
         "close_pending_by":null,"created_at":1796000000,"closed_at":null}
    """.trimIndent()

    @Test
    fun postParsesTheContractShape() {
        val post = WorkWire.parsePost(JSONObject(postJson))
        assertEquals("w-1", post.id)
        assertEquals("knight", post.author)
        assertEquals("need", post.kind)
        assertEquals("Fix the gate hinge", post.title)
        assertEquals("The hinge is bent. The gate will not close.", post.body)
        assertEquals("fifty dollars", post.price)
        assertEquals("The house on Pine Street", post.where)
        assertEquals("Saturday morning", post.whenText)
        assertEquals("open", post.state)
        assertNull(post.takenBy)
        assertNull(post.closePendingBy)
        assertEquals(1796000000L, post.createdAt)
        assertNull(post.closedAt)
    }

    @Test
    fun postListReadsThePostsFieldAndABareArray() {
        val wrapped = WorkWire.parsePostList(
            JSONObject("""{"posts":[$postJson]}"""), null,
        )
        assertEquals(1, wrapped.size)
        assertEquals("w-1", wrapped[0].id)
        val (root, bare) = WorkWire.splitRoot("""[$postJson]""")
        assertNull(root)
        val bareList = WorkWire.parsePostList(root, bare)
        assertEquals(1, bareList.size)
        assertEquals("Fix the gate hinge", bareList[0].title)
    }

    @Test
    fun postAnswerReadsThePostAloneOrNested() {
        val alone = WorkWire.parsePostAnswer(JSONObject(postJson))
        assertEquals("w-1", alone.id)
        val nested = WorkWire.parsePostAnswer(JSONObject("""{"post":$postJson}"""))
        assertEquals("knight", nested.author)
    }

    @Test
    fun createBodyLeavesEmptyWordsOut() {
        val full = WorkWire.buildCreateBody(
            "skill", "I fix brakes", "Cars and trucks.", "eighty dollars",
            "My yard", "Weekday evenings",
        )
        assertEquals("skill", full.getString("kind"))
        assertEquals("I fix brakes", full.getString("title"))
        assertEquals("Cars and trucks.", full.getString("body"))
        assertEquals("eighty dollars", full.getString("price"))
        assertEquals("My yard", full.getString("where"))
        assertEquals("Weekday evenings", full.getString("when_text"))

        // An empty price is a gift or a talk first: the field
        // is absent whole, and so are the other empty words.
        val gift = WorkWire.buildCreateBody("need", "Move a couch", "", "", "", "")
        assertEquals("need", gift.getString("kind"))
        assertEquals("Move a couch", gift.getString("title"))
        assertFalse(gift.has("price"))
        assertFalse(gift.has("body"))
        assertFalse(gift.has("where"))
        assertFalse(gift.has("when_text"))
    }

    @Test
    fun closeBodyCarriesTheReceiptNoteOnlyWhenWritten() {
        val noted = WorkWire.buildCloseBody("Paid in cash at the gate.")
        assertEquals("Paid in cash at the gate.", noted.getString("receipt_ref"))
        val bare = WorkWire.buildCloseBody("")
        assertFalse(bare.has("receipt_ref"))
        assertEquals(0, bare.length())
    }

    @Test
    fun firstCloseAnswersPendingAndNoRecord() {
        val answer = WorkWire.parseCloseAnswer(
            JSONObject(
                """{"post":{"id":"w-1","author":"knight","kind":"need",
                   "title":"Fix the gate hinge","body":"","price":"fifty dollars",
                   "where":"","when_text":"","state":"taken","taken_by":"dame",
                   "close_pending_by":"knight","created_at":1796000000,"closed_at":null},
                   "record":null,"close_pending":true}""",
            ),
        )
        assertTrue(answer.closePending)
        assertNull(answer.record)
        assertEquals("taken", answer.post.state)
        assertEquals("knight", answer.post.closePendingBy)
        assertEquals("dame", answer.post.takenBy)
    }

    @Test
    fun secondCloseAnswersTheRecord() {
        val answer = WorkWire.parseCloseAnswer(
            JSONObject(
                """{"post":{"id":"w-1","author":"knight","kind":"need",
                   "title":"Fix the gate hinge","body":"","price":"fifty dollars",
                   "where":"","when_text":"","state":"closed","taken_by":"dame",
                   "close_pending_by":null,"created_at":1796000000,
                   "closed_at":1796100000},
                   "record":{"id":"r-1","post_id":"w-1","poster":"knight",
                   "worker":"dame","title":"Fix the gate hinge",
                   "price":"fifty dollars","receipt_ref":"Paid in cash at the gate.",
                   "closed_at":1796100000,"prev_hash":"abc","hash":"def"},
                   "close_pending":false}""",
            ),
        )
        assertFalse(answer.closePending)
        assertEquals("closed", answer.post.state)
        assertEquals(1796100000L, answer.post.closedAt)
        val record = answer.record ?: error("the second close must carry the record")
        assertEquals("r-1", record.id)
        assertEquals("w-1", record.postId)
        assertEquals("knight", record.poster)
        assertEquals("dame", record.worker)
        assertEquals("Fix the gate hinge", record.title)
        assertEquals("fifty dollars", record.price)
        assertEquals("Paid in cash at the gate.", record.receiptRef)
        assertEquals(1796100000L, record.closedAt)
    }

    @Test
    fun recordParsesWithNoReceiptNote() {
        val record = WorkWire.parseRecord(
            JSONObject(
                """{"id":"r-2","post_id":"w-2","poster":"dame","worker":"knight",
                   "title":"I fix brakes","price":"","receipt_ref":null,
                   "closed_at":1796200000,"prev_hash":"","hash":"123"}""",
            ),
        )
        assertEquals("dame", record.poster)
        assertEquals("knight", record.worker)
        assertNull(record.receiptRef)
        // An empty price stands as written — a gift.
        assertEquals("A gift, or a talk first.", WorkWords.priceWords(record.price))
    }

    @Test
    fun recordListReadsTheRecordsField() {
        val records = WorkWire.parseRecordList(
            JSONObject(
                """{"records":[{"id":"r-1","post_id":"w-1","poster":"knight",
                   "worker":"dame","title":"Fix the gate hinge","price":"fifty dollars",
                   "receipt_ref":null,"closed_at":1796100000}]}""",
            ),
            null,
        )
        assertEquals(1, records.size)
        assertEquals("dame", records[0].worker)
    }

    @Test
    fun mineCarriesPostsInEveryStateAndRecords() {
        val mine = WorkWire.parseMine(
            JSONObject(
                """{"posts":[
                   {"id":"w-1","author":"knight","kind":"need","title":"Fix the gate hinge",
                    "body":"","price":"","where":"","when_text":"","state":"open",
                    "taken_by":null,"close_pending_by":null,"created_at":1796000000,
                    "closed_at":null},
                   {"id":"w-2","author":"knight","kind":"shift","title":"Driving tonight",
                    "body":"","price":"","where":"","when_text":"","state":"withdrawn",
                    "taken_by":null,"close_pending_by":null,"created_at":1795900000,
                    "closed_at":null}],
                   "records":[{"id":"r-1","post_id":"w-0","poster":"dame",
                    "worker":"knight","title":"Move a couch","price":"",
                    "receipt_ref":null,"closed_at":1795800000}]}""",
            ),
        )
        assertEquals(2, mine.posts.size)
        assertEquals("open", mine.posts[0].state)
        assertEquals("withdrawn", mine.posts[1].state)
        assertEquals(1, mine.records.size)
        assertEquals("knight", mine.records[0].worker)
    }

    @Test
    fun takenPostParsesItsParties() {
        val post = WorkWire.parsePost(
            JSONObject(
                """{"id":"w-3","author":"dame","kind":"skill","title":"I fix brakes",
                   "body":"","price":"eighty dollars","where":"","when_text":"",
                   "state":"taken","taken_by":"knight","close_pending_by":"dame",
                   "created_at":1796000000,"closed_at":null}""",
            ),
        )
        assertEquals("knight", post.takenBy)
        assertEquals("dame", post.closePendingBy)
        assertTrue(WorkWords.isParty(post, "knight"))
        assertTrue(WorkWords.isParty(post, "dame"))
        assertFalse(WorkWords.isParty(post, "mabel"))
        assertEquals("dame", WorkWords.otherParty(post, "knight"))
        assertEquals("knight", WorkWords.otherParty(post, "dame"))
    }

    @Test
    fun kindAndStateWordsArePlain() {
        assertEquals("I need work done", WorkWords.kindWords("need"))
        assertEquals("I can do work", WorkWords.kindWords("skill"))
        assertEquals("I am working a shift", WorkWords.kindWords("shift"))
        val open = WorkWire.parsePost(JSONObject(postJson))
        assertEquals("Open. No one has taken it yet.", WorkWords.stateWords(open))
        assertEquals("fifty dollars", WorkWords.priceWords(open.price))
        assertEquals("A gift, or a talk first.", WorkWords.priceWords(""))
    }

    @Test
    fun closePendingWordsNameWhoWaitsOnWhom() {
        val post = WorkWire.parsePost(
            JSONObject(
                """{"id":"w-1","author":"knight","kind":"need","title":"Fix the gate hinge",
                   "body":"","price":"","where":"","when_text":"","state":"taken",
                   "taken_by":"dame","close_pending_by":"knight",
                   "created_at":1796000000,"closed_at":null}""",
            ),
        )
        // I asked; the other party must say so too.
        assertEquals(
            "You said this work is done. dame needs to say so too — " +
                "the record is written when both of you say so.",
            WorkWords.closePendingWords(post, "knight"),
        )
        // The other party asked; I am the one who must answer.
        assertEquals(
            "knight says this work is done. If it is done, close it too — " +
                "the record is written when both of you say so.",
            WorkWords.closePendingWords(post, "dame"),
        )
    }

    @Test
    fun familySentenceIsTheCoresOwnWords() {
        // The backstop, verbatim: where /me does not name the
        // family standing, the Core's 403 sentence is what the
        // room shows whole.
        assertEquals(
            "A family member cannot use the Work Board. The family version has no Work Board.",
            WorkWords.FAMILY_SENTENCE,
        )
    }

    @Test
    fun aRecordIsAnActNeverAScore() {
        // The record's shape carries no standing, no rating,
        // no count: the parser reads exactly the act's fields,
        // and a standing-shaped field in the answer is not
        // picked up by anything in this package.
        val record = WorkWire.parseRecord(
            JSONObject(
                """{"id":"r-9","post_id":"w-9","poster":"knight","worker":"dame",
                   "title":"Paint the fence","price":"a home-cooked meal",
                   "receipt_ref":null,"closed_at":1796300000,
                   "standing":33,"rating":5,"score":100}""",
            ),
        )
        assertEquals("Paint the fence", record.title)
        assertEquals("a home-cooked meal", record.price)
    }
}
