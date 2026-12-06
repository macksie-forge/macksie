package com.macksie.app.ui.wall
import com.macksie.app.ui.theme.MacksieButton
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
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.macksie.app.ui.theme.GoldBright
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.TabletPanel
import com.macksie.app.ui.theme.VioletPale
import com.macksie.app.wall.WallKit
import com.macksie.app.wall.WallRepository
import com.macksie.app.wall.WallShelf
import com.macksie.app.wall.WallWords
import kotlinx.coroutines.launch

/**
 * THE WALL (space 17's second door, Kit Wall W1): the
 * kingdom's own app store — the shelf of kits, each with
 * its maker's label whole, a REMOVE for what stands on the
 * butterfly and a TAKE for what rests. The head sentence
 * and the foot sentence stand verbatim. A stopped road
 * shows the Core's refusal sentence whole — never invented
 * shelf content.
 *
 * Family accounts never reach this face: space 17 is
 * ABSENT in the family version, and no kid path leads here.
 */
@Composable
fun WallScreen(
    wallRepository: WallRepository,
    onBack: () -> Unit,
    focusKit: String? = null,
) {
    val scope = rememberCoroutineScope()
    var shelf by remember { mutableStateOf<WallShelf?>(null) }
    var refusal by remember { mutableStateOf<String?>(null) }
    var note by remember { mutableStateOf<String?>(null) }
    var loaded by remember { mutableStateOf(false) }

    fun load() {
        scope.launch {
            runCatching { wallRepository.shelf() }.fold(
                onSuccess = { shelf = it },
                onFailure = { refusal = it.message ?: "The road is closed just now." },
            )
            loaded = true
        }
    }
    LaunchedEffect(Unit) { load() }

    fun act(block: suspend () -> Set<String>) {
        scope.launch {
            runCatching { block() }.fold(
                onSuccess = { answer ->
                    val current = shelf
                    if (current != null) shelf = current.copy(installed = answer)
                },
                onFailure = { note = it.message ?: "The road is closed just now." },
            )
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(horizontal = 24.dp, vertical = 16.dp),
    ) {
        MacksieTextButton(onClick = onBack) { Text("‹ THE BUTTERFLY", color = VioletPale) }

        val stopped = refusal
        if (stopped != null) {
            // A stopped road: the Core's sentence whole,
            // and no shelf invented under it.
            Text(stopped, style = MaterialTheme.typography.bodyLarge, color = GoldPale)
            return@Column
        }

        Text(
            "THE WALL",
            style = MaterialTheme.typography.titleLarge,
            color = GoldPale,
        )
        Spacer(Modifier.height(8.dp))
        Text(
            WallWords.HEAD_SENTENCE,
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        note?.let { spoken ->
            Spacer(Modifier.height(10.dp))
            Text(spoken, style = MaterialTheme.typography.bodyMedium, color = GoldBright)
        }
        Spacer(Modifier.height(16.dp))

        val standing = shelf
        if (!loaded || standing == null) {
            Text(
                "On the road…",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
            return@Column
        }

        // The shelf: newest first — and a kit the member was
        // sent to (a shelf's TAKE) stands first of all.
        val ordered = WallWords.kitsNewestFirst(standing.kits).let { sorted ->
            val focused = sorted.firstOrNull { it.id == focusKit }
            if (focused == null) sorted else listOf(focused) + (sorted - focused)
        }
        LazyColumn(
            modifier = Modifier.weight(1f),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            items(ordered, key = { it.id }) { kit ->
                KitCard(
                    kit = kit,
                    installed = kit.id in standing.installed,
                    onTake = { act { wallRepository.install(kit.id) } },
                    onRemove = { act { wallRepository.remove(kit.id) } },
                )
            }
            item {
                Text(
                    WallWords.FOOT_SENTENCE,
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                )
            }
        }
    }
}

/** One kit's card: its name and version, its tier in its own
 *  words, its openness, its price as written, and its label
 *  whole — then the one act that fits its standing. */
@Composable
private fun KitCard(
    kit: WallKit,
    installed: Boolean,
    onTake: () -> Unit,
    onRemove: () -> Unit,
) {
    TabletPanel(modifier = Modifier.fillMaxWidth()) {
        Text(
            WallWords.titleWords(kit),
            style = MaterialTheme.typography.titleMedium,
            color = GoldPale,
        )
        Spacer(Modifier.height(4.dp))
        Text(kit.tierWords, style = MaterialTheme.typography.bodyMedium, color = VioletPale)
        if (kit.open) {
            Spacer(Modifier.height(4.dp))
            Text(
                WallWords.OPEN_SENTENCE,
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
        }
        if (kit.price.isNotBlank()) {
            Spacer(Modifier.height(4.dp))
            Text(kit.price, style = MaterialTheme.typography.bodyMedium, color = VioletPale)
        }
        for (line in kit.label.does) {
            Spacer(Modifier.height(4.dp))
            Text(line, style = MaterialTheme.typography.bodyMedium, color = VioletPale)
        }
        Spacer(Modifier.height(8.dp))
        Text("It asks:", style = MaterialTheme.typography.bodyMedium, color = GoldPale)
        if (kit.label.permissions.isEmpty()) {
            Text(
                WallWords.ASKS_NOTHING,
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
        } else {
            for (permission in kit.label.permissions) {
                Text(
                    WallWords.permissionWords(permission),
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                )
            }
        }
        Spacer(Modifier.height(4.dp))
        Text(
            "It talks to: " + kit.label.talks,
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        Text(
            "It keeps: " + kit.label.keeps,
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        Text(kit.label.updates, style = MaterialTheme.typography.bodyMedium, color = VioletPale)
        Text(kit.label.uninstall, style = MaterialTheme.typography.bodyMedium, color = VioletPale)
        Spacer(Modifier.height(12.dp))
        if (installed) {
            MacksieButton(onClick = onRemove) { Text("REMOVE") }
        } else {
            MacksieButton(onClick = onTake) { Text("TAKE") }
        }
    }
}

/**
 * The shelf that stands where a room's door would stand
 * when its kit is not on the butterfly (§2.2): the room's
 * name dimmed, the resting line, and a TAKE that opens the
 * Wall at that kit.
 */
@Composable
fun WallShelfDoor(
    roomName: String,
    shelfLine: String,
    onTake: () -> Unit,
) {
    Text(
        roomName,
        style = MaterialTheme.typography.bodyMedium,
        color = VioletPale.copy(alpha = 0.45f),
    )
    Spacer(Modifier.height(4.dp))
    Text(shelfLine, style = MaterialTheme.typography.bodyMedium, color = VioletPale)
    Spacer(Modifier.height(8.dp))
    MacksieButton(onClick = onTake) { Text("TAKE") }
}
