package com.macksie.app.herald

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** The Soapbox wire, pinned to the entrance's columnView /
 *  columnOwnView: the piece whole, marks tallied per kind with
 *  zeros standing, the Table's attributions carried, and the
 *  class word beside the name. */
class HeraldWireTest {

    private val columnView = JSONObject(
        """
        {"id":"col-1","title":"On Gardens","body":"First words.\n\nSecond words.",
         "name":"maxwell","authorKind":"keeper","by":"maxwell",
         "createdAt":"2026-11-30T10:00:00.000Z",
         "marks":{"blade":2,"candle":0,"skull":1},"markTotal":3,
         "placedBy":"the Table","placedAt":"2026-11-30T11:00:00.000Z"}
        """.trimIndent(),
    )

    @Test
    fun aColumnViewParsesWhole() {
        val piece = HeraldWire.parsePiece(columnView)
        assertEquals("col-1", piece.id)
        assertEquals("On Gardens", piece.title)
        assertEquals("First words.\n\nSecond words.", piece.body)
        assertEquals("maxwell", piece.name)
        assertEquals("keeper", piece.authorKind)
        assertEquals("maxwell", piece.by)
        assertEquals("2026-11-30T10:00:00.000Z", piece.createdAt)
        assertEquals(2, piece.marks["blade"])
        assertEquals(0, piece.marks["candle"])
        assertEquals(1, piece.marks["skull"])
        assertEquals(3, piece.markTotal)
        assertEquals("the Table", piece.placedBy)
        assertEquals("2026-11-30T11:00:00.000Z", piece.placedAt)
    }

    @Test
    fun marksDefaultToZeroWhenNoneStand() {
        val bare = JSONObject(
            """
            {"id":"col-2","title":"Bare","body":"Words.","name":"masky",
             "authorKind":"mask","by":null,"createdAt":"2026-11-30T09:00:00.000Z",
             "markTotal":0}
            """.trimIndent(),
        )
        val piece = HeraldWire.parsePiece(bare)
        assertEquals(mapOf("blade" to 0, "candle" to 0, "skull" to 0), piece.marks)
        assertEquals(0, piece.markTotal)
        assertNull(piece.by)
        assertNull(piece.placedBy)
        assertNull(piece.placedAt)
    }

    @Test
    fun anOwnViewAddsTheState() {
        val own = JSONObject(
            """
            {"id":"col-3","title":"Held Words","body":"Waiting words.",
             "name":"sandmask","authorKind":"troll","by":null,
             "createdAt":"2026-11-29T09:00:00.000Z",
             "marks":{"blade":1,"candle":0,"skull":0},"markTotal":1,
             "status":"held","wasPublic":true,
             "placedBy":null,"placedAt":null,
             "rejectedBy":null,"rejectedAt":null}
            """.trimIndent(),
        )
        val column = HeraldWire.parseOwnColumn(own)
        assertEquals("held", column.status)
        assertTrue(column.wasPublic)
        assertNull(column.rejectedBy)
        assertNull(column.rejectedAt)
        assertEquals(1, column.marks["blade"])
    }

    @Test
    fun aRefusedOwnViewNamesWhoRefused() {
        val own = JSONObject(
            """
            {"id":"col-4","title":"Refused Words","body":"No.",
             "name":"sandmask","authorKind":"troll","by":null,
             "createdAt":"2026-11-29T09:00:00.000Z",
             "marks":{"blade":0,"candle":0,"skull":0},"markTotal":0,
             "status":"rejected","wasPublic":false,
             "placedBy":null,"placedAt":null,
             "rejectedBy":"the Table","rejectedAt":"2026-11-29T12:00:00.000Z"}
            """.trimIndent(),
        )
        val column = HeraldWire.parseOwnColumn(own)
        assertEquals("rejected", column.status)
        assertFalse(column.wasPublic)
        assertEquals("the Table", column.rejectedBy)
        assertEquals("2026-11-29T12:00:00.000Z", column.rejectedAt)
    }

    @Test
    fun classWordFollowsTheLadder() {
        assertEquals("maxwell", HeraldWire.classWord("keeper", "maxwell", "whoever"))
        assertEquals("troll", HeraldWire.classWord("troll", null, "sandmask"))
        assertEquals("mask", HeraldWire.classWord("mask", null, "visitor"))
    }
}
