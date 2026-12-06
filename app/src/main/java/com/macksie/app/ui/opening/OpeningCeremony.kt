package com.macksie.app.ui.opening
import com.macksie.app.ui.butterfly.GridInk
import com.macksie.app.ui.butterfly.rememberGridInk

import android.graphics.Paint
import android.provider.Settings
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameMillis
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import com.macksie.app.ui.butterfly.ButterflyLayout
import com.macksie.app.ui.butterfly.drawCentreSigil
import com.macksie.app.ui.butterfly.drawLatticeCell
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.Starlight
import com.macksie.app.ui.theme.VioletPale
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.sin

/** The whole threshold, start to door-card: just under three seconds. */
private const val FULL_MS = 2900L

/** A returning member's greeting: one blink, well under a second. */
private const val BLINK_MS = 650L

private const val FLIGHT_END = 1500L
private const val SETTLE_END = 2300L

/**
 * The opening ceremony (APP-OPENING-AND-LAUNCHER.md §3).
 *
 * Not logged in ([loggedIn] = false), drawn inside the grid's own
 * frame: night sky, Dù flies one looping pass trailing dust, the 33
 * spaces assemble around her path — the very lattice cells and
 * centre sigil the standing grid draws, through the same geometry
 * ([ButterflyLayout]) and the same painters, so the assembled grid
 * is the standing grid — she settles at space 22, her home, blinks
 * once, and [onFinished] hands the stage to the open grid itself.
 * Any tap skips straight there.
 *
 * Logged in: a peek only — Dù blinks over the real grid for a
 * fraction of a second and is gone; the grid was simply there.
 *
 * Reduced motion (the system's animator scale at zero): no flight,
 * no loop — a still Dù on a still, assembled grid, and the knock
 * (a tap) opens the door. A logged-in reduced-motion start skips
 * even the peek. The ceremony is presentation only: it reads no
 * account, holds no data, and its ending changes nothing about
 * the door behind it.
 */
@Composable
fun OpeningCeremony(
    loggedIn: Boolean,
    modifier: Modifier = Modifier,
    onFinished: () -> Unit,
) {
    val context = LocalContext.current
    val reducedMotion = remember {
        Settings.Global.getFloat(
            context.contentResolver,
            Settings.Global.ANIMATOR_DURATION_SCALE,
            1f,
        ) == 0f
    }
    var elapsed by remember { mutableLongStateOf(if (reducedMotion) FULL_MS else 0L) }
    var finished by remember { mutableStateOf(false) }
    val finish = {
        if (!finished) {
            finished = true
            onFinished()
        }
    }

    LaunchedEffect(loggedIn, reducedMotion) {
        if (reducedMotion) {
            if (loggedIn) finish()
            return@LaunchedEffect
        }
        val duration = if (loggedIn) BLINK_MS else FULL_MS
        val start = withFrameMillis { it }
        while (true) {
            val now = withFrameMillis { it }
            elapsed = now - start
            if (elapsed >= duration) break
        }
        finish()
    }

    val ink = rememberGridInk()
    val numberPaint = remember {
        Paint().apply {
            color = ink.starlight.toArgb()
            textAlign = Paint.Align.CENTER
            isAntiAlias = true
            setShadowLayer(6f, 0f, 0f, android.graphics.Color.argb(170, 2, 0, 8))
        }
    }
    val centrePaint = remember {
        Paint().apply {
            color = ink.goldPale.toArgb()
            textAlign = Paint.Align.CENTER
            isAntiAlias = true
            setShadowLayer(6f, 0f, 0f, android.graphics.Color.argb(170, 2, 0, 8))
        }
    }

    Canvas(
        modifier = modifier.pointerInput(loggedIn) {
            detectTapGestures { finish() }
        },
    ) {
        if (loggedIn) {
            drawPeek(elapsed, ink = ink,)
        } else {
            drawCeremony(elapsed, numberPaint, centrePaint, ink = ink,)
        }
    }
}

/** The logged-in greeting: Dù peeks, blinks, and fades — the grid beneath was already home. */
private fun DrawScope.drawPeek(t: Long,
    ink: GridInk) {
    val fade = when {
        t < 500L -> 1f
        t >= BLINK_MS -> 0f
        else -> 1f - (t - 500L) / (BLINK_MS - 500L).toFloat()
    }
    if (fade <= 0f) return
    drawDu(
        center = Offset(size.width * 0.5f, size.height * 0.34f),
        wingspan = 76.dp.toPx(),
        flap = sin(t * 2f * PI.toFloat() / 900f) * 0.3f,
        eyeOpen = blinkAt(t, 250L, 500L),
        alpha = fade,
    glow = ink.violetGlow, bright = ink.goldBright, pale = ink.goldPale, eyeInk = ink.inkOnGold,)
}

/** The full threshold: flight, assembly, the settle at 22, one blink. */
private fun DrawScope.drawCeremony(t: Long, numberPaint: Paint, centrePaint: Paint,
    ink: GridInk) {
    val radius = ButterflyLayout.hexRadius(size)
    val home = ButterflyLayout.cellCentre(22, size)
        ?: Offset(size.width / 2, size.height / 2)

    // The grid assembles, cell by cell, roughly as she passes —
    // the standing grid's own lattice cells, fading in.
    for (number in 1..32) {
        val c = ButterflyLayout.cellCentre(number, size) ?: continue
        val (column, row) = ceremonyColumnRow(number)
        val start = 800f + 750f * (column / 8f) + row * 35f
        val cellAlpha = ((t - start) / 380f).coerceIn(0f, 1f)
        if (cellAlpha <= 0f) continue
        val numAlpha = cellAlpha * ((t - 1650f) / 400f).coerceIn(0f, 1f)
        drawLatticeCell(
            centre = c,
            radius = radius,
            lineAlpha = cellAlpha * 0.85f,
            numberPaint = numberPaint,
            number = if (numAlpha > 0f && number != 22) number else null,
            numberColor = ink.goldPale.copy(alpha = numAlpha),
            ghostAlpha = if (number == 22) cellAlpha * 0.6f else 0f,
        ink = ink,)
    }

    // The centre sigil, arriving as the wings complete.
    val centreAlpha = ((t - 1450f) / 450f).coerceIn(0f, 1f)
    if (centreAlpha > 0f) {
        drawCentreSigil(
            centre = ButterflyLayout.centreCentre(size),
            radius = ButterflyLayout.centreRadius(size),
            alpha = centreAlpha,
            centrePaint = centrePaint,
        ink = ink,)
    }

    // Her dust trail: where she was a breath ago, fading.
    if (t in 60L..1620L) {
        for (k in 9 downTo 1) {
            val tk = t - k * 48L
            if (tk < 0L || tk > FLIGHT_END) continue
            val p = flightPos(tk / FLIGHT_END.toFloat())
            val a = 0.26f * (1f - k / 10f)
            drawCircle(
                color = (if (k % 2 == 0) ink.goldPale else ink.violetPale).copy(alpha = a),
                radius = radius * 0.075f * (1f - k / 16f),
                center = p,
            )
        }
    }

    // Dù herself: flight, the glide home, the blink.
    val pos: Offset
    val wingspan: Float
    val flapAmp: Float
    when {
        t < FLIGHT_END -> {
            pos = flightPos(t / FLIGHT_END.toFloat())
            wingspan = radius * 2.6f
            flapAmp = 1f
        }
        t < SETTLE_END -> {
            val v = smooth((t - FLIGHT_END) / (SETTLE_END - FLIGHT_END).toFloat())
            pos = lerp(flightPos(1f), home, v)
            wingspan = radius * (2.6f - 0.7f * v)
            flapAmp = 1f - 0.65f * v
        }
        else -> {
            pos = home
            wingspan = radius * 1.9f
            flapAmp = 0.35f
        }
    }
    val flapPhase = when {
        t < FLIGHT_END -> t / 140f
        t < SETTLE_END -> FLIGHT_END / 140f + (t - FLIGHT_END) / 420f
        else -> FLIGHT_END / 140f + (SETTLE_END - FLIGHT_END) / 420f + (t - SETTLE_END) / 1300f
    }
    drawDu(
        center = pos,
        wingspan = wingspan,
        flap = sin(flapPhase * 2f * PI.toFloat()) * flapAmp,
        eyeOpen = blinkAt(t, 2380L, 2680L),
    glow = ink.violetGlow, bright = ink.goldBright, pale = ink.goldPale, eyeInk = ink.inkOnGold,)
}

/** Canonical (column, row) of a wing space, for the assembly timing:
 *  the wave runs left to right across the old 9-column frame. */
private fun ceremonyColumnRow(number: Int): Pair<Int, Int> {
    val within = (number - 1) % 16
    val row = within / 4
    val colWithin = within % 4
    val column = if (number <= 16) colWithin else 5 + colWithin
    return column to row
}

/** One looping pass: she enters left, loops once, and leaves the loop flying right. */
private fun DrawScope.flightPos(u: Float): Offset {
    val eased = smooth(u)
    val baseX = (-0.08f + (0.84f + 0.08f) * eased) * size.width
    val midY = size.height * 0.47f
    val envelope = sin(PI.toFloat() * (u * 1.12f).coerceAtMost(1f))
    val r = size.width * 0.25f * envelope
    val a = u * 2f * PI.toFloat()
    return Offset(baseX + sin(a) * r, midY - cos(a) * r)
}

/** 1 everywhere except inside [start, end], where the eyes dip shut at the middle. */
private fun blinkAt(t: Long, start: Long, end: Long): Float {
    if (t !in start..end) return 1f
    val mid = (start + end) / 2f
    val half = (end - start) / 2f
    return (abs(t - mid) / half).coerceIn(0.08f, 1f)
}

private fun smooth(u: Float): Float {
    val x = u.coerceIn(0f, 1f)
    return x * x * (3f - 2f * x)
}

private fun lerp(a: Offset, b: Offset, v: Float): Offset =
    Offset(a.x + (b.x - a.x) * v, a.y + (b.y - a.y) * v)
