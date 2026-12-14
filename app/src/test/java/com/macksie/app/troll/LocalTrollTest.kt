package com.macksie.app.troll

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** The no-login troll and its save, pinned to the shipped Core's rules. */
class LocalTrollTest {

    private class MemoryPrefs : TrollPrefs {
        val map = mutableMapOf<String, String>()
        var failAfterWrites: Int? = null
        override fun get(key: String) = map[key]
        override fun putAll(values: Map<String, String?>) {
            values.forEach { (k, v) -> if (v == null) map.remove(k) else map[k] = v }
        }
    }

    private fun troll(prefs: TrollPrefs = MemoryPrefs(), key: String = "device-key-A") =
        LocalTroll(prefs, { key })

    @Test
    fun theFirstOpenMakesATrollWithNoLoginAndNoNetwork() {
        val standing = troll().standing()
        assertTrue(standing.mask in LocalTroll.MASKS)
        assertEquals("troll:${standing.mask}", standing.key)
        assertFalse(standing.saved)
        assertEquals(standing.mask, standing.displayName)
    }

    @Test
    fun theSameDeviceKeyIsTheSameTrollEveryTime() {
        val prefs = MemoryPrefs()
        val first = troll(prefs).standing()
        val again = troll(prefs).standing()
        assertEquals(first, again)
    }

    @Test
    fun savingAddsANameAndMovesNothing() {
        val prefs = MemoryPrefs()
        val t = troll(prefs)
        val before = t.standing()
        val kept = t.keep("Bo-Peep", "a long enough phrase") as LocalTroll.KeepResult.Kept
        // The permanent key and the fingerprint (where data is filed)
        // are exactly what they were: nothing is carried because
        // nothing moves.
        assertEquals(before.key, kept.standing.key)
        assertEquals(before.fingerprint, kept.standing.fingerprint)
        assertEquals(before.mask, kept.standing.mask)
        assertEquals("bo-peep", kept.standing.savedName)
        assertEquals("bo-peep", kept.standing.displayName)
        // And it holds after a restart.
        assertEquals(kept.standing, troll(prefs).standing())
    }

    @Test
    fun theSavedPasswordFitsAndAWrongOneDoesNot() {
        val t = troll()
        t.standing()
        assertFalse(t.passwordFits("anything at all"))
        t.keep("quillfeather", "a long enough phrase")
        assertTrue(t.passwordFits("a long enough phrase"))
        assertFalse(t.passwordFits("a long enough phrasE"))
    }

    @Test
    fun thePasswordIsNotStoredInTheClear() {
        val prefs = MemoryPrefs()
        troll(prefs).keep("quillfeather", "a long enough phrase")
        assertTrue(prefs.map.values.none { it.contains("a long enough phrase") })
    }

    @Test
    fun theNameAndPasswordRulesAreTheCoresAndRefusalsChangeNothing() {
        val prefs = MemoryPrefs()
        val t = troll(prefs)
        val before = t.standing()
        for (bad in listOf("x", "has space", "UPPER!!", "a".repeat(25), "knight", "dame", "maxwell", "troll")) {
            assertTrue(bad, t.keep(bad, "a long enough phrase") is LocalTroll.KeepResult.Refused)
        }
        assertTrue(t.keep("fine-name", "short") is LocalTroll.KeepResult.Refused)
        assertTrue(t.keep("fine-name", "fine-name") is LocalTroll.KeepResult.Refused)
        assertEquals(before, t.standing())
        assertNull(prefs.get(LocalTroll.SAVED_NAME))
    }

    @Test
    fun aNewDeviceKeyIsANewTroll() {
        val prefs = MemoryPrefs()
        val old = troll(prefs, "key-1")
        old.standing()
        old.keep("someone", "a long enough phrase")
        val fresh = troll(prefs, "key-2").standing()
        assertFalse(fresh.saved)
        assertNotNull(fresh.mask)
    }

    @Test
    fun aTrollHoldsNoPhoneNumberAndSavingSeatsNoOneAtTheRoundtable() {
        assertFalse(LocalTroll.MAY_HOLD_PHONE_NUMBER)
        assertFalse(LocalTroll.SAVE_GRANTS_ROUNDTABLE)
    }

    @Test
    fun theMasksAndReservedNamesMatchTheShippedCore() {
        val core = java.io.File("/mnt/STORAGE/claude-lanes/merged-proof1/core/src/accounts/troll.rs")
        if (!core.isFile) return // the coordinator's tree is not on every machine
        val text = core.readText()
        LocalTroll.MASKS.forEach { assertTrue(it, text.contains("\"$it\"")) }
        LocalTroll.RESERVED_NAMES.forEach { assertTrue(it, text.contains("\"$it\"")) }
    }
}
