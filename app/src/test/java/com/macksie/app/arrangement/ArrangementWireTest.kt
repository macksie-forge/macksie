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

    // ---- Wave 3: this phone's own copy ----

    @Test
    fun thePhoneDerivesItsDeviceKeyTheCoresOwnWay() {
        // device_id_for_key: "dev-" + first 12 hex of the
        // SHA-256 of the public key string, as the Core
        // recorded it. The vector below is that derivation
        // for the lab key string, computed from the Core's
        // own formula.
        assertEquals("dev-2a35d45b28eb", PhoneDeviceKey.derive("lab-phone-key"))
        assertEquals("dev-ced378fa59a4", PhoneDeviceKey.derive("MacksieLabPhoneKey"))
        // No key held — not joined — derives no key at all:
        // the read then carries no key, the shared truth.
        assertNull(PhoneDeviceKey.derive(null))
        assertNull(PhoneDeviceKey.derive(""))
        assertNull(PhoneDeviceKey.derive("   "))
    }

    @Test
    fun parsesTheDeviceViewWithACopyStanding() {
        val answer = JSONObject(
            """{"arrangement":{"version":1,"spaces":{"3":{"pinned":true},"14":{"kit":"road"}}},
                "shared":{"version":1,"spaces":{"1":{"pinned":true},"14":{"kit":"road"}}},
                "device":{"key":"dev-labphone01","copy":{"version":1,"spaces":{"3":{"pinned":true}}}}}""",
        )
        val view = ArrangementWire.parseDeviceView(answer)
        assertEquals("dev-labphone01", view.deviceKey)
        assertTrue(view.copyStands)
        assertTrue(view.effective.entry(3).pinned)
        assertTrue(view.effective.entry(1).isDefault)
        assertTrue(view.shared.entry(1).pinned)
        assertFalse(view.shared.entry(3).pinned)
        assertEquals("road", view.effective.entry(14).kit)
        assertTrue(view.copy!!.entry(3).pinned)
    }

    @Test
    fun parsesTheDeviceViewWithNoCopyStanding() {
        val answer = JSONObject(
            """{"arrangement":{"version":1,"spaces":{"1":{"pinned":true}}},
                "shared":{"version":1,"spaces":{"1":{"pinned":true}}},
                "device":{"key":"dev-labphone01","copy":null}}""",
        )
        val view = ArrangementWire.parseDeviceView(answer)
        assertEquals("dev-labphone01", view.deviceKey)
        assertFalse(view.copyStands)
        assertNull(view.copy)
        assertEquals(view.shared.spaces, view.effective.spaces)
        assertEquals(view.shared.version, view.effective.version)
    }

    @Test
    fun anEmptyCopyStillStands() {
        val answer = JSONObject(
            """{"arrangement":{"version":1,"spaces":{}},
                "shared":{"version":1,"spaces":{}},
                "device":{"key":"dev-labphone01","copy":{"version":1,"spaces":{}}}}""",
        )
        val view = ArrangementWire.parseDeviceView(answer)
        assertTrue(view.copyStands)
    }

    @Test
    fun aPlainSharedAnswerShapesToNoCopyStanding() {
        // The pre-Wave-3 shape — and the not-joined read,
        // which carries no key: effective IS shared, exactly
        // as the phone has always drawn.
        val view = ArrangementWire.parseDeviceView(
            JSONObject("""{"arrangement":{"version":1,"spaces":{"1":{"pinned":true}}}}"""),
        )
        assertNull(view.deviceKey)
        assertFalse(view.copyStands)
        assertEquals(view.shared.spaces, view.effective.spaces)
        assertTrue(view.effective.entry(1).pinned)
    }

    @Test
    fun whenACopyStandsTheDrawingDrawsTheEffectiveTruth() {
        // Shared pins space 1 and quiets space 21; the copy
        // un-arranges space 1 (back to the house look),
        // un-quiets nothing, and pins space 3 instead. The
        // Core's effective answer carries that truth; the
        // drawing shapes it through the same resolve as ever.
        val view = ArrangementWire.parseDeviceView(
            JSONObject(
                """{"arrangement":{"version":1,"spaces":{"21":{"quiet":true},"3":{"pinned":true}}},
                    "shared":{"version":1,"spaces":{"1":{"pinned":true},"21":{"quiet":true}}},
                    "device":{"key":"dev-labphone01","copy":{"version":1,"spaces":{"3":{"pinned":true}}}}}""",
            ),
        )
        val resolved = ArrangementResolve.resolve(view.effective, canonical, kits)
        val one = resolved.first { it.n == 1 }
        assertFalse(one.pinned)
        assertFalse(one.quiet)
        assertNull(one.kitName)
        assertTrue(resolved.first { it.n == 3 }.pinned)
        assertTrue(resolved.first { it.n == 21 }.quiet)
        assertEquals(
            listOf(3),
            ArrangementResolve.pinnedRow(resolved).map { it.n },
        )
        // And the shared truth, drawn alone, still pins 1:
        val sharedResolved = ArrangementResolve.resolve(view.shared, canonical, kits)
        assertEquals(
            listOf(1),
            ArrangementResolve.pinnedRow(sharedResolved).map { it.n },
        )
    }

    @Test
    fun whenNoCopyStandsTheDrawingIsTodaysExactDrawing() {
        val sharedJson =
            """{"version":1,"spaces":{"14":{"kit":"road"},"21":{"quiet":true},"1":{"pinned":true}}}"""
        val view = ArrangementWire.parseDeviceView(
            JSONObject(
                """{"arrangement":$sharedJson,"shared":$sharedJson,
                    "device":{"key":"dev-labphone01","copy":null}}""",
            ),
        )
        val viaView = ArrangementResolve.resolve(view.effective, canonical, kits)
        val viaShared = ArrangementResolve.resolve(
            ArrangementWire.parse(JSONObject("""{"arrangement":$sharedJson}""")),
            canonical,
            kits,
        )
        assertEquals(viaShared, viaView)
    }

    @Test
    fun theFakeDeviceViewStandsInTheRoadsOwnShape() = runBlocking {
        val fake = FakeArrangementRepository(
            FakeArrangementRepository.FIXTURE,
            FakeArrangementRepository.COPY_VIEW,
        )
        val view = fake.deviceView()
        assertTrue(view.copyStands)
        assertEquals("dev-labphone01", view.deviceKey)
        assertTrue(view.shared.entry(1).pinned)
        assertTrue(view.effective.entry(3).pinned)
        assertTrue(view.effective.entry(1).isDefault)
        // arrangement() IS the effective truth, so every
        // existing drawing hand draws the copy's truth.
        assertEquals(view.effective, fake.arrangement())
        // And a fake with no view stands exactly as before.
        val plain = FakeArrangementRepository()
        assertFalse(plain.deviceView().copyStands)
        assertEquals(plain.arrangement(), plain.deviceView().effective)
    }

    @Test
    fun theCopyWordsStandWhole() {
        assertEquals(
            "This phone has its own copy of your butterfly.",
            ArrangementWords.PHONE_COPY_LINE,
        )
        assertEquals(
            ArrangementWords.MADE_ON_DESKTOP_LINE,
            ArrangementWords.arrangementNote(copyStands = false),
        )
        assertEquals(
            ArrangementWords.MADE_ON_DESKTOP_COPY_LINE,
            ArrangementWords.arrangementNote(copyStands = true),
        )
        // The copy note still tells the making truth — the
        // copy was made on a desktop — and names the copy.
        assertTrue(ArrangementWords.MADE_ON_DESKTOP_COPY_LINE.contains("Arrange my butterfly"))
        assertTrue(ArrangementWords.MADE_ON_DESKTOP_COPY_LINE.contains(ArrangementWords.PHONE_COPY_LINE.removeSuffix(".")))
        assertTrue(ArrangementWords.MADE_ON_DESKTOP_COPY_LINE.contains("this phone draws that copy"))
        // The shared note never claims a copy.
        assertFalse(ArrangementWords.MADE_ON_DESKTOP_LINE.contains("own copy"))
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
