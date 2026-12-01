package com.macksie.app.ui.butterfly

import android.graphics.Paint
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.unit.IntSize
import com.macksie.app.ui.theme.Brass
import com.macksie.app.ui.theme.WingSky
import com.macksie.app.ui.theme.WingRose
import com.macksie.app.ui.theme.OnAccent
import com.macksie.app.ui.theme.Accent
import com.macksie.app.ui.theme.GlassPanel
import com.macksie.app.ui.theme.GlassVioletTop
import com.macksie.app.ui.theme.GoldBright
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.Starlight
import com.macksie.app.ui.theme.VoidBlack
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.sin

/**
 * The persistent butterfly: 33 spaces — 16 + 16 + 1, per the canonical
 * shape (32 hexagons and the centre circle).
 *
 * Visual language (reimagination 2026-11-30, the modern system —
 * files/DESIGN-APP.md): the grid IS the butterfly, drawn as a
 * product mark. Two wings of flat hexagons — solid surface fill,
 * one hairline rim, the number clean at the heart — on flat ink,
 * with two minimal antenna strokes above a ringed centre circle
 * holding an inscribed hexagon and a solid accent core: space 33.
 * No lattice tracery, no glow, no starfield, no jewel or tail:
 * clean geometry only. The one exception is space 22, Dù's home,
 * where her own small likeness (the app icon's art) rests faintly
 * inside the cell.
 *
 * Geometry: the wings are honeycomb clusters on the flat-top tiling
 * basis (columns 1.5R apart, odd columns staggered half a hex), sized
 * from the canvas width; the rows then distribute across the canvas
 * height with even breathing room, so the whole composition — wings,
 * antennae, jewel, tail — fills the screen it is given. The layout
 * contract is unchanged: 33 numbered spaces in the same positions
 * ([wingCell] is untouched), and the hit math follows the drawn
 * geometry exactly. The opening ceremony draws through the same
 * geometry and the same cell/sigil painters, so its assembled grid
 * lands seamlessly on this one.
 *
 * The butterfly IS the settings surface: each space holds a module
 * or a choice. Selection is reported upward; the grid holds no state.
 */
object ButterflyLayout {
    const val CELL_COUNT = 33
    const val CENTRE = 33
    const val WING_CELLS = 16
    const val COLUMNS = 9 // 4 left wing + 1 centre column + 4 right wing
    const val ROWS = 4

    /** Cell number (1..32) for a wing grid position, or null. */
    fun wingCell(column: Int, row: Int): Int? = when {
        column in 0..3 && row in 0..3 -> row * 4 + column + 1
        column in 5..8 && row in 0..3 -> WING_CELLS + row * 4 + (column - 5) + 1
        else -> null
    }

    // ---- Via Lactea geometry (shared with the opening ceremony) ----

    const val SQRT3 = 1.7320508f

    /** Each wing's block (hex extents included) as a fraction of width. */
    private const val WING_FRACTION = 0.44f

    /** Clear margin between a wing block and the canvas edge. */
    private const val WING_MARGIN = 0.014f

    /** The wing block's target vertical span, as a fraction of height. */
    private const val WING_SPAN = 0.62f

    /** Circumradius of a wing hexagon for a canvas of [size]. A wing
     *  block is 6.5 radii wide on the tiling basis: one hex (2R) plus
     *  three column steps of 1.5R. */
    fun hexRadius(size: Size): Float = size.width * WING_FRACTION / 6.5f

    /** Height of a flat-top hexagon of the given circumradius. */
    fun hexHeight(radius: Float): Float = SQRT3 * radius

    /** Vertical distance between rows: never tighter than the true
     *  honeycomb pitch (hexes would touch), stretched so the wing
     *  block spans [WING_SPAN] of the canvas height — the rows
     *  distribute, the hexagons keep their proportions. */
    fun rowPitch(size: Size): Float {
        val r = hexRadius(size)
        val hh = hexHeight(r)
        val target = size.height * WING_SPAN
        return maxOf(hh, (target - hh - hh / 2f) / (ROWS - 1))
    }

    /** Y of the wing block's top edge: the block is centred vertically. */
    fun wingTop(size: Size): Float {
        val r = hexRadius(size)
        val hh = hexHeight(r)
        val blockH = (ROWS - 1) * rowPitch(size) + hh / 2f + hh
        return (size.height - blockH) / 2f
    }

    /** Wing-local (column 0..3, row 0..3) of a wing number, and
     *  whether it stands on the left wing. Null for the centre. */
    fun wingPosition(number: Int): Triple<Boolean, Int, Int>? = when (number) {
        in 1..16 -> Triple(true, (number - 1) % 4, (number - 1) / 4)
        in 17..32 -> Triple(false, (number - 17) % 4, (number - 17) / 4)
        else -> null
    }

    /** Centre of a wing space's hexagon on a canvas of [size]. */
    fun cellCentre(number: Int, size: Size): Offset? {
        val (leftWing, col, row) = wingPosition(number) ?: return null
        val r = hexRadius(size)
        val hh = hexHeight(r)
        val blockW = size.width * WING_FRACTION
        val blockLeft = if (leftWing) {
            size.width * WING_MARGIN
        } else {
            size.width - size.width * WING_MARGIN - blockW
        }
        // Honeycomb stagger: odd columns drop half a hex. The right
        // wing mirrors the left, so its stagger falls on even columns.
        val staggered = if (leftWing) col % 2 == 1 else col % 2 == 0
        val x = blockLeft + r + col * 1.5f * r
        val y = wingTop(size) + hh / 2f + row * rowPitch(size) +
            if (staggered) hh / 2f else 0f
        return Offset(x, y)
    }

    /** The centre of the whole butterfly: canvas centre. */
    fun centreCentre(size: Size): Offset =
        Offset(size.width / 2f, size.height / 2f)

    /** Radius of the centre circle: a peer of the hexagons, grander
     *  by a breath — its diameter is just under a hex's width. */
    fun centreRadius(size: Size): Float = hexRadius(size) * 0.92f
}

@Composable
fun ButterflyGrid(
    selected: Int?,
    onSelect: (Int) -> Unit,
    onLongSelect: (Int) -> Unit = {},
    modifier: Modifier = Modifier,
    /** Spaces woken first by the member's placement: they burn
     *  brighter, with gold pooled beneath the lattice. Purely a
     *  drawing set — the layout and hit math are unchanged. */
    lit: Set<Int> = emptySet(),
    /** Spaces asleep for the key currently held (the open world's
     *  stranger state: member doors knocking, rooms not yet built).
     *  Faint lattice, faint number — present and visible, never
     *  hidden. Purely a drawing set, like [lit]. */
    dim: Set<Int> = emptySet(),
    /** The centre asleep: its radiance banked down for a stranger.
     *  The member's grid never passes this. */
    dimCentre: Boolean = false,
    /** Spaces veiled by a pinned phone app (launcher Slice C):
     *  the lattice stands, but the centre number is not drawn —
     *  the app's own icon stands there instead (PinOverlay), with
     *  the number kept small in the corner. Purely a drawing set,
     *  like [lit] and [dim]. */
    veiled: Set<Int> = emptySet(),
    /** Spaces that stand as PLAIN LATTICE (the family version's
     *  absent rooms, KIDS-MODE §2): the lattice stands, but no
     *  number, no sign, no ghost — and no tap lands. Not dim, not
     *  locked-looking: simply wall. Purely a drawing + hit set,
     *  like [lit] and [dim]. */
    plain: Set<Int> = emptySet(),
    /** Spaces the member's arrangement has QUIETED (Modules
     *  Plan Wave 1): drawn quieter — dimmer fill, dimmer
     *  number — but the name (its number) still stands and
     *  taps still land: a quiet space still opens. Purely a
     *  drawing set, like [lit] and [dim]. */
    quiet: Set<Int> = emptySet(),
    /** Spaces the member's arrangement has PINNED: they
     *  wear the accent — the lit rim and pooled tint — the
     *  member's own pins, never a computed ranking. Purely a
     *  drawing set, like [lit]. */
    pinnedCells: Set<Int> = emptySet(),
) {
    // The numbers stand in monospace now — the spec-sheet
    // register of the modern system (DESIGN.md).
    val numberPaint = remember {
        Paint().apply {
            color = Starlight.toArgb()
            textAlign = Paint.Align.CENTER
            isAntiAlias = true
            typeface = android.graphics.Typeface.MONOSPACE
        }
    }
    val centrePaint = remember {
        Paint().apply {
            color = GoldPale.toArgb()
            textAlign = Paint.Align.CENTER
            isAntiAlias = true
            typeface = android.graphics.Typeface.MONOSPACE
        }
    }

    Canvas(
        modifier = modifier.pointerInput(plain) {
            detectTapGestures(
                onTap = { offset ->
                    hitCell(offset, size)?.takeIf { it !in plain }?.let(onSelect)
                },
                onLongPress = { offset ->
                    hitCell(offset, size)?.takeIf { it !in plain }?.let(onLongSelect)
                },
            )
        }
    ) {
        val centre = ButterflyLayout.centreCentre(size)
        val radius = ButterflyLayout.hexRadius(size)
        val centreRadius = ButterflyLayout.centreRadius(size)

        // The canvas: flat ink. (The retired field drew a violet
        // nebula, 120 stars, and gold tracery threads; the modern
        // grid stands on the same flat canvas as every other face.)
        drawRect(color = VoidBlack)

        // The body axis: two minimal antenna strokes.
        drawBodyAxis(centre, centreRadius, radius, numberPaint)

        // The wings: flat hexagons on the ink.
        for (number in 1..32) {
            val c = ButterflyLayout.cellCentre(number, size) ?: continue
            val isSelected = selected == number
            val isLit = number in lit
            val isDim = number in dim && !isSelected && !isLit
            val isQuiet = number in quiet && !isSelected && !isLit
            val isPinned = number in pinnedCells
            val isPlain = number in plain
            drawLatticeCell(
                centre = c,
                radius = radius,
                lineAlpha = when {
                    isSelected || isLit -> 1f
                    isDim -> 0.30f
                    isQuiet -> 0.55f
                    else -> 0.85f
                },
                numberPaint = numberPaint,
                number = if (isPlain || number in veiled) null else number,
                numberColor = when {
                    isSelected -> GoldPale
                    isDim -> Starlight.copy(alpha = 0.38f)
                    isQuiet -> Starlight.copy(alpha = 0.55f)
                    else -> Starlight.copy(alpha = 0.92f)
                },
                underGlow = when {
                    isSelected -> 1f
                    isLit -> 0.75f
                    isPinned -> 0.85f
                    else -> 0f
                },
                ghostAlpha = if (isPlain) {
                    0f
                } else if (number == 22) {
                    when {
                        isSelected || isLit -> 0.75f
                        isDim -> 0.30f
                        else -> 0.60f
                    }
                } else {
                    0f
                },
            )
            if (isSelected && !isPlain) {
                // A clean ring standing off the chosen hex.
                drawPath(
                    path = hexPath(c, radius * 1.16f),
                    color = GoldBright.copy(alpha = 0.35f),
                    style = Stroke(width = 2f),
                )
            }
        }

        // The centre: ringed, holding the star — space 33.
        drawCentreSigil(
            centre = centre,
            radius = centreRadius,
            alpha = if (dimCentre) 0.5f else 1f,
            centrePaint = centrePaint,
            selected = selected == ButterflyLayout.CENTRE,
        )
    }
}

/**
 * The body axis of the butterfly, modern register: two antenna
 * strokes curving up from the centre in quiet graphite, each
 * ending in one small accent dot. Nothing hangs below the centre
 * any more — the retired axis carried a jewel hex on a thread and
 * a long tail ending in a point of light.
 */
private fun DrawScope.drawBodyAxis(
    centre: Offset,
    centreRadius: Float,
    hexRadius: Float,
    numberPaint: Paint,
) {
    val cx = centre.x
    val antennaLen = size.height * 0.30f
    val tipY = centre.y - antennaLen
    val flare = size.width * 0.040f
    for (side in listOf(-1f, 1f)) {
        val path = Path().apply {
            moveTo(cx, centre.y - centreRadius * 0.80f)
            cubicTo(
                cx + side * size.width * 0.006f, centre.y - antennaLen * 0.45f,
                cx + side * flare * 1.05f, centre.y - antennaLen * 0.74f,
                cx + side * flare, tipY,
            )
        }
        drawPath(
            path = path,
            color = Brass,
            style = Stroke(width = 2f, cap = StrokeCap.Round),
        )
        drawCircle(
            color = GoldPale,
            radius = hexRadius * 0.07f,
            center = Offset(cx + side * flare, tipY),
        )
    }
}

/**
 * One hexagon of the wing, modern register: a flat-top hex filled
 * with flat surface, one hairline rim, and its number clean at its
 * heart. [lineAlpha] is the master brightness (lit, plain, dim, or
 * a ceremony fade). [underGlow] > 0 marks a woken or chosen space:
 * the fill takes a flat accent tint and the rim turns accent —
 * a tint, never a glow. [ghostAlpha] > 0 rests Dù's own likeness
 * inside the cell — space 22 only. (The retired cell was a lattice:
 * triangulated inside, light pooled at its joints, a glow pass
 * under a radiant gold rim.)
 *
 * Shared with the opening ceremony, which assembles these very
 * cells; what the ceremony builds is what stands here.
 */
internal fun DrawScope.drawLatticeCell(
    centre: Offset,
    radius: Float,
    lineAlpha: Float,
    numberPaint: Paint?,
    number: Int?,
    numberColor: Color,
    underGlow: Float = 0f,
    ghostAlpha: Float = 0f,
) {
    if (lineAlpha <= 0f) return
    val hex = hexPath(centre, radius)

    // The body: flat surface, so the cell reads as a place.
    drawPath(path = hex, color = GlassPanel.copy(alpha = lineAlpha))
    if (underGlow > 0f) {
        drawPath(path = hex, color = GoldBright.copy(alpha = 0.13f * underGlow * lineAlpha))
    }

    // The rim: one hairline — neutral at rest, accent when lit.
    drawPath(
        path = hex,
        color = if (underGlow > 0f) {
            GoldBright.copy(alpha = 0.9f * lineAlpha)
        } else {
            Starlight.copy(alpha = 0.20f * lineAlpha)
        },
        style = Stroke(width = 1.5f),
    )

    if (ghostAlpha > 0f) {
        drawIconButterfly(centre, radius * 1.18f, ghostAlpha)
    }
    if (number != null && numberPaint != null) {
        numberPaint.color = numberColor.toArgb()
        numberPaint.textSize = ButterflyLayout.hexHeight(radius) * 0.30f
        drawContext.canvas.nativeCanvas.drawText(
            number.toString(),
            centre.x,
            centre.y - (numberPaint.descent() + numberPaint.ascent()) / 2f,
            numberPaint,
        )
    }
}

/**
 * The centre mark: a flat disc in clean rings, holding an
 * inscribed hexagon outline — the cells' own geometry, echoed —
 * with a solid accent core and its number small beneath it.
 * Space 33. (The retired sigil layered a halo, a gradient disc,
 * a six-pointed star, glow passes, and an etched dashed ring;
 * the modern mark is flat geometry, per DESIGN.md.) Shared
 * with the opening ceremony, whose arrival is this same mark
 * fading in.
 */
internal fun DrawScope.drawCentreSigil(
    centre: Offset,
    radius: Float,
    alpha: Float,
    centrePaint: Paint,
    selected: Boolean = false,
) {
    if (alpha <= 0f) return
    // The flat disc.
    drawCircle(
        color = GlassVioletTop.copy(alpha = 0.98f * alpha),
        radius = radius,
        center = centre,
    )
    // The inscribed hexagon: the cells' own geometry, echoed.
    drawPath(
        path = hexPath(centre, radius * 0.60f),
        color = GoldPale.copy(alpha = 0.88f * alpha),
        style = Stroke(width = 1.5f),
    )
    // The rings: the accent ring, one quiet graphite ring beyond.
    drawCircle(
        color = GoldBright.copy(alpha = 0.95f * alpha),
        radius = radius,
        center = centre,
        style = Stroke(width = if (selected) 3f else 2f),
    )
    drawCircle(
        color = Brass.copy(alpha = 0.50f * alpha),
        radius = radius * 1.17f,
        center = centre,
        style = Stroke(width = 1.2f),
    )
    // The solid accent core, and the number small beneath it.
    drawCircle(
        color = GoldBright.copy(alpha = alpha),
        radius = radius * 0.07f,
        center = centre,
    )
    centrePaint.alpha = (255 * alpha).toInt().coerceIn(0, 255)
    centrePaint.textSize = radius * 0.30f
    drawContext.canvas.nativeCanvas.drawText(
        ButterflyLayout.CENTRE.toString(),
        centre.x,
        centre.y + radius * 0.71f -
            (centrePaint.descent() + centrePaint.ascent()) / 2f,
        centrePaint,
    )
}

// The app icon's own art: Dù's butterfly, from the master's paths
// (icon-master/macksie-icon.svg, viewBox 108; the butterfly spans
// x 18..90, y 24..82, heart at 54,53). Used at one place only —
// space 22, her home in the lattice.

internal fun DrawScope.drawIconButterfly(
    centre: Offset,
    wingspan: Float,
    alpha: Float,
) {
    if (alpha <= 0f) return
    val k = wingspan / 72f
    fun px(x: Float) = centre.x + (x - 54f) * k
    fun py(y: Float) = centre.y + (y - 53f) * k

    // The wings wear the Garden's wing family (2026-12-01
    // convergence): sky -> iris -> rose, the theme's own stops.
    val wingBrush = Brush.linearGradient(
        0f to WingSky.copy(alpha = alpha),
        0.55f to Accent.copy(alpha = alpha),
        1f to WingRose.copy(alpha = alpha),
        start = Offset(px(22f), py(22f)),
        end = Offset(px(86f), py(86f)),
    )
    val foreL = Path().apply {
        moveTo(px(54f), py(52f))
        cubicTo(px(47f), py(33f), px(35f), py(24f), px(27f), py(29f))
        cubicTo(px(18f), py(35f), px(21f), py(50f), px(31f), py(55f))
        cubicTo(px(41f), py(59f), px(50f), py(57f), px(54f), py(54f))
        close()
    }
    val foreR = Path().apply {
        moveTo(px(54f), py(52f))
        cubicTo(px(61f), py(33f), px(73f), py(24f), px(81f), py(29f))
        cubicTo(px(90f), py(35f), px(87f), py(50f), px(77f), py(55f))
        cubicTo(px(67f), py(59f), px(58f), py(57f), px(54f), py(54f))
        close()
    }
    val hindL = Path().apply {
        moveTo(px(54f), py(58f))
        cubicTo(px(44f), py(55f), px(31f), py(57f), px(28f), py(66f))
        cubicTo(px(25f), py(76f), px(37f), py(82f), px(45f), py(76f))
        cubicTo(px(50f), py(71f), px(53f), py(64f), px(54f), py(59f))
        close()
    }
    val hindR = Path().apply {
        moveTo(px(54f), py(58f))
        cubicTo(px(64f), py(55f), px(77f), py(57f), px(80f), py(66f))
        cubicTo(px(83f), py(76f), px(71f), py(82f), px(63f), py(76f))
        cubicTo(px(58f), py(71f), px(55f), py(64f), px(54f), py(59f))
        close()
    }
    drawPath(path = foreL, brush = wingBrush)
    drawPath(path = foreR, brush = wingBrush)
    drawPath(path = hindL, brush = wingBrush)
    drawPath(path = hindR, brush = wingBrush)

    // Antennae, brass, with lit tips.
    val antennae = Path().apply {
        moveTo(px(54f), py(45f))
        cubicTo(px(50f), py(36f), px(45f), py(31f), px(38f), py(27f))
        moveTo(px(54f), py(45f))
        cubicTo(px(58f), py(36f), px(63f), py(31f), px(70f), py(27f))
    }
    drawPath(
        path = antennae,
        color = Brass.copy(alpha = alpha),
        style = Stroke(width = 2.2f * k, cap = StrokeCap.Round),
    )
    drawCircle(
        color = GoldBright.copy(alpha = alpha),
        radius = 2.1f * k,
        center = Offset(px(37f), py(26f)),
    )
    drawCircle(
        color = GoldBright.copy(alpha = alpha),
        radius = 2.1f * k,
        center = Offset(px(71f), py(26f)),
    )

    // Body, pale iris; the three eyes in ink.
    val body = Path().apply {
        moveTo(px(54f), py(42f))
        cubicTo(px(56.5f), py(42f), px(57.5f), py(48f), px(57.5f), py(58f))
        cubicTo(px(57.5f), py(68f), px(56f), py(76f), px(54f), py(76f))
        cubicTo(px(52f), py(76f), px(50.5f), py(68f), px(50.5f), py(58f))
        cubicTo(px(50.5f), py(48f), px(51.5f), py(42f), px(54f), py(42f))
        close()
    }
    drawPath(path = body, color = GoldPale.copy(alpha = alpha))
    val ink = OnAccent.copy(alpha = alpha)
    drawCircle(color = ink, radius = 1.7f * k, center = Offset(px(54f), py(46.5f)))
    drawCircle(color = ink, radius = 1.25f * k, center = Offset(px(50f), py(48.5f)))
    drawCircle(color = ink, radius = 1.25f * k, center = Offset(px(58f), py(48.5f)))
}

/** The six vertices of a flat-top hexagon: points left and right,
 *  flat edges top and bottom — the Via Lactea's cell. */
private fun hexVertices(centre: Offset, radius: Float): List<Offset> =
    (0 until 6).map { k ->
        val a = PI / 3.0 * k
        Offset(
            centre.x + radius * cos(a).toFloat(),
            centre.y + radius * sin(a).toFloat(),
        )
    }

private fun hexPath(centre: Offset, radius: Float): Path {
    val v = hexVertices(centre, radius)
    return Path().apply {
        moveTo(v[0].x, v[0].y)
        for (i in 1 until 6) lineTo(v[i].x, v[i].y)
        close()
    }
}

private fun hitCell(offset: Offset, size: IntSize): Int? {
    val s = Size(size.width.toFloat(), size.height.toFloat())
    val centre = ButterflyLayout.centreCentre(s)
    if ((offset - centre).getDistance() <=
        ButterflyLayout.centreRadius(s) * 1.15f
    ) {
        return ButterflyLayout.CENTRE
    }
    val r = ButterflyLayout.hexRadius(s)
    val pitch = ButterflyLayout.rowPitch(s)
    // First pass: truly inside a hex (inflated a finger's breadth).
    fun inside(c: Offset, inflate: Float): Boolean {
        val dx = abs(offset.x - c.x)
        val dy = abs(offset.y - c.y)
        val rr = r * inflate
        return dy <= ButterflyLayout.hexHeight(rr) / 2f &&
            dx <= rr - dy / ButterflyLayout.SQRT3
    }
    var best: Int? = null
    var bestScore = Float.MAX_VALUE
    for (number in 1..32) {
        val c = ButterflyLayout.cellCentre(number, s) ?: continue
        if (inside(c, 1.22f)) return number
        // Breathing-room forgiveness: the nearest centre, if the tap
        // fell within the forgiving box around it, still chooses.
        val dx = abs(offset.x - c.x) / (1.5f * r)
        val dy = abs(offset.y - c.y) / pitch
        val score = dx * dx + dy * dy
        if (dx <= 0.62f && dy <= 0.60f && score < bestScore) {
            bestScore = score
            best = number
        }
    }
    return best
}
