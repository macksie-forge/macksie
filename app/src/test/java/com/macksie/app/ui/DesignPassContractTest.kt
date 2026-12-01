package com.macksie.app.ui

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/**
 * The design pass, pinned at the source (2026-11-30): the app
 * faces wear the same pass the website took — the deep-space
 * field, the room's name + one plain sentence, signs with their
 * words, hairline rows instead of bordered boxes, marks as
 * glyph + word + tally pips. These pins read the shipped sources
 * the way the entrance's suites read its pages: if a face falls
 * back into a box or a bare sign, this test says so.
 */
class DesignPassContractTest {

    private fun uiRoot(): File {
        var dir: File? = File(System.getProperty("user.dir"))
        repeat(5) {
            val candidate = File(dir, "src/main/java/com/macksie/app/ui")
            if (candidate.isDirectory) return candidate
            dir = dir?.parentFile
        }
        error("the ui source tree was not found from ${System.getProperty("user.dir")}")
    }

    private fun read(relative: String): String =
        File(uiRoot(), relative).readText()

    @Test
    fun theHairlineStandsInTheTheme() {
        val theme = read("theme/Theme.kt")
        assertTrue(theme.contains("fun Hairline("))
    }

    @Test
    fun theTableCasesStandOnHairlinesNotPanels() {
        val table = read("table/RoundTableScreen.kt")
        assertFalse(table.contains("TabletPanel"))
        assertTrue(table.contains("Hairline()"))
    }

    @Test
    fun theMeetingDoorsStandOnHairlinesNotBorderedSurfaces() {
        val meetings = read("meetings/MeetingsScreens.kt")
        assertFalse(meetings.contains("BorderStroke(1.dp, VioletPale.copy(alpha = 0.25f))"))
        assertTrue(meetings.contains("Hairline()"))
    }

    @Test
    fun noBareArrowBacksRemain() {
        val bare = uiRoot().walkTopDown()
            .filter { it.isFile && it.extension == "kt" }
            .filter { it.readText().contains("Text(\"←\")") }
            .map { it.name }
            .toList()
        assertTrue("bare sign-only backs remain in: $bare", bare.isEmpty())
    }

    @Test
    fun thePublicRoomsCarryNameSentenceAndWordedMarks() {
        val rooms = read("openworld/PublicRoomsScreen.kt")
        assertTrue(rooms.contains("room.note"))
        assertTrue(rooms.contains("⚑ Report"))
        assertTrue(rooms.contains("\"Blade\""))
        assertTrue(rooms.contains("‹ THE BUTTERFLY"))
    }

    @Test
    fun thePanelDoorsCarryTheirWords() {
        val home = read("butterfly/ButterflyHomeScreen.kt")
        assertTrue(home.contains("◎ THE HERALD"))
        assertTrue(home.contains("♫ THE HARP"))
        assertTrue(home.contains("⤒ THE SHOPS"))
        assertTrue(home.contains("Hairline()"))
    }

    @Test
    fun thePodcastRoomNoLongerClaimsItsPlayerIsUnbuilt() {
        val podcast = read("openworld/PodcastRoom.kt")
        assertFalse(podcast.contains("still being built"))
        assertTrue(podcast.contains("plays here, where it stands"))
    }

    @Test
    fun theSoapboxMarksCarryWordsAndPips() {
        val herald = read("openworld/HeraldRoom.kt")
        assertTrue(herald.contains("\"Blade\""))
        assertTrue(herald.contains("●"))
        assertFalse(herald.contains("\"\$sign \$count\""))
    }
}
