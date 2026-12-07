package com.macksie.app.ui

import com.macksie.app.ui.theme.RoomKit
import com.macksie.app.ui.theme.RoomMotion
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/**
 * Round 2 (2026-12-07): the room interiors, pinned. The motion
 * rule is a plain function so it is tested as one; the adoption is
 * pinned at the source the way DesignPassContractTest pins faces
 * (Android cannot be render-checked on the build machine, so the
 * checks are structural).
 */
class RoomKitTest {

    private fun uiRoot(): File {
        var dir: File? = File(System.getProperty("user.dir"))
        repeat(5) {
            val candidate = File(dir, "src/main/java/com/macksie/app/ui")
            if (candidate.isDirectory) return candidate
            dir = dir?.parentFile
        }
        error("the ui source tree was not found from ${System.getProperty("user.dir")}")
    }

    private fun read(relative: String): String = File(uiRoot(), relative).readText()

    // ---- motion ----------------------------------------------------------

    @Test
    fun aZeroAnimatorScaleIsReducedMotion() {
        assertTrue(RoomMotion.reducedFromScale(0f))
        assertFalse(RoomMotion.reducedFromScale(1f))
        assertFalse(RoomMotion.reducedFromScale(0.5f))
    }

    @Test
    fun reducedMotionAnimatesForNoTimeAtAll() {
        assertEquals(0, RoomMotion.durationMs(160, reduced = true))
        assertEquals(160, RoomMotion.durationMs(160, reduced = false))
    }

    @Test
    fun xuHoldsStillWhenMotionIsReducedAndBobsWithinItsLiftOtherwise() {
        assertEquals(0f, RoomMotion.restLiftDp(1f, reduced = true), 0f)
        assertEquals(0f, RoomMotion.restLiftDp(0f, reduced = false), 0f)
        assertEquals(RoomMotion.REST_LIFT_DP, RoomMotion.restLiftDp(1f, reduced = false), 0f)
        // never beyond the lift, whatever the clock hands it
        assertEquals(RoomMotion.REST_LIFT_DP, RoomMotion.restLiftDp(7f, reduced = false), 0f)
        assertEquals(0f, RoomMotion.restLiftDp(-3f, reduced = false), 0f)
    }

    // ---- the kit stays on the scale and the system -----------------------

    @Test
    fun theTileRadiusAndXuSizesStayOnTheScale() {
        assertEquals(12, RoomKit.TILE_RADIUS_DP)
        assertEquals(56, RoomKit.EMPTY_XU_DP)
        assertTrue(RoomKit.EMPTY_XU_COMPACT_DP < RoomKit.EMPTY_XU_DP)
    }

    @Test
    fun theKitPaintsXuWithTheOneXuPainterAndAsksAboutMotion() {
        val kit = read("theme/RoomKit.kt")
        assertTrue(kit.contains("drawCentreXu("))
        assertTrue(kit.contains("rememberReducedMotion()"))
        assertTrue(kit.contains("restLiftDp(bob, reduced)"))
        // tokens only: no raw colours in the kit (brass lives in Xu's painter)
        assertFalse(Regex("Color\\(0x[0-9A-Fa-f]{8}\\)").containsMatchIn(kit))
        // spacing from the one scale
        assertTrue(kit.contains("Space.s5"))
    }

    // ---- the rooms wear it ----------------------------------------------

    private val roomsThatNowUseTheEmptyState = listOf(
        "ivy/IvyFeedScreen.kt",
        "harp/HarpScreen.kt",
        "openworld/HeraldRoom.kt",
        "openworld/PodcastRoom.kt",
        "library/FilesScreen.kt",
        "library/MusicScreen.kt",
        "library/PhotosScreen.kt",
        "library/PlazaWallPanel.kt",
        "rooms/RoomsScreen.kt",
        "play/PlayScreen.kt",
        "notifications/NotificationsScreen.kt",
    )

    @Test
    fun everyRoomStandsItsEmptyWordsInTheDesignedEmptyState() {
        for (room in roomsThatNowUseTheEmptyState) {
            assertTrue("$room should use MacksieEmptyState", read(room).contains("MacksieEmptyState("))
        }
    }

    @Test
    fun theRoomsOwnSentencesAreUnchanged() {
        assertTrue(read("ivy/IvyFeedScreen.kt").contains("Nothing climbs the Ivy yet. Add the first clip."))
        assertTrue(read("ivy/IvyFeedScreen.kt").contains("No words yet. Speak the first one."))
        assertTrue(read("library/FilesScreen.kt").contains("This folder stands empty."))
        assertTrue(read("play/PlayScreen.kt").contains("No shelves stand on this desk yet."))
        assertTrue(read("openworld/HeraldRoom.kt").contains("Your shelf stands empty."))
        assertTrue(read("harp/HarpScreen.kt").contains("No tracks stand in this Core's Harp yet."))
    }

    @Test
    fun thePlayShelfTileIsTheRoomTile() {
        val play = read("play/PlayScreen.kt")
        assertTrue(play.contains("Modifier.macksieTile()"))
        assertTrue(play.contains("RoomKit.TILE_RADIUS_DP"))
    }

    // ---- ROUND 3: the crafted tile across every room screen --------------

    @Test
    fun theKitOffersOneRoomPanelAndOneRoomRowBuiltOnTheTile() {
        val kit = read("theme/RoomKit.kt")
        assertTrue(kit.contains("fun RoomPanel("))
        assertTrue(kit.contains("fun RoomRow("))
        // both are the room tile (.macksieTile) on the 4/8/12/16 scale
        assertEquals(2, Regex("\\.macksieTile\\(selected\\)").findAll(kit.substringAfter("fun RoomPanel(")).count())
        assertTrue(kit.contains(".padding(Space.s4)"))
        assertTrue(kit.contains("horizontal = Space.s4, vertical = Space.s3"))
    }

    private val roomScreensOnTheTile = mapOf(
        "ivy/IvyFeedScreen.kt" to listOf("RoomRow {", "RoomPanel {"),
        "harp/HarpScreen.kt" to listOf("RoomPanel(selected = selected?.id == feed.id)", "RoomRow {", "RoomPanel {"),
        "openworld/HeraldRoom.kt" to listOf("RoomRow {"),
        "openworld/PodcastRoom.kt" to listOf("RoomPanel("),
        "library/FilesScreen.kt" to listOf("RoomPanel("),
        "library/MusicScreen.kt" to listOf("RoomPanel("),
        "library/PhotosScreen.kt" to listOf("RoomPanel("),
        "library/PlazaWallPanel.kt" to listOf("RoomPanel("),
        "rooms/RoomsScreen.kt" to listOf("RoomPanel(", "RoomRow(selected = message.pinned)"),
        "notifications/NotificationsScreen.kt" to listOf("RoomRow(selected = !item.read)"),
    )

    @Test
    fun everyRoomScreenWearsTheCraftedTile() {
        for ((room, marks) in roomScreensOnTheTile) {
            val text = read(room)
            for (mark in marks) assertTrue("$room should use $mark", text.contains(mark))
        }
    }

    @Test
    fun theRoomsNoLongerUseTheOldTenDpTabletPanel() {
        for (room in listOf("library/FilesScreen.kt", "library/MusicScreen.kt", "library/PhotosScreen.kt",
            "library/PlazaWallPanel.kt", "rooms/RoomsScreen.kt")) {
            assertFalse("$room still uses TabletPanel", read(room).contains("TabletPanel"))
        }
    }

    @Test
    fun theIvyCommentSheetWearsTheRoomRadiusAndNoHandSetPadding() {
        val ivy = read("ivy/IvyFeedScreen.kt")
        assertTrue(ivy.contains("topStart = RoomKit.TILE_RADIUS_DP.dp"))
        assertFalse(ivy.contains("padding(vertical = 6.dp)"))
    }

    @Test
    fun theWordsOfTheRoundThreeRoomsAreUnchanged() {
        assertTrue(read("notifications/NotificationsScreen.kt").contains("NotificationsWords.EMPTY"))
        assertTrue(read("rooms/RoomsScreen.kt").contains("Nothing has been said yet. The first line is yours, once you stand here."))
        assertTrue(read("openworld/PodcastRoom.kt").contains("No voices shelved yet."))
        assertTrue(read("harp/HarpScreen.kt").contains("No episodes stand in this show yet. Add the first one below."))
    }
}
