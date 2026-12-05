package com.macksie.app.wake

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/**
 * The wake codec, held to the Core's word (core/src/wake.rs):
 * the topic derivation carries the SAME test vector as the
 * Rust tests, so the two sides cannot drift apart silently.
 */
class WakeCodecTest {

    @Test
    fun topicDerivationMatchesTheSharedVector() {
        assertEquals(
            "mk-talk-b1c7c1a1b56e9a82d40aa9063835edcc",
            WakeCodec.topicForSecret("wake-test-secret"),
        )
    }

    @Test
    fun topicsAreShapedAndDistinct() {
        val a = WakeCodec.topicForSecret("AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA")
        val b = WakeCodec.topicForSecret("BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB")
        assertEquals("mk-talk-0f007385b6f9d4b7eeb2748605afe1a9", a)
        assertEquals(WakeCodec.TOPIC_PREFIX.length + WakeCodec.TOPIC_HEX_CHARS, a.length)
        assert(a != b)
        assert(!a.contains("AAAAAAAA"))
    }

    @Test
    fun payloadParsesOnlyTheWordAndTheId() {
        assertEquals(41L, WakeCodec.parseWakePayload("talk:41"))
        assertEquals(0L, WakeCodec.parseWakePayload("talk:0"))
        assertEquals(7L, WakeCodec.parseWakePayload("  talk:7  "))
        assertNull(WakeCodec.parseWakePayload("hello"))
        assertNull(WakeCodec.parseWakePayload("talk:"))
        assertNull(WakeCodec.parseWakePayload("talk:-3"))
        assertNull(WakeCodec.parseWakePayload("talk:4x"))
        assertNull(WakeCodec.parseWakePayload(""))
    }

    @Test
    fun reminderPayloadIsItsOwnKind() {
        assertEquals(
            WakeCodec.WakePayload.ReminderDue,
            WakeCodec.parseWakeKind("reminder:due"),
        )
        assertEquals(
            WakeCodec.WakePayload.ReminderDue,
            WakeCodec.parseWakeKind("  reminder:due  "),
        )
        // Talk keeps its exact old reading through the kind door.
        assertEquals(WakeCodec.WakePayload.Talk(41L), WakeCodec.parseWakeKind("talk:41"))
        // And the old door still drops the reminder body, unchanged:
        // parseWakePayload's contract did not move.
        assertNull(WakeCodec.parseWakePayload("reminder:due"))
        // Junk is still junk, in every shape.
        assertNull(WakeCodec.parseWakeKind("reminder:later"))
        assertNull(WakeCodec.parseWakeKind("reminder:"))
        assertNull(WakeCodec.parseWakeKind("hello"))
        assertNull(WakeCodec.parseWakeKind(""))
    }

    @Test
    fun reminderStreamLinesYieldTheReminderKind() {
        val topic = "mk-talk-b1c7c1a1b56e9a82d40aa9063835edcc"
        val knock = """{"id":"r1","time":1730000000,"event":"message","topic":"$topic","message":"reminder:due"}"""
        assertEquals(
            WakeCodec.WakePayload.ReminderDue,
            WakeCodec.wakeFromStreamLine(knock, topic),
        )
        assertEquals("r1", WakeCodec.streamMessageId(knock))
        // The talk reading of the same stream is untouched.
        val talk = """{"id":"a1","time":1730000000,"event":"message","topic":"$topic","message":"talk:41"}"""
        assertEquals(WakeCodec.WakePayload.Talk(41L), WakeCodec.wakeFromStreamLine(talk, topic))
        assertEquals(41L, WakeCodec.wakeIdFromStreamLine(talk, topic))
        // Other topics, other events, and junk stay silence.
        val other = """{"id":"r2","time":1730000001,"event":"message","topic":"mk-talk-0000","message":"reminder:due"}"""
        assertNull(WakeCodec.wakeFromStreamLine(other, topic))
        val open = """{"id":"0","time":1730000000,"event":"open","topic":"$topic"}"""
        assertNull(WakeCodec.wakeFromStreamLine(open, topic))
        assertNull(WakeCodec.wakeFromStreamLine("not json at all", topic))
    }

    @Test
    fun streamLinesYieldOnlyTrueKnocks() {
        val topic = "mk-talk-b1c7c1a1b56e9a82d40aa9063835edcc"
        val knock = """{"id":"a1","time":1730000000,"event":"message","topic":"$topic","message":"talk:41"}"""
        assertEquals(41L, WakeCodec.wakeIdFromStreamLine(knock, topic))

        // ntfy's other events are silence here.
        val open = """{"id":"0","time":1730000000,"event":"open","topic":"$topic"}"""
        assertNull(WakeCodec.wakeIdFromStreamLine(open, topic))
        val keepalive = """{"id":"0","time":1730000060,"event":"keepalive","topic":"$topic"}"""
        assertNull(WakeCodec.wakeIdFromStreamLine(keepalive, topic))

        // Another member's topic, an ordinary word, and junk all pass by.
        val other = """{"id":"a2","time":1730000001,"event":"message","topic":"mk-talk-0000","message":"talk:9"}"""
        assertNull(WakeCodec.wakeIdFromStreamLine(other, topic))
        val words = """{"id":"a3","time":1730000002,"event":"message","topic":"$topic","message":"dinner at seven"}"""
        assertNull(WakeCodec.wakeIdFromStreamLine(words, topic))
        assertNull(WakeCodec.wakeIdFromStreamLine("not json at all", topic))
        assertNull(WakeCodec.wakeIdFromStreamLine("", topic))
    }
}
