package com.macksie.app.data

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * AUTOMATIC BACKUPS (run 9, lane D): the jewel's schedule fields
 * parse from /me's backup object, and the centre's lines are the
 * plain "Last backup: …" / "Next backup: …" words.
 */
class BackupWordsTest {

    private val jewelJson = """
        {"held_by":"dame","holds_for":null,
         "last_run":{"snapshot_id":"s-1","complete":true,"files":12},
         "last_run_at":1796000000,"last_outcome":"complete",
         "next_run_at":1796086400,"bytes_copied_today":4096,
         "holder_copy_current":true}
    """.trimIndent()

    @Test
    fun jewelParsesTheScheduleStanding() {
        val jewel = parseBackupJewel(JSONObject(jewelJson))
        assertEquals("dame", jewel.heldBy)
        assertNull(jewel.holdsFor)
        assertEquals(true, jewel.lastRunComplete)
        assertEquals(12, jewel.lastRunFiles)
        assertEquals(1796000000L, jewel.lastRunAt)
        assertEquals(1796086400L, jewel.nextRunAt)
        assertEquals(4096L, jewel.bytesCopiedToday)
        assertEquals(true, jewel.holderCopyCurrent)
        assertEquals("complete", jewel.lastOutcome)
    }

    @Test
    fun jewelParsesAnEmptyStanding() {
        val jewel = parseBackupJewel(JSONObject("{}"))
        assertNull(jewel.lastRunAt)
        assertNull(jewel.nextRunAt)
        assertEquals(0L, jewel.bytesCopiedToday)
        assertNull(jewel.holderCopyCurrent)
        val none = parseBackupJewel(null)
        assertNull(none.lastRunAt)
    }

    @Test
    fun linesArePlainAndLabelled() {
        val jewel = parseBackupJewel(JSONObject(jewelJson))
        val last = BackupWords.lastBackupLine(jewel)
        val next = BackupWords.nextBackupLine(jewel)
        assertTrue(last, last.startsWith("Last backup: "))
        assertTrue(next, next.startsWith("Next backup: "))
    }

    @Test
    fun aMemberWhoNeverRanIsToldSoPlainly() {
        val jewel = parseBackupJewel(JSONObject("{}"))
        assertEquals("Last backup: never yet", BackupWords.lastBackupLine(jewel))
        assertTrue(BackupWords.nextBackupLine(jewel).startsWith("Next backup: soon"))
    }

    @Test
    fun aCapPausedRunSaysItResumesOnItsOwn() {
        val jewel = parseBackupJewel(
            JSONObject("""{"last_run_at":1796000000,"last_outcome":"progressing","next_run_at":1796086400}"""),
        )
        val last = BackupWords.lastBackupLine(jewel)
        assertTrue(last, last.contains("still copying"))
        assertTrue(last, last.contains("resumes on its own"))
    }
}
