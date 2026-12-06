package com.macksie.app.ui.butterfly
import com.macksie.app.ui.theme.MacksieButton

import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.macksie.app.player.PlayerHost
import com.macksie.app.ui.theme.Starlight
import java.io.File

/**
 * A voice note inside its glass bubble: who spoke, that it is a
 * recording and how heavy it is, and one button — Hear.
 *
 * Playback rides the house player (item (c) §1b): the note's
 * cached file is handed to [PlayerHost], the app's ONE player, so
 * a second note starting hushes the first, a song hushes a note,
 * and leaving the thread hushes whatever this bubble started.
 * The first hearing fetches the bytes home (through
 * [onNeedMedia]); after that the note plays from the phone.
 */
@Composable
fun VoiceNoteBubble(
    fromLabel: String,
    sizeBytes: Long?,
    localPath: String?,
    playerHost: PlayerHost,
    onNeedMedia: () -> Unit,
) {
    val hostState by playerHost.state.collectAsState()
    // This note is the house's current sound when its own path
    // rides as the subtitle of what's playing.
    val mine = localPath != null && hostState.now?.subtitle == localPath
    val playing = mine && hostState.playing
    var awaiting by remember { mutableStateOf(false) }

    fun play(path: String) {
        playerHost.playFile(File(path), "Voice note", path)
    }

    // The fetch this bubble asked for has come home: speak.
    LaunchedEffect(localPath) {
        if (awaiting && localPath != null) {
            awaiting = false
            play(localPath)
        }
    }
    // Leaving the thread hushes the note this bubble started.
    DisposableEffect(localPath) {
        onDispose {
            if (localPath != null && playerHost.state.value.now?.subtitle == localPath) {
                playerHost.stop()
            }
        }
    }

    Row(
        verticalAlignment = Alignment.CenterVertically,
        modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp),
    ) {
        MacksieButton(onClick = {
            when {
                playing -> playerHost.toggle()
                mine && localPath != null -> playerHost.toggle()
                localPath != null -> play(localPath)
                else -> {
                    awaiting = true
                    onNeedMedia()
                }
            }
        }) {
            Text(if (playing) "Hush" else "Hear")
        }
        Spacer(Modifier.width(10.dp))
        Text(
            buildString {
                append(fromLabel)
                append(" · Voice note")
                if (sizeBytes != null) append(" · ${(sizeBytes + 1023) / 1024} KB")
                if (localPath == null) append(" · at home")
            },
            style = MaterialTheme.typography.bodyMedium,
            color = Starlight,
        )
    }
}
