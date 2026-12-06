package com.macksie.app.ui.play
import com.macksie.app.ui.theme.MacksieTextButton

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.TabletPanel
import com.macksie.app.ui.theme.VioletPale
import com.macksie.app.wall.KartAnswer
import com.macksie.app.wall.WallRepository
import com.macksie.app.wall.WallWords

/**
 * THE KINGDOM KART BOARD (Kit Wall W1): the racing game's
 * board, read from the game server through the home Core —
 * every night, every race, and every winner the server
 * saw, newest first. The board keeps only what the server
 * saw at the finish line: no standings are invented here.
 * A node with no board answers with its unlit sentence,
 * which stands as the face whole; a stopped road shows the
 * refusal sentence whole.
 */
@Composable
fun KartBoardScreen(
    wallRepository: WallRepository,
    onBack: () -> Unit,
) {
    var answer by remember { mutableStateOf<KartAnswer?>(null) }
    var refusal by remember { mutableStateOf<String?>(null) }
    var loaded by remember { mutableStateOf(false) }

    LaunchedEffect(Unit) {
        runCatching { wallRepository.kartBoard() }.fold(
            onSuccess = { answer = it },
            onFailure = { refusal = it.message ?: "The road is closed just now." },
        )
        loaded = true
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(horizontal = 24.dp, vertical = 16.dp),
    ) {
        MacksieTextButton(onClick = onBack) { Text("‹ THE BUTTERFLY", color = VioletPale) }

        val stopped = refusal
        if (stopped != null) {
            Text(stopped, style = MaterialTheme.typography.bodyLarge, color = GoldPale)
            return@Column
        }

        when (val standing = answer) {
            is KartAnswer.Unlit -> {
                // The unlit sentence stands as the face, whole.
                Text(
                    standing.sentence,
                    style = MaterialTheme.typography.bodyLarge,
                    color = GoldPale,
                )
                return@Column
            }
            is KartAnswer.Board -> {
                Text(
                    "KINGDOM KART",
                    style = MaterialTheme.typography.titleLarge,
                    color = GoldPale,
                )
                Spacer(Modifier.height(8.dp))
                Text(
                    WallWords.KART_HEAD_SENTENCE,
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                )
                Spacer(Modifier.height(16.dp))
                if (!loaded) {
                    Text(
                        "On the road…",
                        style = MaterialTheme.typography.bodyMedium,
                        color = VioletPale,
                    )
                    return@Column
                }
                val nights = WallWords.nightsNewestFirst(standing.nights)
                LazyColumn(
                    modifier = Modifier.weight(1f),
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    items(nights, key = { it.id.ifBlank { it.date } }) { night ->
                        TabletPanel(modifier = Modifier.fillMaxWidth()) {
                            Text(
                                night.date,
                                style = MaterialTheme.typography.titleMedium,
                                color = GoldPale,
                            )
                            Spacer(Modifier.height(4.dp))
                            Text(
                                WallWords.raceCountWords(night.raceCount),
                                style = MaterialTheme.typography.bodyMedium,
                                color = VioletPale,
                            )
                            Text(
                                WallWords.winnerWords(night.winner),
                                style = MaterialTheme.typography.bodyMedium,
                                color = VioletPale,
                            )
                            for (row in night.standings) {
                                val line = WallWords.standingWords(row)
                                if (line.isNotBlank()) {
                                    Text(
                                        line,
                                        style = MaterialTheme.typography.bodyMedium,
                                        color = VioletPale,
                                    )
                                }
                            }
                        }
                    }
                    if (WallWords.boardIsEmpty(standing.nights)) {
                        item {
                            Text(
                                WallWords.KART_EMPTY_SENTENCE,
                                style = MaterialTheme.typography.bodyMedium,
                                color = VioletPale,
                            )
                        }
                    }
                }
            }
            null -> {
                Text(
                    "On the road…",
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                )
            }
        }
    }
}
