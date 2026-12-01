package com.macksie.app.meetings

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The meetings wire, held to the M1 contract's exact shapes:
 * the door view (with its nullable present and scheduled_at),
 * the room with its thread (system lines apart), and the join
 * answer (sealed, keyed, with a standing).
 */
class MeetingsWireTest {

    @Test
    fun doorParsesTheContractShape() {
        val door = MeetingsWire.parseDoor(
            JSONObject(
                """{"id":"m-1","name":"Sunday room","host":"knight",
                   "members":["knight","dame"],"placement":"hearth","cap":12,
                   "sealed":true,"persistent":true,"scheduled_at":1796000000,
                   "present":3,"stage":["knight"],"hands":["dame"]}""",
            ),
        )
        assertEquals("m-1", door.id)
        assertEquals("Sunday room", door.name)
        assertEquals("knight", door.host)
        assertEquals(listOf("knight", "dame"), door.members)
        assertEquals("hearth", door.placement)
        assertEquals(12, door.cap)
        assertTrue(door.sealed)
        assertTrue(door.persistent)
        assertEquals(1796000000L, door.scheduledAt)
        assertEquals(3, door.present)
        assertEquals(listOf("knight"), door.stage)
        assertEquals(listOf("dame"), door.hands)
    }

    @Test
    fun doorNullablesStayNull() {
        val door = MeetingsWire.parseDoor(
            JSONObject(
                """{"id":"m-2","name":"Quick word","host":"dame","members":["dame"],
                   "placement":"hearth","cap":12,"sealed":false,"persistent":false,
                   "scheduled_at":null,"present":null,"stage":[],"hands":[]}""",
            ),
        )
        assertNull(door.scheduledAt)
        assertNull(door.present)
        assertFalse(door.sealed)
        assertEquals(emptyList<String>(), door.stage)
    }

    @Test
    fun doorListReadsTheMeetingsField() {
        val doors = MeetingsWire.parseDoorList(
            JSONObject(
                """{"meetings":[
                   {"id":"m-1","name":"One","host":"knight","members":[],"placement":"hearth",
                    "cap":12,"sealed":true,"persistent":false,"scheduled_at":null,
                    "present":0,"stage":[],"hands":[]},
                   {"id":"m-2","name":"Two","host":"dame","members":[],"placement":"hearth",
                    "cap":12,"sealed":false,"persistent":true,"scheduled_at":1796000000,
                    "present":null,"stage":[],"hands":[]}]}""",
            ),
        )
        assertEquals(2, doors.size)
        assertEquals("One", doors[0].name)
        assertEquals("Two", doors[1].name)
        assertNull(doors[1].present)
    }

    @Test
    fun roomCarriesItsThreadWithSystemLinesApart() {
        val room = MeetingsWire.parseRoom(
            JSONObject(
                """{"id":"m-1","name":"Sunday room","host":"knight",
                   "members":["knight","dame"],"placement":"hearth","cap":12,
                   "sealed":true,"persistent":true,"scheduled_at":null,"present":2,
                   "stage":["knight"],"hands":[],
                   "posts":[
                     {"author":"knight","body":"Morning.","at":1795999000,"system":false},
                     {"author":"","body":"dame was raised to the stage.","at":1795999500,"system":true}]}""",
            ),
        )
        assertEquals("m-1", room.door.id)
        assertEquals(2, room.posts.size)
        assertFalse(room.posts[0].system)
        assertEquals("Morning.", room.posts[0].body)
        assertTrue(room.posts[1].system)
        assertEquals("dame was raised to the stage.", room.posts[1].body)
    }

    @Test
    fun joinParsesSealedWithKeyAndStanding() {
        val join = MeetingsWire.parseJoin(
            JSONObject(
                """{"url":"wss://home.example","token":"tok-1","sealed":true,
                   "e2ee_key":"a2V5","stage":true,"voice":true}""",
            ),
        )
        assertEquals("wss://home.example", join.url)
        assertEquals("tok-1", join.token)
        assertTrue(join.sealed)
        assertEquals("a2V5", join.e2eeKey)
        assertTrue(join.stage)
        assertTrue(join.voice)
    }

    @Test
    fun joinUnsealedHasNoKeyAndFloorStanding() {
        val join = MeetingsWire.parseJoin(
            JSONObject(
                """{"url":"wss://home.example","token":"tok-2","sealed":false,
                   "e2ee_key":null,"stage":false,"voice":false}""",
            ),
        )
        assertFalse(join.sealed)
        assertNull(join.e2eeKey)
        assertFalse(join.stage)
        assertFalse(join.voice)
    }

    @Test
    fun joinStandingMayRideAsLists() {
        val join = MeetingsWire.parseJoin(
            JSONObject(
                """{"url":"wss://home.example","token":"tok-3","sealed":true,
                   "e2ee_key":"a2V5","stage":["knight"],"voice":["knight","dame"]}""",
            ),
            me = "dame",
        )
        assertFalse(join.stage)
        assertTrue(join.voice)
    }

    @Test
    fun doorLineSpeaksPlainly() {
        val door = MeetingsWire.parseDoor(
            JSONObject(
                """{"id":"m-1","name":"Sunday room","host":"knight","members":[],
                   "placement":"hearth","cap":12,"sealed":true,"persistent":true,
                   "scheduled_at":null,"present":3,"stage":[],"hands":[]}""",
            ),
        )
        val line = MeetingWords.doorLine(door)
        assertTrue(line.contains("HEARTH"))
        assertTrue(line.contains("SEALED"))
        assertTrue(line.contains("up to 12 present"))
        assertTrue(line.contains("3 here now"))
    }

    // -- M2: placement, the move, and Go Live -------------------

    @Test
    fun createBodyCarriesPlacementAndSpokenSeal() {
        val body = MeetingsWire.buildCreateBody(
            name = "Big room",
            members = listOf("knight", "dame"),
            persistent = false,
            scheduledAt = null,
            cap = null,
            placement = "relay",
            sealed = false,
        )
        assertEquals("Big room", body.getString("name"))
        assertEquals("relay", body.getString("placement"))
        assertTrue(body.has("sealed"))
        assertFalse(body.getBoolean("sealed"))
        assertEquals(2, body.getJSONArray("members").length())
    }

    @Test
    fun createBodyLeavesAnUnspokenSealToTheCore() {
        val body = MeetingsWire.buildCreateBody(
            name = "Home room",
            members = emptyList(),
            persistent = true,
            scheduledAt = 1796000000L,
            cap = 12,
            placement = "hearth",
            sealed = null,
        )
        assertEquals("hearth", body.getString("placement"))
        assertFalse(body.has("sealed"))
        assertEquals(1796000000L, body.getLong("scheduled_at"))
        assertEquals(12, body.getInt("cap"))
    }

    @Test
    fun relayDoorParsesAndTheTruthIsPrinted() {
        val door = MeetingsWire.parseDoor(
            JSONObject(
                """{"id":"m-9","name":"Big room","host":"knight","members":["knight"],
                   "placement":"relay","cap":100,"sealed":false,"persistent":false,
                   "scheduled_at":null,"present":40,"stage":["knight"],"hands":[]}""",
            ),
        )
        assertEquals("relay", door.placement)
        assertEquals(100, door.cap)
        assertTrue(MeetingWords.doorLine(door).contains("RELAY"))
        assertEquals(
            "This room stands on the kingdom's relay. The relay carries it and can see it.",
            MeetingWords.RELAY_TRUTH,
        )
        assertEquals("In this house", MeetingWords.placementWords("hearth"))
        assertEquals("On the kingdom's relay", MeetingWords.placementWords("relay"))
    }

    @Test
    fun moveBodyNamesTheDestination() {
        assertEquals("relay", MeetingsWire.buildMoveBody("relay").getString("to"))
        assertEquals("hearth", MeetingsWire.buildMoveBody("hearth").getString("to"))
    }

    @Test
    fun liveParsesTheContractShape() {
        val live = LivesWire.parseLive(
            JSONObject(
                """{"id":"l-1","host":"knight","title":"Evening songs","door":"invited",
                   "members":["knight","dame"],"stage":["knight"],
                   "marks":{"rise":3,"witness":2},"watchers":41,"cap":200,
                   "started_at":1796000000,"ended_at":null,"on_air":true}""",
            ),
        )
        assertEquals("l-1", live.id)
        assertEquals("knight", live.host)
        assertEquals("Evening songs", live.title)
        assertEquals("invited", live.door)
        assertEquals(listOf("knight", "dame"), live.members)
        assertEquals(listOf("knight"), live.stage)
        assertEquals(3, live.marks["rise"])
        assertEquals(2, live.marks["witness"])
        assertEquals(41, live.watchers)
        assertEquals(200, live.cap)
        assertEquals(1796000000L, live.startedAt)
        assertNull(live.endedAt)
        assertTrue(live.onAir)
        val line = LiveWords.doorLine(live)
        assertTrue(line.contains("ON AIR"))
        assertTrue(line.contains("41 watching"))
        assertTrue(line.contains("of 200"))
    }

    @Test
    fun liveWatchersMayBeUncountedAndEndedIsARecord() {
        val live = LivesWire.parseLive(
            JSONObject(
                """{"id":"l-2","host":"dame","title":"Done","door":"public",
                   "members":[],"stage":["dame"],"marks":{},"watchers":null,
                   "started_at":1795900000,"ended_at":1795950000,"on_air":false}""",
            ),
        )
        assertNull(live.watchers)
        assertEquals(200, live.cap)
        assertFalse(live.onAir)
        assertEquals(1795950000L, live.endedAt)
        assertTrue(LiveWords.doorLine(live).contains("ENDED"))
    }

    @Test
    fun liveListReadsTheLivesFieldInOrder() {
        val lives = LivesWire.parseLiveList(
            JSONObject(
                """{"lives":[
                   {"id":"l-1","host":"knight","title":"On air","door":"public","members":[],
                    "stage":[],"marks":{},"watchers":5,"cap":200,"started_at":1796000000,
                    "ended_at":null,"on_air":true},
                   {"id":"l-2","host":"dame","title":"Over","door":"members","members":[],
                    "stage":[],"marks":{},"watchers":null,"cap":200,"started_at":1795900000,
                    "ended_at":1795950000,"on_air":false}]}""",
            ),
        )
        assertEquals(2, lives.size)
        assertTrue(lives[0].onAir)
        assertFalse(lives[1].onAir)
    }

    @Test
    fun liveRoomCarriesItsThread() {
        val room = LivesWire.parseLiveRoom(
            JSONObject(
                """{"id":"l-1","host":"knight","title":"Songs","door":"public","members":[],
                   "stage":["knight"],"marks":{"rise":1},"watchers":2,"cap":200,
                   "started_at":1796000000,"ended_at":null,"on_air":true,
                   "posts":[{"author":"dame","body":"Sing the river one.","at":1796000100,"system":false}]}""",
            ),
        )
        assertEquals("l-1", room.door.id)
        assertEquals(1, room.posts.size)
        assertEquals("Sing the river one.", room.posts[0].body)
    }

    @Test
    fun createLiveBodyCarriesDoorAndInvitedMembers() {
        val invited = LivesWire.buildCreateLiveBody(
            "Evening songs", "invited", listOf("dame", "tiller"),
        )
        assertEquals("Evening songs", invited.getString("title"))
        assertEquals("invited", invited.getString("door"))
        assertEquals(2, invited.getJSONArray("members").length())
        val open = LivesWire.buildCreateLiveBody("Open stage", "public", emptyList())
        assertEquals("public", open.getString("door"))
        assertFalse(open.has("members"))
    }

    @Test
    fun liveJoinStandingFollowsTheRoleAsked() {
        val stage = LivesWire.parseLiveJoin(
            JSONObject("""{"url":"wss://relay.example","token":"tok-s"}"""), "stage",
        )
        assertEquals("wss://relay.example", stage.url)
        assertEquals("tok-s", stage.token)
        assertTrue(stage.stage)
        assertTrue(stage.voice)
        assertFalse(stage.sealed)
        val watch = LivesWire.parseLiveJoin(
            JSONObject("""{"url":"wss://relay.example","token":"tok-w"}"""), "watch",
        )
        assertFalse(watch.stage)
        assertFalse(watch.voice)
    }

    @Test
    fun markAnswerCarriesThePlacedMarkAndCounts() {
        val answer = LivesWire.parseMarkAnswer(
            JSONObject("""{"placed":"rise","counts":{"rise":4,"sink":1}}"""),
        )
        assertEquals("rise", answer.placed)
        assertEquals(4, answer.counts["rise"])
        assertEquals(1, answer.counts["sink"])
        assertEquals(10, LivesWire.MARKS.size)
        assertEquals("rise", LivesWire.MARKS.first())
        assertEquals("redeem", LivesWire.MARKS.last())
    }

    @Test
    fun liveHostEndCarriesNoMember() {
        val end = LivesWire.buildLiveHostBody("end", null)
        assertEquals("end", end.getString("action"))
        assertFalse(end.has("member"))
        // Even a stray member handed over is never sent for end.
        val endStray = LivesWire.buildLiveHostBody("end", "dame")
        assertFalse(endStray.has("member"))
        val pull = LivesWire.buildLiveHostBody("pull_up", "dame")
        assertEquals("pull_up", pull.getString("action"))
        assertEquals("dame", pull.getString("member"))
        val drop = LivesWire.buildLiveHostBody("drop", "dame")
        assertEquals("drop", drop.getString("action"))
        assertEquals("dame", drop.getString("member"))
    }

    @Test
    fun doorLineOmitsTheUnknown() {
        val door = MeetingsWire.parseDoor(
            JSONObject(
                """{"id":"m-2","name":"Quick word","host":"dame","members":[],
                   "placement":"hearth","cap":0,"sealed":false,"persistent":false,
                   "scheduled_at":null,"present":null,"stage":[],"hands":[]}""",
            ),
        )
        assertEquals("HEARTH", MeetingWords.doorLine(door))
    }
}
