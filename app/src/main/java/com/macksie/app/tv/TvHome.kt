package com.macksie.app.tv

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.unit.dp
import com.macksie.app.ui.butterfly.ButterflyCentreSpec
import com.macksie.app.ui.butterfly.drawCentreXu

/** The one-line job of each room, in plain words. */
fun TvRoom.job(): String = when (this) {
    TvRoom.AERIAL -> "Your own TV channels"
    TvRoom.PHOTOS -> "Pictures from your nodes"
    TvRoom.FILES -> "Files from your nodes"
    TvRoom.IVY -> "Short videos"
    TvRoom.HARP -> "Music and podcasts"
    TvRoom.USB -> "Drives plugged into this TV"
    else -> ""
}

/**
 * The TV home: the Via Lactea butterfly at the centre-left, six big tiles
 * on the right, one job each. Focus starts on the first tile; the D-pad
 * moves by [TvNav.move] and OK opens.
 */
@Composable
fun TvHome(
    who: String,
    memberName: String?,
    kept: Boolean,
    onOpen: (TvRoom) -> Unit,
    modifier: Modifier = Modifier,
) {
    val tiles = TvNav.homeTiles
    val requesters = remember { List(tiles.size + 1) { FocusRequester() } }
    // The seventh stop is the account button (Keep / Sign in), below the grid.
    val accountIndex = tiles.size
    val hasAccountRow = memberName == null || !kept
    LaunchedEffect(Unit) { requesters[0].requestFocus() }

    fun go(from: Int, direction: TvNav.Key): Boolean {
        val target = if (from == accountIndex) {
            if (direction == TvNav.Key.UP) tiles.size - TvNav.HOME_COLUMNS else from
        } else if (direction == TvNav.Key.DOWN && hasAccountRow && from + TvNav.HOME_COLUMNS >= tiles.size) {
            accountIndex
        } else {
            TvNav.move(from, direction, tiles.size, TvNav.HOME_COLUMNS)
        }
        if (target == from) return false
        requesters[target].requestFocus()
        return true
    }

    fun Modifier.dpad(index: Int): Modifier = onPreviewKeyEvent { event ->
        if (event.type != KeyEventType.KeyDown) return@onPreviewKeyEvent false
        when (event.key) {
            Key.DirectionUp -> go(index, TvNav.Key.UP)
            Key.DirectionDown -> go(index, TvNav.Key.DOWN)
            Key.DirectionLeft -> go(index, TvNav.Key.LEFT)
            Key.DirectionRight -> go(index, TvNav.Key.RIGHT)
            else -> false
        }
    }

    Row(modifier = modifier.fillMaxSize().padding(horizontal = 64.dp, vertical = 48.dp)) {
        Column(
            modifier = Modifier.weight(0.38f).fillMaxHeight(),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.Center,
        ) {
            Canvas(modifier = Modifier.size(220.dp)) {
                drawCentreXu(
                    centre = Offset(size.width / 2f, size.height * 0.54f),
                    radius = size.width / ButterflyCentreSpec.XU_WIDTH_PER_RADIUS,
                    alpha = 1f,
                )
            }
            Spacer(Modifier.height(16.dp))
            Text("Macksie", style = TvType.Huge)
            Spacer(Modifier.height(8.dp))
            Text(who, style = TvType.Quiet)
        }
        Column(modifier = Modifier.weight(0.62f).fillMaxHeight(), verticalArrangement = Arrangement.Center) {
            tiles.chunked(TvNav.HOME_COLUMNS).forEachIndexed { rowIndex, rowTiles ->
                Row(horizontalArrangement = Arrangement.spacedBy(24.dp), modifier = Modifier.fillMaxWidth()) {
                    rowTiles.forEachIndexed { colIndex, room ->
                        val index = rowIndex * TvNav.HOME_COLUMNS + colIndex
                        TvTarget(
                            onClick = { onOpen(room) },
                            requester = requesters[index],
                            modifier = Modifier.weight(1f).height(170.dp).dpad(index),
                        ) {
                            Column {
                                Text(room.title, style = TvType.Title)
                                Spacer(Modifier.height(6.dp))
                                Text(room.job(), style = TvType.Body)
                            }
                        }
                    }
                }
                Spacer(Modifier.height(24.dp))
            }
            if (hasAccountRow) {
                Row(horizontalArrangement = Arrangement.spacedBy(24.dp)) {
                    if (memberName == null) {
                        TvButton(
                            "Sign in to reach your nodes",
                            onClick = { onOpen(TvRoom.SIGN_IN) },
                            requester = requesters[accountIndex],
                            modifier = Modifier.dpad(accountIndex),
                        )
                    }
                    if (!kept) {
                        TvButton(
                            "Keep your account (name + password)",
                            onClick = { onOpen(TvRoom.KEEP) },
                            requester = if (memberName == null) null else requesters[accountIndex],
                            modifier = Modifier.dpad(accountIndex),
                        )
                    }
                }
            }
        }
    }
}
