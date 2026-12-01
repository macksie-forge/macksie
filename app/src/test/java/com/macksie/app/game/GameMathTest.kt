package com.macksie.app.game

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The Field's pure machinery (GPS-GAME.md): the geometry the
 * phone and the Core must agree on, the Bloom's cell + token
 * shapes, and the dwell stopwatch a stone asks for. The Core
 * carries the same haversine/bearing vectors in its own suite
 * (game.rs) so the two sides cannot drift silently.
 */
class GameMathTest {

    @Test
    fun haversineAndBearingMatchTheCore() {
        val d = GameMath.haversineM(30.7626, -86.5709, 30.7636, -86.5709)
        assertTrue("0.001° lat ≈ 111 m, got $d", d in 105.0..118.0)
        val north = GameMath.bearingDeg(30.7626, -86.5709, 30.7636, -86.5709)
        assertTrue("due north, got $north", north < 0.01 || north > 359.99)
        val east = GameMath.bearingDeg(30.7626, -86.5709, 30.7626, -86.5699)
        assertTrue("roughly east, got $east", east in 89.0..91.0)
    }

    @Test
    fun cellsFloorAndCentre() {
        val cell = GameMath.cellOf(30.7626, -86.5709)
        assertEquals(30762L, cell.first)
        assertEquals(-86571L, cell.second)
        val center = GameMath.cellCenter(cell)
        assertEquals(30.7625, center.first, 1e-9)
        assertEquals(-86.5705, center.second, 1e-9)
        // A place near the cell's far corner stays in its cell.
        assertEquals(cell, GameMath.cellOf(30.7629, -86.5701))
    }

    @Test
    fun bloomTokensAreStablePerPhoneAndCell() {
        val cell = 30762L to -86571L
        val a = GameMath.bloomToken("phone-secret-a", cell)
        assertEquals(a, GameMath.bloomToken("phone-secret-a", cell))
        assertEquals(64, a.length)
        assertTrue(a.all { it in '0'..'9' || it in 'a'..'f' })
        // Another phone, or another cell, is another token.
        assertFalse(a == GameMath.bloomToken("phone-secret-b", cell))
        assertFalse(a == GameMath.bloomToken("phone-secret-a", 30763L to -86571L))
    }

    @Test
    fun dwellNeedsThreeMinutesStanding() {
        val tracker = DwellTracker()
        val t0 = 1_000_000L
        tracker.feed(30.7626, -86.5709, t0)
        assertFalse(tracker.standing)
        tracker.feed(30.7627, -86.5709, t0 + 60_000L) // ~11 m: same stand
        assertFalse(tracker.standing)
        assertEquals(0.5f, tracker.progress(t0 + 90_000L), 0.01f)
        tracker.feed(30.7626, -86.5709, t0 + 181_000L)
        assertTrue(tracker.standing)
        assertEquals(181L, tracker.dwellSeconds(t0 + 181_000L))
    }

    @Test
    fun wanderingOffRestartsTheStand() {
        val tracker = DwellTracker()
        val t0 = 1_000_000L
        tracker.feed(30.7626, -86.5709, t0)
        tracker.feed(30.7626, -86.5709, t0 + 120_000L)
        // ~110 m away: a new anchor, a new stand.
        tracker.feed(30.7636, -86.5709, t0 + 130_000L)
        assertFalse(tracker.standing)
        assertEquals(0L, tracker.dwellSeconds(t0 + 130_000L))
        tracker.feed(30.7636, -86.5709, t0 + 130_000L + 180_000L)
        assertTrue(tracker.standing)
    }
}
