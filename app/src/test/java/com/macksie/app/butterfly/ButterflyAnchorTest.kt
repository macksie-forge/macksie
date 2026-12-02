package com.macksie.app.butterfly

import com.macksie.app.ui.butterfly.ButterflyAnchorSpec
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The always-there butterfly's standing facts (STEP 2, founder
 * feedback 2026-12-01): the canonical Midnight Garden stops, the
 * spoken label, and the small structural size — and, since the
 * desktop founder-fix, the canonical geometry of Xu's face,
 * matched to the desktop shell's #xu-symbol. The composable that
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

    @Test
    fun xuWearsHisCanonicalFace() {
        // The desktop shell's #xu-symbol, number for number:
        // deep-iris body, cream eyes, rose cheeks, iris tips.
        assertEquals(0xFF4A3F75, ButterflyAnchorSpec.BODY_COLOR)
        assertEquals(0xFFFFF6E5, ButterflyAnchorSpec.EYE_COLOR)
        assertEquals(0xFFF2A7C3, ButterflyAnchorSpec.CHEEK_COLOR)
        assertEquals(0xFFB79CFF, ButterflyAnchorSpec.ANTENNA_TIP_COLOR)
        assertEquals(50f to 55f, ButterflyAnchorSpec.BODY_CENTRE)
        assertEquals(10.5f, ButterflyAnchorSpec.BODY_RX)
        assertEquals(20f, ButterflyAnchorSpec.BODY_RY)
        assertEquals(listOf(46f to 49f, 54f to 49f), ButterflyAnchorSpec.EYE_CENTRES)
        assertEquals(2.1f, ButterflyAnchorSpec.EYE_RADIUS)
        assertEquals(listOf(41.8f to 53.5f, 58.2f to 53.5f), ButterflyAnchorSpec.CHEEK_CENTRES)
        assertEquals(1.9f, ButterflyAnchorSpec.CHEEK_RADIUS)
        assertEquals(0.85f, ButterflyAnchorSpec.CHEEK_ALPHA)
        assertEquals(45.5f to 56f, ButterflyAnchorSpec.SMILE_START)
        assertEquals(50f to 60f, ButterflyAnchorSpec.SMILE_CONTROL)
        assertEquals(54.5f to 56f, ButterflyAnchorSpec.SMILE_END)
        assertEquals(1.8f, ButterflyAnchorSpec.SMILE_STROKE)
        assertEquals(listOf(30f to 16f, 70f to 16f), ButterflyAnchorSpec.ANTENNA_TIPS)
        assertEquals(3f, ButterflyAnchorSpec.ANTENNA_TIP_RADIUS)
        assertEquals(2.4f, ButterflyAnchorSpec.ANTENNA_STROKE)
    }

    @Test
    fun xuStaysOneAnchorWithHisNameLabelUntouched() {
        // Xu's anchor label is his name label, NOT the grid
        // heading (desktop ruling, f9765c4): it stays whole.
        assertEquals("Your butterfly — home", ButterflyAnchorSpec.LABEL)
    }
}
