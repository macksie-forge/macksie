package com.macksie.app.ui.launcher

import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.size
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.core.graphics.drawable.toBitmap
import com.macksie.app.ui.butterfly.ButterflyLayout
import com.macksie.app.ui.theme.GoldBright
import com.macksie.app.ui.theme.GoldPale
import kotlin.math.roundToInt

/**
 * The pinned apps' faces on the member's butterfly (Launcher
 * Slice C): an overlay standing exactly over the grid, drawing
 * each pinned app's own icon at its space's centre — the grid
 * itself veils the space's number to a corner (the `veiled` set),
 * and the icon wears a small gold corner mark (↗) so an outside
 * app never masquerades as a Macksie door (the plan's safeguard).
 *
 * Pure presentation: taps are the grid's own (the home screen
 * launches the pinned app when a veiled space is touched). An
 * app the phone no longer holds shows a dim ▩ — the pin stands
 * in the account until the member strikes it; nothing here
 * pretends the app is still there.
 */
@Composable
fun PinOverlay(pins: Map<Int, String>, modifier: Modifier = Modifier) {
    if (pins.isEmpty()) return
    val context = LocalContext.current
    val density = LocalDensity.current
    var sizePx by remember { mutableStateOf(IntSize.Zero) }
    Box(modifier = modifier.onSizeChanged { sizePx = it }) {
        if (sizePx.width <= 0 || sizePx.height <= 0) return@Box
        val geometry = Size(sizePx.width.toFloat(), sizePx.height.toFloat())
        val radius = ButterflyLayout.hexRadius(geometry)
        val iconSidePx = radius * 0.95f
        val iconDp = with(density) { iconSidePx.toDp() }
        for ((space, pkg) in pins) {
            val centre = ButterflyLayout.cellCentre(space, geometry) ?: continue
            val icon = remember(pkg) {
                runCatching {
                    context.packageManager.getApplicationIcon(pkg)
                        .toBitmap(96, 96)
                        .asImageBitmap()
                }.getOrNull()
            }
            Box(
                modifier = Modifier
                    .offset {
                        IntOffset(
                            (centre.x - iconSidePx / 2f).roundToInt(),
                            (centre.y - iconSidePx / 2f).roundToInt(),
                        )
                    }
                    .size(iconDp),
            ) {
                if (icon != null) {
                    Image(
                        bitmap = icon,
                        contentDescription = pkg,
                        modifier = Modifier.fillMaxSize(),
                    )
                } else {
                    Text(
                        "▩",
                        style = MaterialTheme.typography.titleLarge,
                        color = GoldPale,
                        modifier = Modifier.align(Alignment.Center),
                    )
                }
                // The corner mark: an outside app, named as one.
                Text(
                    "↗",
                    style = MaterialTheme.typography.labelSmall,
                    color = GoldBright,
                    modifier = Modifier.align(Alignment.BottomEnd),
                )
                // The space's number, kept small in the corner —
                // the space is still the space.
                Text(
                    space.toString(),
                    style = MaterialTheme.typography.labelSmall,
                    color = GoldPale,
                    modifier = Modifier.align(Alignment.TopStart),
                )
            }
        }
    }
}
