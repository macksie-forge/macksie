package com.macksie.app.ui.opening

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.withTransform
import com.macksie.app.ui.theme.GoldBright
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.InkOnGold
import com.macksie.app.ui.theme.VioletGlow

private val DuTeal = Color(0xFF34F5C5)
private val DuSky = Color(0xFF57C8FF)

/**
 * Dù, the Macksie Fairy, drawn as light: four gradient wings that
 * flap, a pale gold body, brass antennae, and her three eyes. The
 * same mark as the app icon, alive at ceremony scale.
 *
 * [wingspan] is the full tip-to-tip width. [flap] runs -1..1 (the
 * wings' beat; 0 is level). [eyeOpen] runs 0..1 — at 0 the eyes are
 * shut to slits, which is how she blinks. [alpha] fades the whole
 * figure. Nothing here holds state; the ceremony conducts.
 */
fun DrawScope.drawDu(
    center: Offset,
    wingspan: Float,
    flap: Float,
    eyeOpen: Float,
    alpha: Float = 1f,
) {
    val s = wingspan
    val cx = center.x
    val cy = center.y
    val wingBrush = Brush.linearGradient(
        colors = listOf(DuTeal, DuSky, VioletGlow),
        start = Offset(cx - s * 0.55f, cy - s * 0.5f),
        end = Offset(cx + s * 0.55f, cy + s * 0.5f),
    )

    // Her halo: she is a light in the field before she is a shape.
    drawCircle(
        brush = Brush.radialGradient(
            colors = listOf(
                VioletGlow.copy(alpha = 0.30f * alpha),
                VioletGlow.copy(alpha = 0f),
            ),
            center = center,
            radius = s * 0.62f,
        ),
        radius = s * 0.62f,
        center = center,
    )

    val foreFlap = -14f - flap * 20f   // forewings sweep up on the beat
    val hindFlap = 10f - flap * 12f

    // Left forewing.
    withTransform({ rotate(foreFlap, Offset(cx - s * 0.03f, cy - s * 0.04f)) }) {
        drawOval(
            brush = wingBrush,
            topLeft = Offset(cx - s * 0.60f, cy - s * 0.40f),
            size = Size(s * 0.58f, s * 0.36f),
            alpha = alpha,
        )
    }
    // Right forewing.
    withTransform({ rotate(-foreFlap, Offset(cx + s * 0.03f, cy - s * 0.04f)) }) {
        drawOval(
            brush = wingBrush,
            topLeft = Offset(cx + s * 0.02f, cy - s * 0.40f),
            size = Size(s * 0.58f, s * 0.36f),
            alpha = alpha,
        )
    }
    // Left hindwing.
    withTransform({ rotate(hindFlap, Offset(cx - s * 0.03f, cy + s * 0.08f)) }) {
        drawOval(
            brush = wingBrush,
            topLeft = Offset(cx - s * 0.50f, cy + s * 0.02f),
            size = Size(s * 0.46f, s * 0.28f),
            alpha = alpha,
        )
    }
    // Right hindwing.
    withTransform({ rotate(-hindFlap, Offset(cx + s * 0.03f, cy + s * 0.08f)) }) {
        drawOval(
            brush = wingBrush,
            topLeft = Offset(cx + s * 0.04f, cy + s * 0.02f),
            size = Size(s * 0.46f, s * 0.28f),
            alpha = alpha,
        )
    }

    // Antennae, with brass fireflies at their tips.
    val antenna = Path().apply {
        moveTo(cx, cy - s * 0.30f)
        quadraticTo(cx - s * 0.10f, cy - s * 0.46f, cx - s * 0.24f, cy - s * 0.54f)
        moveTo(cx, cy - s * 0.30f)
        quadraticTo(cx + s * 0.10f, cy - s * 0.46f, cx + s * 0.24f, cy - s * 0.54f)
    }
    drawPath(
        path = antenna,
        color = GoldBright.copy(alpha = alpha),
        style = Stroke(width = s * 0.035f, cap = StrokeCap.Round),
    )
    drawCircle(
        color = GoldPale.copy(alpha = alpha),
        radius = s * 0.038f,
        center = Offset(cx - s * 0.24f, cy - s * 0.54f),
    )
    drawCircle(
        color = GoldPale.copy(alpha = alpha),
        radius = s * 0.038f,
        center = Offset(cx + s * 0.24f, cy - s * 0.54f),
    )

    // Body and head, pale gold.
    drawLine(
        color = GoldPale.copy(alpha = alpha),
        start = Offset(cx, cy - s * 0.28f),
        end = Offset(cx, cy + s * 0.36f),
        strokeWidth = s * 0.11f,
        cap = StrokeCap.Round,
    )
    drawCircle(
        color = GoldPale.copy(alpha = alpha),
        radius = s * 0.095f,
        center = Offset(cx, cy - s * 0.32f),
    )

    // The three eyes: one high, two below — shut to slits as
    // eyeOpen falls, which is the whole of her blink.
    val open = eyeOpen.coerceIn(0.08f, 1f)
    val eye = InkOnGold.copy(alpha = alpha)
    drawOval(
        color = eye,
        topLeft = Offset(cx - s * 0.030f, cy - s * 0.345f - s * 0.030f * open),
        size = Size(s * 0.060f, s * 0.060f * open),
    )
    drawOval(
        color = eye,
        topLeft = Offset(cx - s * 0.082f, cy - s * 0.295f - s * 0.022f * open),
        size = Size(s * 0.044f, s * 0.044f * open),
    )
    drawOval(
        color = eye,
        topLeft = Offset(cx + s * 0.038f, cy - s * 0.295f - s * 0.022f * open),
        size = Size(s * 0.044f, s * 0.044f * open),
    )
}
