package com.macksie.app.houses

import com.macksie.app.meetings.MeetingsWire
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The Houses wire, held to the W3 Core contract's exact
 * shapes (coordinator-proven 17/17 against the live Core):
 * the house, my houses, the hands body, the house room's
 * door (the meetings door shape with the house's id on it),
 * the small house face the other rooms carry, and the
 * family refusal sentence carried whole.
 */
class HousesWireTest {

    private val houseJson = """
        {"id":"h-1","name":"Knight's Shirts","owner":"knight",
         "hands":["dame","sage"],"created_at":1796000000}
    """.trimIndent()

    @Test
    fun houseParsesTheContractShape() {
        val house = HousesWire.parseHouse(JSONObject(houseJson))
        assertEquals("h-1", house.id)
        assertEquals("Knight's Shirts", house.name)
        assertEquals("knight", house.owner)
        assertEquals(listOf("dame", "sage"), house.hands)
        assertEquals(1796000000L, house.createdAt)
    }

    @Test
    fun houseAnswerReadsTheHouseAloneOrNested() {
        val alone = HousesWire.parseHouseAnswer(JSONObject(houseJson))
        assertEquals("h-1", alone.id)
        val nested = HousesWire.parseHouseAnswer(JSONObject("""{"house":$houseJson}"""))
        assertEquals("Knight's Shirts", nested.name)
        assertEquals(2, nested.hands.size)
    }

    @Test
    fun houseListReadsTheHousesFieldAndABareArray() {
        val wrapped = HousesWire.parseHouseList(
            JSONObject("""{"houses":[$houseJson]}"""), null,
        )
        assertEquals(1, wrapped.size)
        assertEquals("h-1", wrapped[0].id)
        val (root, bare) = HousesWire.splitRoot("""[$houseJson]""")
        assertNull(root)
        val bareList = HousesWire.parseHouseList(root, bare)
        assertEquals(1, bareList.size)
        assertEquals("Knight's Shirts", bareList[0].name)
    }

    @Test
    fun createBodyCarriesTheName() {
        val body = HousesWire.buildCreateBody("Knight's Shirts")
        assertEquals("Knight's Shirts", body.getString("name"))
        assertEquals(1, body.length())
    }

    @Test
    fun handBodyCarriesTheMemberAndTheAct() {
        val add = HousesWire.buildHandBody("dame", "add")
        assertEquals("dame", add.getString("member"))
        assertEquals("add", add.getString("action"))
        val remove = HousesWire.buildHandBody("dame", "remove")
        assertEquals("remove", remove.getString("action"))
    }

    @Test
    fun houseRoomDoorIsTheMeetingsDoorWithTheHouseId() {
        val door = MeetingsWire.parseDoor(
            JSONObject(
                """
                {"id":"room-1","name":"Knight's Shirts","host":"knight",
                 "house_id":"h-1","members":["knight","dame","sage"],
                 "placement":"hearth","cap":12,"sealed":true,"persistent":true,
                 "scheduled_at":null,"present":null,"stage":[],"hands":[],
                 "voice":[],"created_at":1796000000}
                """.trimIndent(),
            ),
        )
        assertEquals("room-1", door.id)
        assertEquals("h-1", door.houseId)
        assertEquals("knight", door.host)
        assertEquals(listOf("knight", "dame", "sage"), door.members)
        assertTrue(door.persistent)
        assertTrue(door.sealed)
    }

    @Test
    fun aPlainMeetingDoorHasNoHouse() {
        val door = MeetingsWire.parseDoor(
            JSONObject("""{"id":"room-2","name":"Sunday","host":"dame","house_id":null}"""),
        )
        assertNull(door.houseId)
    }

    @Test
    fun houseRefReadsTheObjectTheBareIdAndNothing() {
        val withObject = HousesWire.parseHouseRef(
            JSONObject("""{"house":{"id":"h-1","name":"Knight's Shirts"}}"""),
        )
        assertEquals("h-1", withObject?.id)
        assertEquals("Knight's Shirts", withObject?.name)
        val bareId = HousesWire.parseHouseRef(JSONObject("""{"house":"h-9"}"""))
        assertEquals("h-9", bareId?.id)
        assertNull(bareId?.name)
        assertNull(HousesWire.parseHouseRef(JSONObject("""{"house":null}""")))
        assertNull(HousesWire.parseHouseRef(JSONObject("""{}""")))
        val unresolved = HousesWire.parseHouseRef(
            JSONObject("""{"house":{"id":"h-2","name":null}}"""),
        )
        assertEquals("h-2", unresolved?.id)
        assertNull(unresolved?.name)
    }

    @Test
    fun standingAndPeopleWordsArePlain() {
        val house = HousesWire.parseHouse(JSONObject(houseJson))
        assertEquals("You hold this house.", HousesWords.standingWords(house, "knight"))
        assertEquals("You are a hand of this house.", HousesWords.standingWords(house, "dame"))
        assertEquals("You do not stand in this house.", HousesWords.standingWords(house, "marigold"))
        assertTrue(HousesWords.isOwner(house, "knight"))
        assertFalse(HousesWords.isOwner(house, "dame"))
        assertTrue(HousesWords.isHand(house, "sage"))
        assertEquals(
            "Held by knight. Hands: dame, sage.",
            HousesWords.peopleWords(house),
        )
        val noHands = HousesWire.parseHouse(
            JSONObject("""{"id":"h-2","name":"Solo","owner":"knight","hands":[]}"""),
        )
        assertEquals(
            "Held by knight. No hands are named yet.",
            HousesWords.peopleWords(noHands),
        )
    }

    @Test
    fun familySentenceIsTheCoresOwnWords() {
        assertEquals(
            "A family member cannot use Houses. The family version has no Houses.",
            HousesWords.FAMILY_SENTENCE,
        )
    }
}
