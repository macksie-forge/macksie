package com.macksie.app.ui.theme

import android.provider.Settings
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.macksie.app.ui.butterfly.ButterflyCentreSpec
import com.macksie.app.ui.butterfly.drawCentreXu

/**
 * ROUND 2 (2026-12-07) — the room interiors, in the purple system.
 *
 * Structural and token-driven on purpose: nothing in here needs an
 * eye to be safe. The rooms (Ivy, Harp, Herald, Plaza, Library,
 * Play) share one tile, one designed empty state with Xu, and one
 * rule for motion, so they cannot drift apart again.
 *
 *   spacing  — [Space] (4 · 8 · 12 · 16 · 24), nothing off-scale here
 *   colour   — the theme's tokens only: lavender wash is
 *              [AccentContainer], the hairline is [LineTone], purple
 *              is [Accent]; brass appears only on Xu's own painter
 *   motion   — every movement asks [rememberReducedMotion] first; a
 *              phone set to "remove animations" gets a still Xu.
 */
object RoomKit {
    /** Tiles and empty states share the card's family of corners, one step rounder than a card. */
    const val TILE_RADIUS_DP = 12

    /** Xu in a room's empty state; the compact one sits inside a list. */
    const val EMPTY_XU_DP = 56
    const val EMPTY_XU_COMPACT_DP = 36
}

/** The one rule for motion, in plain functions so the contract is unit-testable. */
object RoomMotion {
    /** Android's "Remove animations" / animator-duration scale 0 means: hold still. */
    fun reducedFromScale(animatorDurationScale: Float): Boolean = animatorDurationScale == 0f

    /** The milliseconds a room's animation may take: none when motion is reduced. */
    fun durationMs(baseMs: Int, reduced: Boolean): Int = if (reduced) 0 else baseMs

    /** Xu's resting bob in an empty state: one slow cycle, a few dp of lift. */
    const val REST_CYCLE_MS = 5000
    const val REST_LIFT_DP = 3f

    /** How far Xu lifts at [fraction] of the way up the bob — zero for everyone who asked for stillness. */
    fun restLiftDp(fraction: Float, reduced: Boolean): Float =
        if (reduced) 0f else REST_LIFT_DP * fraction.coerceIn(0f, 1f)
}

/** True when the system has been told to remove animations. */
@Composable
fun rememberReducedMotion(): Boolean {
    val context = LocalContext.current
    return remember(context) {
        RoomMotion.reducedFromScale(
            Settings.Global.getFloat(context.contentResolver, Settings.Global.ANIMATOR_DURATION_SCALE, 1f),
        )
    }
}

/**
 * A room tile: the surface, one hairline, the room radius; a chosen
 * tile wears the lavender wash and the accent rim instead.
 */
@Composable
fun Modifier.macksieTile(selected: Boolean = false): Modifier {
    val shape = RoundedCornerShape(RoomKit.TILE_RADIUS_DP.dp)
    return this
        .background(if (selected) AccentContainer else SurfaceTone, shape)
        .border(1.dp, if (selected) Accent else LineTone, shape)
}

/**
 * ROUND 3 (2026-12-07): the room tile as a container. One card for
 * every room's cards and rows — [macksieTile] plus the room's inner
 * rhythm (16dp all round, 8dp between its lines) — so a room never
 * hand-rolls a card again. [selected] is the lavender wash + accent
 * rim (the chosen feed, the track that is playing).
 */
@Composable
fun RoomPanel(
    modifier: Modifier = Modifier,
    selected: Boolean = false,
    content: @Composable ColumnScope.() -> Unit,
) {
    Column(
        modifier = modifier
            .fillMaxWidth()
            .macksieTile(selected)
            .padding(Space.s4),
        verticalArrangement = Arrangement.spacedBy(Space.s1),
        content = content,
    )
}

/**
 * A list row as a tile: the same surface and hairline, a tighter
 * 12dp/16dp inset, and a 4dp gap above it so rows stack without a
 * hand-placed Spacer. Rows hold one thing (a story, a notice).
 */
@Composable
fun RoomRow(
    modifier: Modifier = Modifier,
    selected: Boolean = false,
    content: @Composable ColumnScope.() -> Unit,
) {
    Column(
        modifier = modifier
            .fillMaxWidth()
            .padding(vertical = Space.s1)
            .macksieTile(selected)
            .padding(horizontal = Space.s4, vertical = Space.s3),
        verticalArrangement = Arrangement.spacedBy(Space.s1),
        content = content,
    )
}

/**
 * The designed empty state: lavender wash, hairline, Xu, the room's
 * own sentence (never reworded here), an optional quieter line, and
 * optionally one action. Compact sits inside a list, in a row.
 */
@Composable
fun MacksieEmptyState(
    sentence: String,
    modifier: Modifier = Modifier,
    detail: String? = null,
    compact: Boolean = false,
    action: (@Composable () -> Unit)? = null,
) {
    val shape = RoundedCornerShape(RoomKit.TILE_RADIUS_DP.dp)
    val reduced = rememberReducedMotion()
    val xuSize = if (compact) RoomKit.EMPTY_XU_COMPACT_DP else RoomKit.EMPTY_XU_DP
    val bob = if (reduced || compact) {
        0f
    } else {
        rememberInfiniteTransition(label = "xu-rest").animateFloat(
            initialValue = 0f,
            targetValue = 1f,
            animationSpec = infiniteRepeatable(
                animation = tween(RoomMotion.REST_CYCLE_MS / 2, easing = FastOutSlowInEasing),
                repeatMode = RepeatMode.Reverse,
            ),
            label = "xu-bob",
        ).value
    }
    val lift = RoomMotion.restLiftDp(bob, reduced)

    val xu: @Composable () -> Unit = {
        Canvas(
            modifier = Modifier
                .size(xuSize.dp)
                .graphicsLayer { translationY = -lift * density },
        ) {
            drawCentreXu(
                centre = Offset(size.width / 2f, size.height * 0.54f),
                radius = size.width / ButterflyCentreSpec.XU_WIDTH_PER_RADIUS,
                alpha = 1f,
            )
        }
    }
    val words: @Composable (TextAlign) -> Unit = { align ->
        Text(
            sentence,
            style = MaterialTheme.typography.bodyMedium,
            color = TextPrimary,
            textAlign = align,
        )
        if (detail != null) {
            Spacer(Modifier.height(Space.s1))
            Text(
                detail,
                style = MaterialTheme.typography.bodySmall,
                color = TextSecondary,
                textAlign = align,
            )
        }
    }

    val base = modifier
        .fillMaxWidth()
        .background(AccentContainer, shape)
        .border(1.dp, LineTone, shape)
        .semantics { liveRegion = LiveRegionMode.Polite }
    if (compact) {
        Row(
            modifier = base.padding(horizontal = Space.s4, vertical = Space.s3),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(Space.s3),
        ) {
            xu()
            Column(modifier = Modifier.weight(1f)) { words(TextAlign.Start) }
        }
    } else {
        Column(
            modifier = base.padding(Space.s5),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(Space.s2),
        ) {
            xu()
            words(TextAlign.Center)
            if (action != null) {
                Spacer(Modifier.height(Space.s1))
                action()
            }
        }
    }
}
