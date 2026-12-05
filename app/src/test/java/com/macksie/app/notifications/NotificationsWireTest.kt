package com.macksie.app.notifications

import kotlinx.coroutines.runBlocking
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** The notifications inbox wire + fake (run 7, item 5). */
class NotificationsWireTest {

    private val one = """{"id":"n-1","kind":"reminder","owner":"knight","source_identity":"core","summary":"A reminder is due","payload":"reminder:due","created_at_unix":1796000000,"read":false}"""
    private val two = """{"id":"n-2","kind":"talk","owner":"knight","source_identity":"linz","summary":"A word waits","payload":{"thread":"t-1"},"created_at_unix":1796001000,"read":true}"""

    @Test fun notificationParsesTheFixedShape() {
        val n = NotificationsWire.parseNotification(JSONObject(one))
        assertEquals("n-1", n.id); assertEquals("reminder", n.kind)
        assertEquals("knight", n.owner); assertEquals("core", n.sourceIdentity)
        assertEquals("A reminder is due", n.summary)
        assertEquals("reminder:due", n.payload)
        assertEquals(1796000000L, n.createdAtUnix); assertFalse(n.read)
    }

    @Test fun objectPayloadReadsAsItsJsonText() {
        val n = NotificationsWire.parseNotification(JSONObject(two))
        assertTrue(n.payload.contains("t-1"))
        assertTrue(n.read)
    }

    @Test fun listParsesNewestFirstAsAnswered() {
        val list = NotificationsWire.parseList(JSONObject("""{"notifications":[$two,$one]}"""))
        assertEquals(listOf("n-2", "n-1"), list.map { it.id })
    }

    @Test fun wordsArePlain() {
        assertEquals("NOTIFICATIONS", NotificationsWords.TITLE)
        assertEquals("Your notifications. Only you can see them.", NotificationsWords.INTRO)
        assertEquals("Nothing stands here yet.", NotificationsWords.EMPTY)
    }

    @Test fun fakeReadsMarksAndDismisses() = runBlocking {
        val fake = FakeNotificationsRepository()
        val a = fake.stand("talk", "A word waits")
        val b = fake.stand("reminder", "A reminder is due")
        assertEquals(listOf(b.id, a.id), fake.list().map { it.id })
        fake.markRead(a.id)
        assertTrue(fake.list().first { it.id == a.id }.read)
        fake.dismiss(b.id)
        assertEquals(listOf(a.id), fake.list().map { it.id })
    }
}
