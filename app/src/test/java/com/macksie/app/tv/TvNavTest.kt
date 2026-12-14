package com.macksie.app.tv

import com.macksie.app.tv.TvNav.Key
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class TvNavTest {
    // Home grid: 6 tiles, 3 columns.
    private val n = 6
    private val c = 3

    @Test fun rightAndLeftMoveOneAndStopAtEdges() {
        assertEquals(1, TvNav.move(0, Key.RIGHT, n, c))
        assertEquals(2, TvNav.move(1, Key.RIGHT, n, c))
        assertEquals(2, TvNav.move(2, Key.RIGHT, n, c)) // right edge: no wrap
        assertEquals(0, TvNav.move(0, Key.LEFT, n, c))  // left edge: no wrap
        assertEquals(3, TvNav.move(4, Key.LEFT, n, c))
    }

    @Test fun upAndDownMoveByRow() {
        assertEquals(3, TvNav.move(0, Key.DOWN, n, c))
        assertEquals(0, TvNav.move(3, Key.UP, n, c))
        assertEquals(1, TvNav.move(1, Key.UP, n, c))   // top row stays
        assertEquals(5, TvNav.move(5, Key.DOWN, n, c)) // bottom row stays
    }

    @Test fun shortLastRowClampsAndNeverLosesFocus() {
        // 5 cells, 3 wide: last row has cells 3,4. Down from 2 lands on 4.
        assertEquals(4, TvNav.move(2, Key.DOWN, 5, 3))
        assertEquals(4, TvNav.move(4, Key.RIGHT, 5, 3))
        // every key from every cell lands on a real cell: no focus trap, no void
        for (count in 1..14) for (cols in 1..5) for (i in 0 until count) for (k in Key.values()) {
            val to = TvNav.move(i, k, count, cols)
            assertTrue("count=$count cols=$cols i=$i $k -> $to", to in 0 until count)
        }
    }

    @Test fun everyCellIsReachableFromTheFirst() {
        for (count in 1..14) for (cols in 1..5) {
            val seen = mutableSetOf(0)
            val queue = ArrayDeque(listOf(0))
            while (queue.isNotEmpty()) {
                val i = queue.removeFirst()
                for (k in Key.values()) {
                    val to = TvNav.move(i, k, count, cols)
                    if (seen.add(to)) queue += to
                }
            }
            assertEquals("count=$count cols=$cols", count, seen.size)
        }
    }

    @Test fun backAlwaysLeadsHomeAndHomeLeaves() {
        for (room in TvRoom.values()) {
            if (room == TvRoom.HOME) assertNull(TvNav.back(room)) else assertEquals(TvRoom.HOME, TvNav.back(room))
        }
    }

    @Test fun memberRoomsKnockForSignInWhenNobodyIsIn() {
        for (room in TvRoom.values()) {
            if (room.needsMember) {
                assertEquals(TvRoom.SIGN_IN, TvNav.resolve(room, signedIn = false))
                assertEquals(room, TvNav.resolve(room, signedIn = true))
            } else {
                assertEquals(room, TvNav.resolve(room, signedIn = false))
            }
        }
    }

    @Test fun aerialAndUsbAndKeepNeedNoLogin() {
        // The TV opens as a working troll: these stay open to one.
        assertFalse(TvRoom.AERIAL.needsMember)
        assertFalse(TvRoom.USB.needsMember)
        assertFalse(TvRoom.KEEP.needsMember)
    }

    @Test fun homeTilesAreTheSixJobsInOrderAndAllHaveAJob() {
        assertEquals(
            listOf(TvRoom.AERIAL, TvRoom.PHOTOS, TvRoom.FILES, TvRoom.IVY, TvRoom.HARP, TvRoom.USB),
            TvNav.homeTiles,
        )
        for (t in TvNav.homeTiles) assertTrue(t.job().isNotBlank())
    }

    @Test fun roomNamesAreCanonicalWithNoThePrefix() {
        for (r in TvRoom.values()) assertFalse(r.title, r.title.startsWith("The "))
    }

    @Test fun pagingStaysInRange() {
        assertEquals(8, TvNav.page(0, 100, 8, down = true))
        assertEquals(0, TvNav.page(3, 100, 8, down = false))
        assertEquals(99, TvNav.page(97, 100, 8, down = true))
        assertEquals(0, TvNav.page(0, 0, 8, down = true))
    }

    @Test fun usbWordsAreHonest() {
        assertEquals("No USB drive is plugged into this TV.", UsbProbe.words(UsbReading(emptyList(), true)))
        assertTrue(UsbProbe.words(UsbReading(listOf("Flash"), false)).contains("cannot browse"))
        assertTrue(UsbProbe.words(UsbReading(listOf("Flash"), true)).contains("does not copy or upload"))
    }

    @Test fun tvFetchCap() {
        assertTrue(fitsTvFetch(1))
        assertFalse(fitsTvFetch(0))
        assertFalse(fitsTvFetch(TV_FETCH_CAP_BYTES + 1))
    }
}
