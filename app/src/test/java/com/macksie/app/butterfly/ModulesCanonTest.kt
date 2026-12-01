package com.macksie.app.butterfly

import com.macksie.app.ui.butterfly.Modules
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The canon re-key (THIRTY-THREE.md): the Android module
 * map speaks the canonical numbers and names, so every
 * surface agrees — 12 is the Plaza, 14 the Commons, 15
 * Shops, 16 Meetings, 31 the Wall. (The drift this pins
 * against: 12 Charter, 14 Plaza, 15 Commons, 16 Bridge,
 * 31 Shops.) The Charter and the Bridge keep their faces as
 * doors on the Table's panel; no screen was lost in the
 * renumbering.
 */
class ModulesCanonTest {

    @Test
    fun everySpaceCarriesItsCanonicalName() {
        val expected = mapOf(
            1 to "TALK",
            2 to "MAIL",
            3 to "PLAY",
            4 to "KNOW",
            5 to "GIFTS",
            6 to "INVITE",
            7 to "PHOTOS",
            8 to "THE HERALD",
            9 to "THE LIBRARY",
            10 to "THE ROOMS",
            11 to "THE IVY",
            12 to "THE PLAZA",
            13 to "THE TABLE",
            14 to "THE COMMONS",
            15 to "SHOPS",
            16 to "MEETINGS",
            17 to "THE FORGE",
            18 to "THE WORKBENCH",
            19 to "THE LEDGER",
            20 to "THE STRINGS",
            21 to "THE FAIR",
            22 to "DU",
            23 to "THE FIELD",
            24 to "THE WATCHPOST",
            25 to "THE BEACON",
            26 to "THE WAKE",
            27 to "THE SENTRY",
            28 to "THE ROAD",
            29 to "MEET",
            30 to "ALL APPS",
            31 to "THE WALL",
            32 to "FILES",
            33 to "THE CENTRE",
        )
        assertEquals(33, expected.size)
        for ((space, name) in expected) {
            assertEquals("space $space", name, Modules.slotFor(space).name)
        }
    }

    @Test
    fun theDriftedNamesStandNowhere() {
        val names = (1..33).map { Modules.slotFor(it).name }
        assertTrue("THE CHARTER" !in names)
        assertTrue("THE BRIDGE" !in names)
        assertTrue("THE SHOPS" !in names)
    }

    @Test
    fun theCentreSpeaksHeavenAndHell() {
        // The founder's word (2026-11-30): the middle circle
        // represents heaven and hell — the superseded
        // "what matters most" line stands nowhere.
        assertTrue(Modules.slotFor(33).note.contains("Heaven and Hell"))
    }

    @Test
    fun theSentryNoteSaysLocationSharingInWords() {
        // The audit's ruling: until Sentry's camera exists,
        // the face says what the room IS today.
        val note = Modules.slotFor(27).note.lowercase()
        assertTrue(note.contains("location sharing"))
    }
}
