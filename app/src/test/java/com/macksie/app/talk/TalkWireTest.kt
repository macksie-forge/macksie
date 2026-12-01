package com.macksie.app.talk

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The Talk sync parser against fixture JSON in the Core's exact
 * wire shape (core/src/messages.rs DirectMessage: system rides as
 * a boolean omitted when false; a proposal rides as
 * proposal:{proposal_id, stone} with the letter as the body; a
 * voice note rides as attachment:{id, mime, size_bytes}).
 */
class TalkWireTest {

    @Test
    fun plainWordsParseAsText() {
        val parsed = TalkWire.parse(
            JSONObject(
                """{"id":7,"from":"knight","to":"dame","body":"hello","sent_at_unix":1700000000}"""
            )
        )
        assertEquals("text", parsed.kind)
        assertEquals(7L, parsed.remoteId)
        assertEquals("hello", parsed.body)
        assertEquals(1_700_000_000_000L, parsed.sentAtMillis)
        assertNull(parsed.mediaId)
        assertNull(parsed.proposalId)
        assertTrue(parsed.isOutgoing("knight"))
        assertEquals("dame", parsed.otherParty("knight"))
    }

    @Test
    fun voiceNoteParsesItsAttachment() {
        val parsed = TalkWire.parse(
            JSONObject(
                """{"id":8,"from":"dame","to":"knight","body":"","sent_at_unix":1700000001,""" +
                    """"attachment":{"id":"m-1","mime":"audio/mp4","size_bytes":12345}}"""
            )
        )
        assertEquals("voice", parsed.kind)
        assertEquals("m-1", parsed.mediaId)
        assertEquals("audio/mp4", parsed.mediaMime)
        assertEquals(12345L, parsed.mediaSizeBytes)
    }

    @Test
    fun systemLineParsesAsSystem() {
        // The bond's ending, exactly as bond.rs leaves it: from
        // the member whose act occasioned it, marked system.
        val parsed = TalkWire.parse(
            JSONObject(
                """{"id":9,"from":"dame","to":"knight","body":"The bond is ended.","sent_at_unix":1700000002,"system":true}"""
            )
        )
        assertEquals("system", parsed.kind)
        assertEquals("The bond is ended.", parsed.body)
    }

    @Test
    fun proposalParsesTheRingAndStone() {
        val parsed = TalkWire.parse(
            JSONObject(
                """{"id":10,"from":"knight","to":"dame","body":"Will you walk with me?","sent_at_unix":1700000003,""" +
                    """"proposal":{"proposal_id":"p-42","stone":"✿"}}"""
            )
        )
        assertEquals("proposal", parsed.kind)
        assertEquals("p-42", parsed.proposalId)
        assertEquals("✿", parsed.proposalStone)
        assertEquals("Will you walk with me?", parsed.body)
    }

    @Test
    fun anExplicitKindStringWins() {
        val parsed = TalkWire.parse(
            JSONObject(
                """{"id":11,"from":"knight","to":"dame","body":"x","sent_at_unix":1700000004,"kind":"system"}"""
            )
        )
        assertEquals("system", parsed.kind)
    }
}
