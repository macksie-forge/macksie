package com.macksie.app.ui.saves
import com.macksie.app.ui.theme.MacksieButton
import com.macksie.app.ui.theme.MacksieTextButton
import com.macksie.app.ui.theme.MacksieSecondaryButton

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import com.macksie.app.MacksieApp
import com.macksie.app.saves.MultiplayerStatus
import com.macksie.app.saves.SaveBackup
import com.macksie.app.saves.SaveGame
import com.macksie.app.saves.SaveStatus
import com.macksie.app.saves.SavesRepository
import com.macksie.app.saves.SavesWords
import com.macksie.app.ui.theme.TextPrimary
import com.macksie.app.ui.theme.TextSecondary
import kotlinx.coroutines.launch

/**
 * GAME SAVES — the member's wired games, at the Play door.
 * Per game: the newest synced progress in plain words, a Sync now
 * button, the older saves kept for them with a put-back button
 * that asks first, and — for Mario Kart 8 — the multiplayer
 * section: split-screen in plain words, then the Pretendo road
 * with its live checked state. Nothing here claims a race works.
 */
@Composable
fun SavesScreen(onBack: () -> Unit) {
    val app = LocalContext.current.applicationContext as MacksieApp
    SavesFace(repository = app.savesRepository, onBack = onBack)
}

@Composable
fun SavesFace(repository: SavesRepository, onBack: () -> Unit, modifier: Modifier = Modifier) {
    val scope = rememberCoroutineScope()
    var attempt by remember { mutableIntStateOf(0) }
    var games by remember { mutableStateOf<List<SaveGame>?>(null) }
    var statuses by remember { mutableStateOf<List<SaveStatus>>(emptyList()) }
    var backupsByGame by remember { mutableStateOf<Map<String, List<SaveBackup>>>(emptyMap()) }
    var multiplayer by remember { mutableStateOf<MultiplayerStatus?>(null) }
    var failed by remember { mutableStateOf(false) }
    var note by remember { mutableStateOf<String?>(null) }
    var pendingRestore by remember { mutableStateOf<Pair<String, String>?>(null) }
    var pretendoDone by remember { mutableStateOf(false) }

    LaunchedEffect(attempt) {
        failed = false
        games = null
        runCatching {
            val readGames = repository.games()
            val readStatuses = repository.status()
            val readBackups = readGames.associate { it.id to repository.backups(it.id) }
            val readMultiplayer = repository.multiplayer()
            games = readGames; statuses = readStatuses
            backupsByGame = readBackups; multiplayer = readMultiplayer
        }.onFailure { failed = true }
    }

    Column(
        modifier = modifier.fillMaxSize().verticalScroll(rememberScrollState())
            .padding(horizontal = 24.dp, vertical = 16.dp),
    ) {
        MacksieTextButton(onClick = onBack) { Text("‹ Back") }
        Text(SavesWords.TITLE, style = MaterialTheme.typography.titleLarge, color = TextPrimary)
        Spacer(Modifier.height(4.dp))
        Text(SavesWords.INTRO, style = MaterialTheme.typography.bodyMedium, color = TextSecondary)
        Spacer(Modifier.height(16.dp))
        note?.let {
            Text(it, style = MaterialTheme.typography.bodyMedium, color = TextPrimary)
            Spacer(Modifier.height(12.dp))
        }
        when {
            failed -> Column {
                Text(SavesWords.LOAD_FAILED, style = MaterialTheme.typography.bodyMedium, color = TextSecondary)
                Spacer(Modifier.height(8.dp))
                MacksieButton(onClick = { attempt++ }) { Text(SavesWords.TRY_AGAIN) }
            }
            games == null -> Text("Reading your game saves…", style = MaterialTheme.typography.bodyMedium, color = TextSecondary)
            else -> {
                games!!.forEach { game ->
                    val status = statuses.firstOrNull { it.gameId == game.id }
                    GameCard(
                        game = game, status = status,
                        onSyncNow = {
                            scope.launch {
                                note = runCatching { repository.syncNow() }.getOrNull()
                                attempt++
                            }
                        },
                    )
                    Spacer(Modifier.height(16.dp))
                    BackupsSection(
                        backups = backupsByGame[game.id] ?: emptyList(),
                        onRestore = { backupId -> pendingRestore = game.id to backupId },
                    )
                    Spacer(Modifier.height(16.dp))
                }
                multiplayer?.let { mp ->
                    MultiplayerSection(
                        status = mp, pretendoDone = pretendoDone,
                        onSelectPretendo = {
                            scope.launch {
                                runCatching { repository.selectPretendo() }
                                    .onSuccess { multiplayer = it; pretendoDone = true }
                            }
                        },
                    )
                }
            }
        }
    }

    pendingRestore?.let { (gameId, backupId) ->
        AlertDialog(
            onDismissRequest = { pendingRestore = null },
            title = { Text(SavesWords.RESTORE_BUTTON) },
            text = { Text(SavesWords.RESTORE_CONFIRM) },
            confirmButton = {
                MacksieButton(onClick = {
                    pendingRestore = null
                    scope.launch {
                        runCatching { repository.restore(gameId, backupId) }
                            .onSuccess { note = SavesWords.RESTORED; attempt++ }
                    }
                }) { Text(SavesWords.RESTORE_BUTTON) }
            },
            dismissButton = {
                MacksieTextButton(onClick = { pendingRestore = null }) { Text("Cancel") }
            },
        )
    }
}

@Composable
private fun GameCard(game: SaveGame, status: SaveStatus?, onSyncNow: () -> Unit) {
    Column(modifier = Modifier.fillMaxWidth()) {
        Text(game.name, style = MaterialTheme.typography.titleMedium, color = TextPrimary)
        if (game.platform.isNotBlank()) {
            Text(game.platform, style = MaterialTheme.typography.bodySmall, color = TextSecondary)
        }
        Spacer(Modifier.height(4.dp))
        if (status?.hasSave == true) {
            Text(SavesWords.savedWords(status), style = MaterialTheme.typography.bodyMedium, color = TextSecondary)
        } else {
            Text(SavesWords.noSaveWords(game.name), style = MaterialTheme.typography.bodyMedium, color = TextSecondary)
        }
        Spacer(Modifier.height(8.dp))
        MacksieButton(onClick = onSyncNow) { Text(SavesWords.SYNC_NOW) }
    }
}

@Composable
private fun BackupsSection(backups: List<SaveBackup>, onRestore: (String) -> Unit) {
    Text(SavesWords.BACKUPS_HEADING, style = MaterialTheme.typography.titleMedium, color = TextPrimary)
    Spacer(Modifier.height(4.dp))
    if (backups.isEmpty()) {
        Text(SavesWords.NO_BACKUPS, style = MaterialTheme.typography.bodyMedium, color = TextSecondary)
        return
    }
    backups.forEach { backup ->
        Column(modifier = Modifier.fillMaxWidth().padding(vertical = 6.dp)) {
            Text(SavesWords.backupWords(backup), style = MaterialTheme.typography.bodyMedium, color = TextSecondary)
            Spacer(Modifier.height(4.dp))
            MacksieSecondaryButton(onClick = { onRestore(backup.id) }) { Text(SavesWords.RESTORE_BUTTON) }
        }
    }
}

@Composable
private fun MultiplayerSection(status: MultiplayerStatus, pretendoDone: Boolean, onSelectPretendo: () -> Unit) {
    Text(SavesWords.MULTIPLAYER_HEADING, style = MaterialTheme.typography.titleMedium, color = TextPrimary)
    Spacer(Modifier.height(4.dp))
    Text(SavesWords.SPLIT_SCREEN, style = MaterialTheme.typography.bodyMedium, color = TextSecondary)
    Spacer(Modifier.height(8.dp))
    Text(SavesWords.PRETENDO_EXPLAINER, style = MaterialTheme.typography.bodyMedium, color = TextSecondary)
    Spacer(Modifier.height(8.dp))
    if (pretendoDone) {
        Text(SavesWords.PRETENDO_SELECTED, style = MaterialTheme.typography.bodyMedium, color = TextPrimary)
    } else {
        Text(SavesWords.multiplayerWords(status), style = MaterialTheme.typography.bodyMedium, color = TextSecondary)
        if (status.setupState == "needs_pretendo_selected") {
            Spacer(Modifier.height(8.dp))
            MacksieButton(onClick = onSelectPretendo) { Text(SavesWords.SELECT_PRETENDO) }
        }
    }
}
