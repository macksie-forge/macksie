package com.macksie.app.table

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * THE CENTRE over the wire (run #10, lane B): the Dark Side
 * room's two answers, the red mark, the cast verdict's
 * payload and its place in a case's reading, and the
 * accounting's new count.
 */
class CentreWireTest {

    @Test
    fun aLitRoomParsesItsItemsAndTheirRedMarks() {
        val room = parseDarkRoom(
            JSONObject(
                """{"standing":"lit","line":"The Dark Side: what the Table weighed.",
                   "items":[
                     {"id":1,"kind":"talk","source_id":"7","author":"dame",
                      "body":"lawful but flagged","marked_red":true,"case_id":3,"cast_at_unix":100},
                     {"id":2,"kind":"ivy_comment","source_id":"c-9","author":"knight",
                      "body":"ripe words","marked_red":true,"case_id":4,"cast_at_unix":200}
                   ]}""",
            ),
        )
        assertEquals("lit", room.standing)
        assertEquals(2, room.items.size)
        assertEquals("talk", room.items[0].kind)
        assertEquals("7", room.items[0].sourceId)
        assertTrue(room.items[0].markedRed)
        assertEquals(3L, room.items[0].caseId)
        assertEquals("ivy_comment", room.items[1].kind)
        assertEquals("ripe words", room.items[1].body)
    }

    @Test
    fun aDarkRoomNamesNothing() {
        val room = parseDarkRoom(
            JSONObject("""{"standing":"dark","line":"It is dark until you lift the veil.","items":[]}"""),
        )
        assertEquals("dark", room.standing)
        assertTrue(room.items.isEmpty())
        assertFalse(room.line.contains("flagged"))
    }

    @Test
    fun castCasesCarryTheStampAndTheIvyReference() {
        val cleared = parseTableCase(
            JSONObject(
                """{"id":5,"message_id":9,"from":"dame","body":"plain words",
                   "flagged_by":"knight","status":"kept","weighed_and_cleared":true,"votes":[]}""",
            ),
        )
        assertTrue(cleared.weighedAndCleared)
        assertFalse(cleared.canCast)

        val ivy = parseTableCase(
            JSONObject(
                """{"id":6,"message_id":0,"from":"masked","body":"held words",
                   "flagged_by":"the-table","status":"open","kind":"ivy",
                   "ivy":{"video_id":"clip-1","comment_id":"c-2"},"votes":[]}""",
            ),
        )
        assertTrue(ivy.isIvy)
        assertEquals("clip-1", ivy.ivyVideoId)
        assertEquals("c-2", ivy.ivyCommentId)
        assertTrue("an open Ivy case may be cast", ivy.canCast)

        val talk = parseTableCase(
            JSONObject(
                """{"id":7,"message_id":11,"from":"dame","body":"ripe words",
                   "flagged_by":"knight","status":"cast","votes":[]}""",
            ),
        )
        assertEquals("cast", talk.status)
    }

    @Test
    fun theHuntConductPhotosAndDirectoryNeverOfferACast() {
        fun case(kind: String, extra: String = ""): TableCase = parseTableCase(
            JSONObject(
                """{"id":1,"message_id":0,"from":"dame","body":"words","flagged_by":"knight",
                   "status":"open","kind":"$kind","votes":[]$extra}""",
            ),
        )
        assertFalse(case("hunt").canCast)
        assertFalse(case("warning").canCast)
        assertFalse(case("demotion").canCast)
        assertFalse(case("photo").canCast)
        assertFalse(case("business_comment").canCast)
        assertTrue(case("ordinary").canCast)
        assertTrue(case("ivy").canCast)
    }

    @Test
    fun castPayloadsAndAccountingSpeakTheNewWords() {
        val vote = buildVotePayload(7L, "cast", "Behind the gate with it.", null)
        assertEquals("cast", vote.getString("verdict"))
        assertFalse(vote.has("ground"))

        val flag = buildDarkFlagPayload(3L)
        assertEquals(3L, flag.getLong("item_id"))

        val accounting = parseTableAccounting(
            JSONObject("""{"cases_opened":4,"verdicts":3,"removals":1,"keeps":1,"casts":1}"""),
        )
        assertEquals(1L, accounting.casts)
        assertEquals(1L, accounting.keeps)
    }

    @Test
    fun ledgerLinesCarryCastVerdicts() {
        val entry = parseTableLedgerEntry(
            JSONObject(
                """{"seq":9,"kind":"verdict","case_id":3,"actor":"dame","verdict":"cast",
                   "reason":"Lawful, but behind the gate.","panel":["dame","knight"]}""",
            ),
        )
        assertEquals("cast", entry.verdict)
        assertEquals("Lawful, but behind the gate.", entry.reason)
        assertEquals(listOf("dame", "knight"), entry.panel)
    }
}
