package com.macksie.app.arrangement

import kotlinx.coroutines.runBlocking
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The arrangement drawing (Modules Plan Wave 1, Android
 * half): the wire shaping from the Core's actual road
 * shapes, the resolve over the canonical table, and the
 * pinned row — the member's own pins, in butterfly order,
 * never a computed ranking.
 */
class ArrangementWireTest {

    private val canonical: Map<Int, Pair<String, String>> =
        (1..33).associateWith { n -> "Space $n" to "Line $n" }
    private val kits = mapOf("road" to "The Road", "sentry" to "The Sentry")

    @Test
    fun parsesTheRoadsOwnShape() {
        val answer = JSONObject(
            """{"arrangement":{"version":1,"spaces":{
                "14":{"kit":"road"},
                "21":{"quiet":true},
                "1":{"pinned":true},
                "5":{"kit":"sentry","quiet":true,"pinned":true}
            },"devices":{}}}""",
        )
        val arrangement = ArrangementWire.parse(answer)
        assertEquals(1, arrangement.version)
        assertEquals(4, arrangement.spaces.size)
        assertEquals("road", arrangement.entry(14).kit)
        assertTrue(arrangement.entry(21).quiet)
        assertTrue(arrangement.entry(1).pinned)
        assertEquals("sentry", arrangement.entry(5).kit)
        assertTrue(arrangement.entry(5).quiet)
        assertTrue(arrangement.entry(5).pinned)
        assertTrue(arrangement.entry(9).isDefault)
    }

    @Test
    fun parsesABareArrangementToo() {
        val arrangement = ArrangementWire.parse(
            JSONObject("""{"version":1,"spaces":{"3":{"pinned":true}}}"""),
        )
        assertTrue(arrangement.entry(3).pinned)
    }

    @Test
    fun theHouseSetIsEmptyAndDrawsAsToday() {
        val arrangement = ArrangementWire.parse(JSONObject("""{"arrangement":{"version":1,"spaces":{},"devices":{}}}"""))
        assertEquals(Arrangement.HOUSE, arrangement.copy(devices = Arrangement.HOUSE.devices))
        val resolved = ArrangementResolve.resolve(arrangement, canonical, kits)
        assertEquals(33, resolved.size)
        assertTrue(resolved.all { it.kitName == null && !it.quiet && !it.pinned })
        assertTrue(ArrangementResolve.pinnedRow(resolved).isEmpty())
    }

    @Test
    fun malformedEntriesAreDroppedNeverGuessed() {
        val answer = JSONObject(
            """{"arrangement":{"version":1,"spaces":{
                "0":{"pinned":true},
                "34":{"pinned":true},
                "x":{"pinned":true},
                "7":{},
                "8":{"kit":""},
                "9":{"quiet":false,"pinned":false}
            }}}""",
        )
        val arrangement = ArrangementWire.parse(answer)
        assertTrue(arrangement.spaces.isEmpty())
    }

    @Test
    fun aHungKitStandsBesideTheCanonicalNameAndTheHomeRoomStays() {
        val arrangement = ArrangementWire.parse(
            JSONObject("""{"arrangement":{"spaces":{"14":{"kit":"road"}}}}"""),
        )
        val resolved = ArrangementResolve.resolve(arrangement, canonical, kits)
        val commons = resolved.first { it.n == 14 }
        assertEquals("Space 14", commons.name)
        assertEquals("road", commons.kitId)
        assertEquals("The Road", commons.kitName)
        assertEquals("Space 14", commons.homeName)
    }

    @Test
    fun anUnknownKitHangsNothingButQuietAndPinStand() {
        val arrangement = ArrangementWire.parse(
            JSONObject("""{"arrangement":{"spaces":{"14":{"kit":"nope","quiet":true,"pinned":true}}}}"""),
        )
        val space = ArrangementResolve.resolve(arrangement, canonical, kits).first { it.n == 14 }
        assertNull(space.kitName)
        assertNull(space.kitId)
        assertTrue(space.quiet)
        assertTrue(space.pinned)
    }

    @Test
    fun theFrameSpacesAreNeverHungQuietedOrPinned() {
        val arrangement = ArrangementWire.parse(
            JSONObject(
                """{"arrangement":{"spaces":{
                    "22":{"kit":"road","quiet":true,"pinned":true},
                    "33":{"kit":"road","quiet":true,"pinned":true}
                }}}""",
            ),
        )
        val resolved = ArrangementResolve.resolve(arrangement, canonical, kits)
        for (n in listOf(22, 33)) {
            val space = resolved.first { it.n == n }
            assertNull("space $n", space.kitName)
            assertFalse("space $n", space.quiet)
            assertFalse("space $n", space.pinned)
        }
        assertTrue(resolved.first { it.n == 33 }.centre)
    }

    @Test
    fun thePinnedRowIsTheMembersOwnPinsInButterflyOrder() {
        val arrangement = ArrangementWire.parse(
            JSONObject("""{"arrangement":{"spaces":{"20":{"pinned":true},"3":{"pinned":true},"33":{"pinned":true}}}}"""),
        )
        val resolved = ArrangementResolve.resolve(arrangement, canonical, kits)
        assertEquals(
            listOf(3, 20),
            ArrangementResolve.pinnedRow(resolved).map { it.n },
        )
    }

    @Test
    fun theFakeStandsInTheRoadsOwnShape() = runBlocking {
        val fake = FakeArrangementRepository()
        val arrangement = fake.arrangement()
        assertEquals("road", arrangement.entry(14).kit)
        assertTrue(arrangement.entry(21).quiet)
        assertTrue(arrangement.entry(1).pinned)
        val house = FakeArrangementRepository(FakeArrangementRepository.HOUSE_SET).arrangement()
        assertTrue(house.spaces.isEmpty())
    }

    @Test
    fun theWordsStandWhole() {
        assertEquals(
            "Hangs here: The Road. The home room is one flip behind — nothing here turns on its own.",
            ArrangementWords.hungLine("The Road"),
        )
        assertTrue(ArrangementWords.QUIET_LINE.contains("still opens"))
        assertTrue(ArrangementWords.PINNED_LINE.contains("pinned row"))
        assertTrue(ArrangementWords.MADE_ON_DESKTOP_LINE.contains("Arrange my butterfly"))
        assertTrue(ArrangementWords.LIST_INTRO.contains("33 rooms"))
    }
}
