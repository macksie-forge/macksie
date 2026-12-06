package com.macksie.app.ui.player
import com.macksie.app.ui.theme.MacksieButton
import com.macksie.app.ui.theme.MacksieSecondaryButton

import android.view.ViewGroup
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Slider
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.media3.ui.PlayerView
import com.macksie.app.player.PlayerHost

/**
 * The player's face (completion item (b)): a dock at the foot of
 * the butterfly, standing whenever something plays — the stone,
 * the song, the episode, the channel. A bar with the name and the
 * hands (play/pause, stop, open), and — for pictures — a panel
 * that opens the moving image itself. Live things carry no seek
 * bar (there is nowhere to seek to); kept things do, with the
 * clock at both ends.
 */
@Composable
fun PlayerDock(host: PlayerHost, modifier: Modifier = Modifier) {
    val state by host.state.collectAsState()
    val now = state.now ?: return
    var open by remember { mutableStateOf(false) }
    val showVideo = open && now.kind != PlayerHost.Kind.AUDIO

    Surface(
        modifier = modifier.fillMaxWidth(),
        color = MaterialTheme.colorScheme.surfaceVariant,
        shape = RoundedCornerShape(topStart = 16.dp, topEnd = 16.dp),
        shadowElevation = 6.dp,
    ) {
        Column(modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp)) {
            if (showVideo) {
                AndroidView(
                    factory = { context ->
                        PlayerView(context).apply {
                            layoutParams = ViewGroup.LayoutParams(
                                ViewGroup.LayoutParams.MATCH_PARENT,
                                ViewGroup.LayoutParams.WRAP_CONTENT,
                            )
                            useController = false
                            this.player = host.player
                        }
                    },
                    update = { view -> if (view.player != host.player) view.player = host.player },
                    onRelease = { view -> view.player = null },
                    modifier = Modifier
                        .fillMaxWidth()
                        .aspectRatio(16f / 9f)
                        .clip(RoundedCornerShape(10.dp))
                        .background(MaterialTheme.colorScheme.surface),
                )
            }
            Row(
                modifier = Modifier.fillMaxWidth().padding(top = 6.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = when (now.kind) {
                            PlayerHost.Kind.AUDIO -> "♫ ${now.title}"
                            PlayerHost.Kind.LIVE -> "❧ ${now.title} · LIVE"
                            PlayerHost.Kind.VIDEO -> "❧ ${now.title}"
                        },
                        style = MaterialTheme.typography.titleSmall,
                        maxLines = 1,
                    )
                    if (now.subtitle.isNotBlank()) {
                        Text(
                            text = now.subtitle,
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            maxLines = 1,
                        )
                    }
                }
                if (now.kind != PlayerHost.Kind.AUDIO) {
                    MacksieSecondaryButton(onClick = { open = !open }) {
                        Text(if (open) "Hide" else "Watch")
                    }
                }
                MacksieButton(onClick = { host.toggle() }) {
                    Text(if (state.playing) "❚❚ Pause" else "▶ Play")
                }
                MacksieSecondaryButton(onClick = { host.stop() }) {
                    Text("■ Stop")
                }
            }
            if (!now.live && state.durationMs > 0) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Text(
                        text = clock(state.positionMs),
                        style = MaterialTheme.typography.bodySmall,
                    )
                    Slider(
                        value = state.positionMs.toFloat(),
                        onValueChange = { host.seekTo(it.toLong()) },
                        valueRange = 0f..state.durationMs.toFloat(),
                        modifier = Modifier.weight(1f),
                    )
                    Text(
                        text = clock(state.durationMs),
                        style = MaterialTheme.typography.bodySmall,
                    )
                }
            }
            state.error?.let { error ->
                Text(
                    text = error,
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.error,
                    modifier = Modifier.padding(top = 4.dp),
                )
            }
        }
    }
}

private fun clock(ms: Long): String {
    val totalSec = ms / 1000
    val hours = totalSec / 3600
    val minutes = (totalSec % 3600) / 60
    val seconds = totalSec % 60
    return if (hours > 0) {
        "%d:%02d:%02d".format(hours, minutes, seconds)
    } else {
        "%d:%02d".format(minutes, seconds)
    }
}
