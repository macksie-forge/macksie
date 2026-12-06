package com.macksie.app.notifications

import kotlinx.coroutines.runBlocking
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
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
        assertEquals("You have no notifications yet. New ones will appear here.", NotificationsWords.EMPTY)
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

    // --- Run 8: typed payload reading, one test per kind. ---

    private fun fields(payloadJson: String): NotificationPayload =
        NotificationsWire.parsePayload(payloadJson)

    @Test fun talkPayloadCarriesWithAndMessageId() {
        val f = fields("""{"with":"linz","message_id":"m-9"}""")
        assertEquals("linz", f.withName)
        assertEquals("m-9", f.messageId)
        assertNull(f.videoId)
    }

    @Test fun roomPayloadCarriesTopicAndLine() {
        val f = fields("""{"topic_id":"t-3","line_id":"l-7"}""")
        assertEquals("t-3", f.topicId)
        assertEquals("l-7", f.lineId)
    }

    @Test fun commentPayloadCarriesVideoAndComment() {
        val f = fields("""{"video_id":"v-1","comment_id":"c-2"}""")
        assertEquals("v-1", f.videoId)
        assertEquals("c-2", f.commentId)
    }

    @Test fun markPayloadCarriesVideoAndMark() {
        val f = fields("""{"video_id":"v-1","mark":"rise"}""")
        assertEquals("v-1", f.videoId)
        assertEquals("rise", f.mark)
    }

    @Test fun likePayloadCarriesVideo() {
        val f = fields("""{"video_id":"v-5"}""")
        assertEquals("v-5", f.videoId)
        assertNull(f.commentId)
        assertNull(f.mark)
    }

    @Test fun followPayloadCarriesCreatorAndFollower() {
        val f = fields("""{"creator":"ana","follower":"knight"}""")
        assertEquals("ana", f.creator)
        assertEquals("knight", f.follower)
    }

    @Test fun friendPayloadsCarryFrom() {
        assertEquals("dame", fields("""{"from":"dame"}""").from)
        assertEquals("linz", fields("""{"from":"linz"}""").from)
    }

    @Test fun reminderPayloadCarriesPlannerIds() {
        val f = fields("""{"item_id":"i-1","list_id":"l-1"}""")
        assertEquals("i-1", f.plannerItemId)
        assertEquals("l-1", f.plannerListId)
        val g = fields("""{"planner_item_id":"i-2","planner_list_id":"l-2"}""")
        assertEquals("i-2", g.plannerItemId)
        assertEquals("l-2", g.plannerListId)
    }

    @Test fun payloadFieldsReadThroughTheNotification() {
        val n = NotificationsWire.parseNotification(JSONObject(
            """{"id":"n-3","kind":"talk","summary":"New message from linz","payload":{"with":"linz","message_id":"m-1"},"created_at_unix":1796002000,"read":false}"""
        ))
        assertEquals("linz", n.payloadFields().withName)
        assertEquals("m-1", n.payloadFields().messageId)
    }

    // --- Run 8: garbled payloads read as all-absent, never throw. ---

    @Test fun garbledPayloadsReadAsEmpty() {
        assertEquals(NotificationPayload.EMPTY, fields(""))
        assertEquals(NotificationPayload.EMPTY, fields("reminder:due"))
        assertEquals(NotificationPayload.EMPTY, fields("{not json"))
        assertEquals(NotificationPayload.EMPTY, fields("""["video_id"]"""))
        assertEquals(NotificationPayload.EMPTY, fields("42"))
    }

    @Test fun oddlyShapedFieldsReadAsAbsent() {
        val f = fields("""{"video_id":{"nested":1},"comment_id":["x"],"mark":null,"with":"  "}""")
        assertNull(f.videoId)
        assertNull(f.commentId)
        assertNull(f.mark)
        assertNull(f.withName)
        // A number still reads, by its text.
        assertEquals("42", fields("""{"video_id":42}""").videoId)
    }

    @Test fun garbledPayloadEntryStillParsesAndRenders() {
        val n = NotificationsWire.parseNotification(JSONObject(
            """{"id":"n-4","kind":"comment","summary":"linz commented on your video","payload":"{oops","created_at_unix":1796003000,"read":false}"""
        ))
        assertEquals("n-4", n.id)
        assertEquals(NotificationPayload.EMPTY, n.payloadFields())
        assertEquals("COMMENT", NotificationsWords.kindLabel(n.kind))
    }

    // --- Run 8: per-kind plain labels. ---

    @Test fun kindLabelsArePlainWordsPerKind() {
        assertEquals("REMINDER", NotificationsWords.kindLabel("reminder"))
        assertEquals("MESSAGE", NotificationsWords.kindLabel("talk"))
        assertEquals("ROOM", NotificationsWords.kindLabel("room"))
        assertEquals("COMMENT", NotificationsWords.kindLabel("comment"))
        assertEquals("MARK", NotificationsWords.kindLabel("mark"))
        assertEquals("LIKE", NotificationsWords.kindLabel("like"))
        assertEquals("FOLLOWER", NotificationsWords.kindLabel("follow"))
        assertEquals("FRIENDS", NotificationsWords.kindLabel("friend_request"))
        assertEquals("FRIENDS", NotificationsWords.kindLabel("friend_accepted"))
    }

    @Test fun unknownKindsGetTheNeutralLabel() {
        assertEquals("NOTICE", NotificationsWords.kindLabel("something_new"))
        assertEquals("NOTICE", NotificationsWords.kindLabel(""))
        assertEquals("NOTICE", NotificationsWords.kindLabel("  "))
    }

    // --- Run 8: the unread count and the door's words agree
    // with mark-read and dismiss, for every kind alike. ---

    @Test fun unreadCountAndDoorLabelFollowTheList() {
        assertEquals("NOTIFICATIONS", NotificationsWords.doorLabel(0))
        assertEquals("NOTIFICATIONS (2 NEW)", NotificationsWords.doorLabel(2))
    }

    @Test fun everyKindMarksReadsAndDismissesTheSame() = runBlocking {
        val kinds = listOf(
            "reminder", "talk", "room", "comment", "mark",
            "like", "follow", "friend_request", "friend_accepted",
            "something_new",
        )
        val fake = FakeNotificationsRepository()
        val stood = kinds.map { kind -> fake.stand(kind, "A $kind stands") }
        assertEquals(kinds.size, NotificationsWords.unreadCount(fake.list()))
        // Mark-read is generic: every kind flips, the count follows.
        for (item in stood) {
            fake.markRead(item.id)
            assertTrue(fake.list().first { it.id == item.id }.read)
        }
        assertEquals(0, NotificationsWords.unreadCount(fake.list()))
        // Dismiss is generic too: every kind leaves, none linger.
        for (item in stood) fake.dismiss(item.id)
        assertTrue(fake.list().isEmpty())
    }

    @Test fun momentLineSpeaksPlainlyOrNotAtAll() {
        assertEquals("", NotificationsWords.momentLine(0L))
        assertEquals("", NotificationsWords.momentLine(-5L))
        assertTrue(NotificationsWords.momentLine(1796000000L).contains("2026"))
    }
}
