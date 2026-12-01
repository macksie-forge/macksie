package com.macksie.app.ui.butterfly

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.macksie.app.ui.theme.WingGradient

/**
 * The butterfly, always there (STEP 2, founder feedback 2026-12-01:
 * "i also want xu to always be there the butterfly!").
 *
 * The persistent butterfly IS the member's identity, settings, and
 * page — so one small canonical mark stands in the app chrome on
 * every road (porch, gate, and grid alike), and touching it folds
 * every open room back to the butterfly itself, the same road a
 * HOME press takes (the home pulse). One butterfly, wearing the
 * Midnight Garden wing gradient (sky → iris → rose → peach, the
 * theme's WingGradient token) — butterfly-forward, never a swarm.
 * It is small and structural on purpose: no screen was redesigned
 * to make room for it.
 */
object ButterflyAnchorSpec {
    /** The words a screen reader speaks for the anchor. */
    const val LABEL = "Your butterfly — home"

    /** The canonical wing gradient stops (fraction → colour), the
     *  same stops Theme.kt's WingGradient brush carries. */
    val WING_STOPS: List<Pair<Float, Long>> = listOf(
        0f to 0xFF8FD0FF,
        0.45f to 0xFFB79CFF,
        0.8f to 0xFFF2A7C3,
        1f to 0xFFFFC98A,
    )

    /** The anchor's standing size, in dp. */
    const val SIZE_DP = 40
}

@Composable
fun ButterflyAnchor(onClick: () -> Unit, modifier: Modifier = Modifier) {
    Canvas(
        modifier = modifier
            .size(ButterflyAnchorSpec.SIZE_DP.dp)
            .clickable(onClick = onClick)
            .semantics { contentDescription = ButterflyAnchorSpec.LABEL },
    ) {
        // The canonical mark's own geometry (the same four wing
        // paths as the desktop Crown's butterfly, viewBox 100).
        fun wing(flip: Boolean, points: List<Offset>): Path {
            val path = Path()
            points.forEachIndexed { i, p ->
                val x = (if (flip) 100f - p.x else p.x) / 100f * size.width
                val y = p.y / 100f * size.height
                if (i == 0) path.moveTo(x, y) else path.lineTo(x, y)
            }
            path.close()
            return path
        }
        val upper = listOf(Offset(47f, 42f), Offset(33f, 16f), Offset(10f, 10f), Offset(6f, 26f), Offset(20f, 40f), Offset(47f, 50f))
        val lower = listOf(Offset(47f, 56f), Offset(29f, 54f), Offset(12f, 60f), Offset(14f, 72f), Offset(36f, 72f), Offset(47f, 68f))
        drawPath(wing(false, upper), brush = WingGradient)
        drawPath(wing(false, lower), brush = WingGradient)
        drawPath(wing(true, upper), brush = WingGradient)
        drawPath(wing(true, lower), brush = WingGradient)
        drawOval(
            color = androidx.compose.ui.graphics.Color(0xFF4A3F75),
            topLeft = Offset(0.466f * size.width, 0.37f * size.height),
            size = androidx.compose.ui.geometry.Size(0.068f * size.width, 0.34f * size.height),
        )
    }
}
