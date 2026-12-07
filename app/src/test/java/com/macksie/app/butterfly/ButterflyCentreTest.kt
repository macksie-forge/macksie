package com.macksie.app.butterfly

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.unit.IntSize
import com.macksie.app.ui.butterfly.ButterflyAnchorSpec
import com.macksie.app.ui.butterfly.ButterflyCentreSpec
import com.macksie.app.ui.butterfly.ButterflyLayout
import com.macksie.app.ui.butterfly.hitCell
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.math.sqrt

/**
 * Xu at the grid's centre (the owed parity piece, 2026-12-02):
 * the centre stays space 33 — THE CENTRE, Heaven and Hell — with
 * its tap landing exactly as before, and Xu rests inside its ring
 * drawn from the one anchor spec, small, his whole art inside the
 * ring and clear above the centre's number. The painter reads
 * these objects and nothing else invents its own Xu.
 */
class ButterflyCentreTest {

    @Test
    fun theCentreIsSpace33Of33() {
        assertEquals(33, ButterflyLayout.CENTRE)
        assertEquals(33, ButterflyLayout.CELL_COUNT)
    }

    @Test
    fun tapsAtTheCentreRouteToSpace33() {
        val size = IntSize(1000, 1600)
        val s = Size(1000f, 1600f)
        val centre = ButterflyLayout.centreCentre(s)
        // Dead centre, and anywhere inside the tap ring (the hit
        // math's 1.15 radii), the tap is space 33's — the same
        // verdict the grid has always given.
        assertEquals(33, hitCell(centre, size))
        val r = ButterflyLayout.centreRadius(s)
        assertEquals(33, hitCell(centre + Offset(r * 1.1f, 0f), size))
        assertEquals(33, hitCell(centre + Offset(0f, -r * 1.1f), size))
        // The wings still answer their own numbers: the centre's
        // redraw moved no cell.
        assertEquals(1, hitCell(ButterflyLayout.cellCentre(1, s)!!, size))
        assertEquals(22, hitCell(ButterflyLayout.cellCentre(22, s)!!, size))
        assertEquals(32, hitCell(ButterflyLayout.cellCentre(32, s)!!, size))
    }

    @Test
    fun xuAtTheCentreSharesTheAnchorFace() {
        // The centre painter draws Xu from ButterflyAnchorSpec —
        // the same object the chrome anchor draws — so the face
        // pinned here is the face both surfaces wear. No second
        // set of face constants exists for the centre to drift to.
        assertEquals(0xFF1D2521, ButterflyAnchorSpec.BODY_COLOR)
        assertEquals(0xFFFFFFFF, ButterflyAnchorSpec.EYE_COLOR)
        assertEquals(0xFF9A7B24, ButterflyAnchorSpec.CHEEK_COLOR)
        assertEquals(0xFF9A7B24, ButterflyAnchorSpec.ANTENNA_TIP_COLOR)
        assertEquals(50f to 55f, ButterflyAnchorSpec.BODY_CENTRE)
        assertEquals(listOf(45.5f to 49f, 54.5f to 49f), ButterflyAnchorSpec.EYE_CENTRES)
        assertEquals(listOf(41.8f to 54.5f, 58.2f to 54.5f), ButterflyAnchorSpec.CHEEK_CENTRES)
        assertEquals(45.5f to 57f, ButterflyAnchorSpec.SMILE_START)
        assertEquals(50f to 61.5f, ButterflyAnchorSpec.SMILE_CONTROL)
        assertEquals(54.5f to 57f, ButterflyAnchorSpec.SMILE_END)
        assertEquals(listOf(30f to 16f, 70f to 16f), ButterflyAnchorSpec.ANTENNA_TIPS)
        // And his wings at the centre wear the anchor's own stops.
        assertEquals(
            listOf(0xFF9A7B24, 0xFF9A7B24, 0xFF9A7B24, 0xFF9A7B24),
            ButterflyAnchorSpec.WING_STOPS.map { it.second },
        )
    }

    @Test
    fun xuRestsAtTheDesktopAnchorPointSmallInsideTheRing() {
        // The desktop rests the symbol by its (50, 54) point; the
        // phone rests him by the same point, on the centre point.
        assertEquals(50f to 54f, ButterflyCentreSpec.XU_REST_AT)
        assertEquals(1.2f, ButterflyCentreSpec.XU_WIDTH_PER_RADIUS)
        val centre = Offset(500f, 800f)
        val radius = 100f
        assertEquals(
            centre,
            ButterflyCentreSpec.xuPoint(centre, radius, ButterflyCentreSpec.XU_REST_AT),
        )
        // He spans 1.2 radii — 60% of the centre's diameter.
        assertEquals(120f, ButterflyCentreSpec.xuScale(radius) * 100f, 0.001f)
        // His whole art stands inside the ring: the farthest
        // points of the symbol (antenna tips, wing edges, body
        // bottom) all land within the centre radius.
        val extremes = listOf(
            30f to 16f, 70f to 16f, // antenna tips
            8f to 36f, 92f to 36f, // wing outer edges
            50f to 75f, // body bottom
            19f to 74f, 81f to 74f, // lower wing bottoms
        )
        extremes.forEach { point ->
            val landed = ButterflyCentreSpec.xuPoint(centre, radius, point)
            val d = sqrt(
                (landed.x - centre.x) * (landed.x - centre.x) +
                    (landed.y - centre.y) * (landed.y - centre.y),
            )
            assertTrue("symbol point $point lands at $d of $radius", d < radius)
        }
        // And he stands clear above the centre's number, which
        // the sigil draws small at +0.71 radii: his lowest art
        // (the body's bottom, symbol y 75) ends well above it.
        val bodyBottom = ButterflyCentreSpec.xuPoint(centre, radius, 50f to 75f)
        assertTrue(bodyBottom.y < centre.y + radius * 0.5f)
    }

    @Test
    fun xuCentreWingsAreTheSymbolsOwnEllipses() {
        // The canonical #xu-symbol's four wing ellipses, number
        // for number — the centre's inner field is his own wings,
        // not an invented field.
        assertEquals(
            listOf(
                ButterflyCentreSpec.WingEllipse(29f, 36f, 21f, 13f, -28f),
                ButterflyCentreSpec.WingEllipse(71f, 36f, 21f, 13f, 28f),
                ButterflyCentreSpec.WingEllipse(33f, 65f, 14f, 9f, 24f),
                ButterflyCentreSpec.WingEllipse(67f, 65f, 14f, 9f, -24f),
            ),
            ButterflyCentreSpec.WING_ELLIPSES,
        )
    }
}
