package com.macksie.app.rooms

import com.macksie.app.familymode.FamilyMode
import kotlinx.coroutines.runBlocking
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test
import java.io.IOException

/**
 * The Rooms wire (space 10): fixtures built from the Core's
 * own http_rooms.rs shapes — the room as room_json speaks
 * it, presence under worn names, the kept stretch — the
 * request bodies, the plain words whole, the fake's acts,
 * and the family absence pinned the way the vanishing
 * picker is: the panel does not exist for a kid.
 */
class RoomsWireTest {

    private val roomJson = JSONObject(
        """{
            "topic_id": "plaza:knight:time",
            "name": "The Knight's Table",
            "host": "knight",
            "door": "public",
            "invited": [],
            "allow_trolls": false,
            "slow_seconds": 0,
            "open": true,
            "kept_stretch": 50,
            "presence": [
                {"member": "knight", "worn_name": "Sir Knight", "joined_at": 1796400000},
                {"member": "dame", "worn_name": "dame", "joined_at": 1796450000}
            ],
            "messages": [
                {"id": 1, "author": "knight", "worn_name": "Sir Knight",
                 "body": "The room stands open. Speak as it happens.", "at": 1796460000, "pinned": true},
                {"id": 2, "author": "dame", "worn_name": "dame",
                 "body": "Standing here a moment, then the road.", "at": 1796470000, "pinned": false}
            ]
        }""",
    )

    @Test
    fun parsesARoomWhole() {
        val room = RoomsWire.parseRoom(roomJson)
        assertEquals("plaza:knight:time", room.topicId)
        assertEquals("The Knight's Table", room.name)
        assertEquals("knight", room.host)
        assertEquals("public", room.door)
        assertTrue(room.open)
        assertEquals(50, room.keptStretch)
        assertEquals(2, room.presence.size)
        assertEquals("Sir Knight", room.presence[0].wornName)
        assertEquals(2, room.messages?.size)
        assertTrue(room.messages!![0].pinned)
        assertFalse(room.messages!![1].pinned)
        assertTrue(room.hostedBy("knight"))
        assertFalse(room.hostedBy("dame"))
        assertEquals("dame", room.myPresence("dame")?.wornName)
    }

    @Test
    fun parsesTheListWithoutMessages() {
        val answer = JSONObject("""{"member": "maxwell", "rooms": [$roomJson]}""")
        val list = RoomsWire.parseList(answer)
        assertEquals("maxwell", list.member)
        assertEquals(1, list.rooms.size)
    }

    @Test
    fun wornNameFallsBackToTheMember() {
        val presence = RoomsWire.parsePresence(JSONObject("""{"member": "dame", "joined_at": 5}"""))
        assertEquals("dame", presence.wornName)
        assertEquals(5L, presence.joinedAt)
    }

    @Test
    fun buildsTheRoadsOwnBodies() {
        val open = RoomsWire.buildOpenBody("invited", listOf(" dame ", "", "knight"), true, 30)
        assertEquals("invited", open.getString("door"))
        assertEquals(2, open.getJSONArray("invited").length())
        assertEquals("dame", open.getJSONArray("invited").getString(0))
        assertTrue(open.getBoolean("allow_trolls"))
        assertEquals(30L, open.getLong("slow_seconds"))

        val joinBlank = RoomsWire.buildJoinBody("  ")
        assertFalse(joinBlank.has("worn_name"))
        val joinWorn = RoomsWire.buildJoinBody("Sir Knight")
        assertEquals("Sir Knight", joinWorn.getString("worn_name"))

        assertEquals("hello", RoomsWire.buildPostBody("hello").getString("body"))
        assertEquals(7L, RoomsWire.buildPinBody(7).getLong("message_id"))
        val mark = RoomsWire.buildMarkBody(7, "rise")
        assertEquals(7L, mark.getLong("message_id"))
        assertEquals("rise", mark.getString("mark"))
    }

    @Test
    fun theWordsStandWhole() {
        assertEquals(
            "A family member cannot use Rooms. The family version has no chatrooms.",
            RoomsWords.FAMILY_WORDS,
        )
        assertTrue(RoomsWords.INTRO.contains("pin a line to the board to keep it"))
        assertEquals("Slow mode stands: one line every 30 seconds.", RoomsWords.slowWords(30))
        assertEquals("No slow mode stands in this room.", RoomsWords.slowWords(0))
        assertEquals(
            "No troll costumes in this room — everyone stands under a name.",
            RoomsWords.trollWords(false),
        )
        assertEquals("Troll costumes are allowed in this room.", RoomsWords.trollWords(true))
        assertEquals("The door admits only the invited.", RoomsWords.doorWords("invited"))
        assertEquals("The door stands open to everyone.", RoomsWords.doorWords("public"))
        assertTrue(RoomsWords.keptWords(50).contains("last 50 lines"))
        assertEquals(listOf("public", "members", "invited"), RoomsWords.DOORS.map { it.first })
    }

    @Test
    fun roomsDoNotExistInTheFamilyVersion() {
        // KIDS-MODE §2: space 10 is ABSENT — plain lattice on
        // the grid, and the door guard never stands the panel.
        assertEquals(FamilyMode.State.ABSENT, FamilyMode.state(RoomsDoor.SPACE))
        assertFalse(RoomsDoor.stands(isKid = true))
        assertTrue(RoomsDoor.stands(isKid = false))
    }

    @Test
    fun theFakeJoinsSpeaksPinsAndRefusesFamily() = runBlocking {
        val fake = FakeRoomsRepository(member = "dame")
        val list = fake.rooms()
        assertEquals(1, list.rooms.size)
        val topicId = list.rooms[0].topicId

        fake.join(topicId, "")
        var room = fake.room(topicId)
        assertEquals("dame", room.myPresence("dame")?.wornName)

        val line = fake.post(topicId, "A line from the fake road.")
        assertEquals("dame", line.author)
        room = fake.room(topicId)
        assertEquals(3, room.messages?.size)

        fake.pin(topicId, line.id)
        room = fake.room(topicId)
        assertTrue(room.messages!!.first { it.id == line.id }.pinned)

        fake.leave(topicId)
        room = fake.room(topicId)
        assertEquals(null, room.myPresence("dame"))

        val familyFake = FakeRoomsRepository(member = "kid", family = true)
        try {
            familyFake.rooms()
            fail("a family member must be refused whole")
        } catch (expected: IOException) {
            assertEquals(RoomsWords.FAMILY_WORDS, expected.message)
        }
    }

    @Test
    fun theFakeKeepsOnlyTheKeptStretch() = runBlocking {
        val fake = FakeRoomsRepository(member = "dame")
        val topicId = FakeRoomsRepository.OPEN_ROOM.topicId
        fake.join(topicId, "dame")
        repeat(60) { fake.post(topicId, "line $it") }
        val room = fake.room(topicId)
        assertEquals(50, room.messages?.size)
        assertEquals("line 59", room.messages!!.last().body)
    }
}
