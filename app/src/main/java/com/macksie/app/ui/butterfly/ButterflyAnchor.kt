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
        0f to 0xFF9A7B24,
        0.45f to 0xFF9A7B24,
        0.8f to 0xFF9A7B24,
        1f to 0xFF9A7B24,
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
    const val BODY_COLOR: Long = 0xFF1D2521

    /** The cream of Xu's eyes and smile. */
    const val EYE_COLOR: Long = 0xFFFFFFFF

    /** The rose of Xu's cheeks (the wing gradient's rose stop). */
    const val CHEEK_COLOR: Long = 0xFF9A7B24

    /** The iris of the antenna tips (the gradient's iris stop). */
    const val ANTENNA_TIP_COLOR: Long = 0xFF9A7B24

    /** The cheeks stand at the symbol's own softness. */
    const val CHEEK_ALPHA = 0.85f

    /** Xu's body: an ellipse centred (50, 55), radii (10.5, 20). */
    val BODY_CENTRE: Pair<Float, Float> = 50f to 55f
    const val BODY_RX = 10.5f
    const val BODY_RY = 20f

    /** Xu's eyes: two cream circles at (46, 49) and (54, 49). */
    val EYE_CENTRES: List<Pair<Float, Float>> = listOf(45.5f to 49f, 54.5f to 49f)
    const val EYE_RADIUS = 3.2f

    /** Pupils (visual pass 2026-12-06, mirrors the desktop's .xu-pupil):
     *  ink circles, r 1.7, a hair right and down of each eye. */
    val PUPIL_CENTRES: List<Pair<Float, Float>> = listOf(45.9f to 49.4f, 54.9f to 49.4f)
    const val PUPIL_RADIUS = 1.7f

    /** Glints (.xu-glint): white, r 0.7, up and left in each eye. */
    val GLINT_CENTRES: List<Pair<Float, Float>> = listOf(45.3f to 48.6f, 54.3f to 48.6f)
    const val GLINT_RADIUS = 0.7f

    /** The wing's darker rim (stroke on the four wing ellipses). */
    const val WING_RIM_COLOR: Long = 0xFF6F560F
    const val WING_RIM_STROKE = 1.3f

    /** The pale inner patch on each wing, at 0.8 opacity: ellipses
     *  (cx, cy, rx, ry, tilt°) in the symbol's order. */
    const val PATCH_COLOR: Long = 0xFFF1E3AE
    const val PATCH_ALPHA = 0.8f
    val PATCH_ELLIPSES: List<List<Float>> = listOf(
        listOf(27f, 34f, 11f, 6.2f, -28f),
        listOf(73f, 34f, 11f, 6.2f, 28f),
        listOf(33f, 65f, 6.5f, 3.8f, 24f),
        listOf(67f, 65f, 6.5f, 3.8f, -24f),
    )

    /** The bright dot near each upper wing's tip (white, 0.95). */
    val WING_DOTS: List<Pair<Float, Float>> = listOf(21f to 30f, 79f to 30f)
    const val WING_DOT_RADIUS = 2.4f
    const val WING_DOT_ALPHA = 0.95f

    /** Xu's cheeks: two brass circles at (41.8, 54.5), (58.2, 54.5). */
    val CHEEK_CENTRES: List<Pair<Float, Float>> = listOf(41.8f to 54.5f, 58.2f to 54.5f)
    const val CHEEK_RADIUS = 2.2f

    /** Xu's smile: the arc (45.5, 57) Q(50, 61.5) (54.5, 57). */
    val SMILE_START: Pair<Float, Float> = 45.5f to 57f
    val SMILE_CONTROL: Pair<Float, Float> = 50f to 61.5f
    val SMILE_END: Pair<Float, Float> = 54.5f to 57f
    const val SMILE_STROKE = 1.8f

    /** Xu's antennae: (44, 37) Q(38, 22) (30, 16) and mirrored. */
    val ANTENNA_STARTS: List<Pair<Float, Float>> = listOf(44f to 37f, 56f to 37f)
    val ANTENNA_CONTROLS: List<Pair<Float, Float>> = listOf(38f to 22f, 62f to 22f)
    val ANTENNA_TIPS: List<Pair<Float, Float>> = listOf(30f to 16f, 70f to 16f)
    const val ANTENNA_STROKE = 2.4f
    const val ANTENNA_TIP_RADIUS = 3.4f
}

@Composable
fun ButterflyAnchor(onClick: () -> Unit, modifier: Modifier = Modifier) {
    Canvas(
        modifier = modifier
            .size(ButterflyAnchorSpec.SIZE_DP.dp)
            .clickable(onClick = onClick)
            .semantics { contentDescription = ButterflyAnchorSpec.LABEL },
    ) {
        // ONE Xu, never two drawings (visual pass 2026-12-06): the
        // anchor calls the very painter the grid's centre uses
        // (drawCentreXu, ButterflyGrid.kt), which draws the desktop
        // #xu-symbol from ButterflyAnchorSpec. The centre is mapped
        // so the symbol's 100 units fill the anchor: Xu's rest point
        // (50, 54) lands at (w/2, 0.54h) and the scale is w/100.
        drawCentreXu(
            centre = Offset(size.width / 2f, size.height * 0.54f),
            radius = size.width / ButterflyCentreSpec.XU_WIDTH_PER_RADIUS,
            alpha = 1f,
        )
    }
}
