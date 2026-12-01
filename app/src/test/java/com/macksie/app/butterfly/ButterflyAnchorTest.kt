package com.macksie.app.butterfly

import com.macksie.app.ui.butterfly.ButterflyAnchorSpec
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The always-there butterfly's standing facts (STEP 2, founder
 * feedback 2026-12-01): the canonical Midnight Garden stops, the
 * spoken label, and the small structural size. The composable that
 * draws it reads these and nothing else invents its own.
 */
class ButterflyAnchorTest {

    @Test
    fun wingStopsAreTheCanonicalGardenGradient() {
        assertEquals(
            listOf(0f, 0.45f, 0.8f, 1f),
            ButterflyAnchorSpec.WING_STOPS.map { it.first },
        )
        assertEquals(
            listOf(0xFF8FD0FF, 0xFFB79CFF, 0xFFF2A7C3, 0xFFFFC98A),
            ButterflyAnchorSpec.WING_STOPS.map { it.second },
        )
    }

    @Test
    fun theAnchorSpeaksItsNameAndStaysSmall() {
        assertTrue(ButterflyAnchorSpec.LABEL.contains("butterfly"))
        assertTrue(ButterflyAnchorSpec.LABEL.contains("home"))
        assertEquals(40, ButterflyAnchorSpec.SIZE_DP)
    }
}
