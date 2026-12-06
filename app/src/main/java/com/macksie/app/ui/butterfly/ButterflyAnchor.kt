package com.macksie.app.ui.butterfly

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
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
 *
 * The anchor is Xu himself (desktop founder-fix, 2026-12-01):
 * the canonical Xu of the desktop shell's #xu-symbol, matched
 * feature for feature — wing-gradient wings, deep-iris body,
 * cream eyes, a smile arc, rose cheeks, and antennae tipped in
 * iris. One Xu, standing in the chrome; he carries the home
 * road and blocks nothing.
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

    // ---- Xu's face (the desktop founder-fix, 2026-12-01) ----
    // The canonical Xu is one SVG symbol (#xu-symbol in the
    // desktop shell): rounded wing-gradient wings, two eyes, a
    // smile, two cheeks, iris-tipped antennae, on a deep-iris
    // body. The geometry below is that symbol's own, in its
    // viewBox-100 units; the composable scales it to the anchor.

    /** Xu's body and antenna colour: the symbol's deep iris. */
    const val BODY_COLOR: Long = 0xFF4A3F75

    /** The cream of Xu's eyes and smile. */
    const val EYE_COLOR: Long = 0xFFFFF6E5

    /** The rose of Xu's cheeks (the wing gradient's rose stop). */
    const val CHEEK_COLOR: Long = 0xFFF2A7C3

    /** The iris of the antenna tips (the gradient's iris stop). */
    const val ANTENNA_TIP_COLOR: Long = 0xFFB79CFF

    /** The cheeks stand at the symbol's own softness. */
    const val CHEEK_ALPHA = 0.85f

    /** Xu's body: an ellipse centred (50, 55), radii (10.5, 20). */
    val BODY_CENTRE: Pair<Float, Float> = 50f to 55f
    const val BODY_RX = 10.5f
    const val BODY_RY = 20f

    /** Xu's eyes: two cream circles at (46, 49) and (54, 49). */
    val EYE_CENTRES: List<Pair<Float, Float>> = listOf(46f to 49f, 54f to 49f)
    const val EYE_RADIUS = 2.1f

    /** Xu's cheeks: two rose circles at (41.8, 53.5), (58.2, 53.5). */
    val CHEEK_CENTRES: List<Pair<Float, Float>> = listOf(41.8f to 53.5f, 58.2f to 53.5f)
    const val CHEEK_RADIUS = 1.9f

    /** Xu's smile: the arc (45.5, 56) Q(50, 60) (54.5, 56). */
    val SMILE_START: Pair<Float, Float> = 45.5f to 56f
    val SMILE_CONTROL: Pair<Float, Float> = 50f to 60f
    val SMILE_END: Pair<Float, Float> = 54.5f to 56f
    const val SMILE_STROKE = 1.8f

    /** Xu's antennae: (44, 37) Q(38, 22) (30, 16) and mirrored. */
    val ANTENNA_STARTS: List<Pair<Float, Float>> = listOf(44f to 37f, 56f to 37f)
    val ANTENNA_CONTROLS: List<Pair<Float, Float>> = listOf(38f to 22f, 62f to 22f)
    val ANTENNA_TIPS: List<Pair<Float, Float>> = listOf(30f to 16f, 70f to 16f)
    const val ANTENNA_STROKE = 2.4f
    const val ANTENNA_TIP_RADIUS = 3f
}

@Composable
fun ButterflyAnchor(onClick: () -> Unit, modifier: Modifier = Modifier) {
    val wingBrush = WingGradient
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
        drawPath(wing(false, upper), brush = wingBrush)
        drawPath(wing(false, lower), brush = wingBrush)
        drawPath(wing(true, upper), brush = wingBrush)
        drawPath(wing(true, lower), brush = wingBrush)

        // Xu's face, in the canonical symbol's viewBox-100 units,
        // scaled to the anchor (ButterflyAnchorSpec pins every
        // number; the desktop #xu-symbol is the source).
        val sx = size.width / 100f
        val sy = size.height / 100f
        fun pt(p: Pair<Float, Float>) = Offset(p.first * sx, p.second * sy)
        val bodyColor = Color(ButterflyAnchorSpec.BODY_COLOR)

        // The antennae: two strokes curving up from the head,
        // each ending in one iris tip.
        ButterflyAnchorSpec.ANTENNA_STARTS.indices.forEach { i ->
            val antenna = Path()
            antenna.moveTo(pt(ButterflyAnchorSpec.ANTENNA_STARTS[i]).x, pt(ButterflyAnchorSpec.ANTENNA_STARTS[i]).y)
            antenna.quadraticTo(
                pt(ButterflyAnchorSpec.ANTENNA_CONTROLS[i]).x, pt(ButterflyAnchorSpec.ANTENNA_CONTROLS[i]).y,
                pt(ButterflyAnchorSpec.ANTENNA_TIPS[i]).x, pt(ButterflyAnchorSpec.ANTENNA_TIPS[i]).y,
            )
            drawPath(
                antenna,
                color = bodyColor,
                style = Stroke(width = ButterflyAnchorSpec.ANTENNA_STROKE * sx, cap = StrokeCap.Round),
            )
            drawCircle(
                color = Color(ButterflyAnchorSpec.ANTENNA_TIP_COLOR),
                radius = ButterflyAnchorSpec.ANTENNA_TIP_RADIUS * sx,
                center = pt(ButterflyAnchorSpec.ANTENNA_TIPS[i]),
            )
        }

        // The body: the symbol's deep-iris ellipse.
        drawOval(
            color = bodyColor,
            topLeft = Offset(
                (ButterflyAnchorSpec.BODY_CENTRE.first - ButterflyAnchorSpec.BODY_RX) * sx,
                (ButterflyAnchorSpec.BODY_CENTRE.second - ButterflyAnchorSpec.BODY_RY) * sy,
            ),
            size = androidx.compose.ui.geometry.Size(
                2f * ButterflyAnchorSpec.BODY_RX * sx,
                2f * ButterflyAnchorSpec.BODY_RY * sy,
            ),
        )

        // The face on the body: cream eyes, rose cheeks, the smile.
        ButterflyAnchorSpec.EYE_CENTRES.forEach { eye ->
            drawCircle(
                color = Color(ButterflyAnchorSpec.EYE_COLOR),
                radius = ButterflyAnchorSpec.EYE_RADIUS * sx,
                center = pt(eye),
            )
        }
        ButterflyAnchorSpec.CHEEK_CENTRES.forEach { cheek ->
            drawCircle(
                color = Color(ButterflyAnchorSpec.CHEEK_COLOR).copy(alpha = ButterflyAnchorSpec.CHEEK_ALPHA),
                radius = ButterflyAnchorSpec.CHEEK_RADIUS * sx,
                center = pt(cheek),
            )
        }
        val smile = Path()
        smile.moveTo(pt(ButterflyAnchorSpec.SMILE_START).x, pt(ButterflyAnchorSpec.SMILE_START).y)
        smile.quadraticTo(
            pt(ButterflyAnchorSpec.SMILE_CONTROL).x, pt(ButterflyAnchorSpec.SMILE_CONTROL).y,
            pt(ButterflyAnchorSpec.SMILE_END).x, pt(ButterflyAnchorSpec.SMILE_END).y,
        )
        drawPath(
            smile,
            color = Color(ButterflyAnchorSpec.EYE_COLOR),
            style = Stroke(width = ButterflyAnchorSpec.SMILE_STROKE * sx, cap = StrokeCap.Round),
        )
    }
}
