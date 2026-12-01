package com.macksie.app.launcher

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The drawer's shaping beyond the shelf itself (Launcher
 * Part 2): the essentials pinned at the top, and the Home-role
 * ask's decline-persistence — both pure, both proven here with
 * fakes, no phone required.
 */
class DrawerShapingTest {

    // -- Essentials pinning --------------------------------------

    @Test
    fun essentialsPinInStandingOrder() {
        val present = setOf("settings", "camera", "messages", "phone")
        assertEquals(
            listOf("phone", "messages", "camera", "settings"),
            EssentialPins.pin(present),
        )
    }

    @Test
    fun essentialsKeepOnlyWhatThePhoneHas() {
        assertEquals(
            listOf("phone", "settings"),
            EssentialPins.pin(setOf("settings", "phone")),
        )
        assertEquals(emptyList<String>(), EssentialPins.pin(emptySet()))
        assertEquals(
            listOf("camera"),
            EssentialPins.pin(setOf("camera")),
        )
    }

    @Test
    fun essentialsNeverInventTiles() {
        // Unknown keys are not essentials and never pin.
        assertEquals(
            listOf("phone"),
            EssentialPins.pin(setOf("phone", "browser", "wallet")),
        )
    }

    // -- Home-role decline persistence ---------------------------

    /** A fake one-bit store, standing in for SharedPreferences. */
    private class FakeAskedStore(var asked: Boolean = false) : AskedStore {
        override fun read(): Boolean = asked
        override fun write(value: Boolean) {
            asked = value
        }
    }

    @Test
    fun firstEntryMayAskOnce() {
        val gate = HomeRoleGate(FakeAskedStore())
        assertTrue(gate.shouldAsk(isDefaultHome = false))
        assertTrue(gate.claim(isDefaultHome = false))
    }

    @Test
    fun aDeclineIsPersistedAndNeverAskedAgain() {
        val store = FakeAskedStore()
        val gate = HomeRoleGate(store)
        // The member is asked once and declines: the claim was
        // written before the asking, so the answer is persisted.
        assertTrue(gate.claim(isDefaultHome = false))
        assertTrue(store.asked)
        // Every later entry: no ask, no claim, forever.
        assertFalse(gate.shouldAsk(isDefaultHome = false))
        assertFalse(gate.claim(isDefaultHome = false))
        assertFalse(HomeRoleGate(store).shouldAsk(isDefaultHome = false))
    }

    @Test
    fun alreadyHomeIsNeverAsked() {
        val gate = HomeRoleGate(FakeAskedStore())
        assertFalse(gate.shouldAsk(isDefaultHome = true))
        assertFalse(gate.claim(isDefaultHome = true))
    }

    @Test
    fun thePersistedKeyIsTheStandingOne() {
        assertEquals("home-role-asked", HomeRoleAsk.PREF_KEY)
    }
}
