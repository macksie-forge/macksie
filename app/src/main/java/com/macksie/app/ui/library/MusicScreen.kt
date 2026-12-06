package com.macksie.app.ui.library
import com.macksie.app.ui.theme.MacksieButton
import com.macksie.app.ui.theme.MacksieTextButton
import com.macksie.app.ui.theme.MacksieSecondaryButton

import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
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
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import com.macksie.app.library.LibraryEntry
import com.macksie.app.library.LibraryRepository
import com.macksie.app.library.LibraryWords
import com.macksie.app.player.PlayerHost
import com.macksie.app.ui.theme.GardenPrimaryButton
import com.macksie.app.ui.theme.GoldBright
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.Starlight
import com.macksie.app.ui.theme.TabletPanel
import com.macksie.app.ui.theme.VioletPale
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File

private enum class MusicFace { TREE, ADD }

/**
 * MUSIC — the house library's third shelf, standing beside
 * PHOTOS and FILES in the same idiom. THE TREE browses the
 * music shelf folder by folder; a song this phone can sing
 * (mp3, m4a, flac, ogg, opus, wav) carries a PLAY that fetches
 * its bytes home and hands them to the house player — the
 * voice notes' own road. A WMA song lists and browses like
 * any other but wears NO play control: Android cannot decode
 * that shape, so the face says so in plain words instead of
 * offering a button that would fail in silence. ADD carries a
 * phone song home to the folder the member stands in (or the
 * Inbox at the root). An unlit shelf speaks honestly.
 */
@Composable
fun MusicScreen(
    libraryRepository: LibraryRepository,
    playerHost: PlayerHost,
    onBack: () -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var face by remember { mutableStateOf(MusicFace.TREE) }
    var lit by remember { mutableStateOf<Boolean?>(null) }
    var folder by remember { mutableStateOf("") }
    var entries by remember { mutableStateOf<List<LibraryEntry>>(emptyList()) }
    var chosen by remember { mutableStateOf<LibraryEntry?>(null) }
    var note by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }

    fun loadFolder(path: String) {
        folder = path
        scope.launch {
            runCatching { libraryRepository.summary() }
                .onSuccess { lit = it.music.lit }
            runCatching { libraryRepository.music(path) }
                .onSuccess { (items, _) -> entries = items }
                .onFailure { note = it.message }
        }
    }
    LaunchedEffect(Unit) { loadFolder("") }

    fun play(entry: LibraryEntry) {
        busy = true
        scope.launch {
            val result = runCatching {
                val bytes = libraryRepository.bytes("music", entry.path)
                withContext(Dispatchers.IO) {
                    val dir = File(context.cacheDir, "music").apply { mkdirs() }
                    val file = File(
                        dir,
                        "track-${entry.path.hashCode().toUInt().toString(16)}." +
                            LibraryWords.musicExtension(entry.name).ifBlank { "audio" },
                    )
                    file.writeBytes(bytes)
                    file
                }
            }
            busy = false
            result.fold(
                onSuccess = { file ->
                    playerHost.playFile(file, entry.name, file.absolutePath)
                    note = "Playing ${entry.name}."
                },
                onFailure = { note = it.message },
            )
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(horizontal = 24.dp, vertical = 16.dp),
    ) {
        Row(modifier = Modifier.fillMaxWidth()) {
            MacksieTextButton(onClick = onBack) { Text("‹ THE BUTTERFLY", color = VioletPale) }
        }
        Text("♪ MUSIC", style = MaterialTheme.typography.titleLarge, color = GoldPale)
        Spacer(Modifier.height(8.dp))
        Text(
            "The house's music — the same songs your computers keep, folder by folder. " +
                "What you add lands in the house and rides the sync onward.",
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        Spacer(Modifier.height(16.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            if (face == MusicFace.TREE) {
                MacksieButton(onClick = { face = MusicFace.TREE }) { Text("THE TREE") }
            } else {
                MacksieSecondaryButton(onClick = { face = MusicFace.TREE }) { Text("THE TREE") }
            }
            if (face == MusicFace.ADD) {
                MacksieButton(onClick = { face = MusicFace.ADD }) { Text("ADD") }
            } else {
                MacksieSecondaryButton(onClick = { face = MusicFace.ADD }) { Text("ADD") }
            }
        }
        note?.let { spoken ->
            Spacer(Modifier.height(10.dp))
            Text(spoken, style = MaterialTheme.typography.bodyMedium, color = GoldBright)
        }
        Spacer(Modifier.height(16.dp))

        when (face) {
            MusicFace.TREE -> {
                if (lit == false) {
                    TabletPanel(modifier = Modifier.fillMaxWidth()) {
                        Text(
                            "This shelf is not set on this house yet. The music folder has no " +
                                "place in this node's keeping — when the house sets it, the room lights.",
                            style = MaterialTheme.typography.bodyMedium,
                            color = VioletPale,
                        )
                    }
                } else {
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        if (folder.isNotBlank()) {
                            MacksieSecondaryButton(onClick = {
                                loadFolder(folder.substringBeforeLast('/', ""))
                            }) { Text("‹ UP") }
                        }
                        Text(
                            if (folder.isBlank()) "The root of the tree" else folder,
                            style = MaterialTheme.typography.bodyMedium,
                            color = GoldPale,
                            modifier = Modifier.padding(top = 10.dp),
                        )
                    }
                    Spacer(Modifier.height(10.dp))
                    val picked = chosen
                    if (picked != null && !picked.folder) {
                        TabletPanel(modifier = Modifier.fillMaxWidth()) {
                            Text(picked.name, style = MaterialTheme.typography.titleMedium, color = GoldBright)
                            Text(
                                "${LibraryWords.kindWords(picked.kind)} · ${LibraryWords.sizeWords(picked.size)}" +
                                    (LibraryWords.dateWords(picked.modified).takeIf { it.isNotBlank() }
                                        ?.let { " · $it" } ?: "") +
                                    "\n${picked.path}",
                                style = MaterialTheme.typography.bodySmall,
                                color = VioletPale,
                            )
                            val unplayable = LibraryWords.musicUnplayableWords(picked)
                            if (unplayable != null) {
                                Spacer(Modifier.height(10.dp))
                                Text(
                                    unplayable,
                                    style = MaterialTheme.typography.bodyMedium,
                                    color = GoldBright,
                                )
                            } else if (LibraryWords.musicPlayable(picked)) {
                                Spacer(Modifier.height(10.dp))
                                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                    MacksieButton(
                                        enabled = !busy,
                                        onClick = { play(picked) },
                                    ) { Text(if (busy) "FETCHING…" else "PLAY") }
                                    MacksieSecondaryButton(onClick = { chosen = null }) { Text("CLOSE") }
                                }
                            } else {
                                Spacer(Modifier.height(10.dp))
                                MacksieSecondaryButton(onClick = { chosen = null }) { Text("CLOSE") }
                            }
                        }
                        Spacer(Modifier.height(12.dp))
                    }
                    LazyColumn(
                        modifier = Modifier.weight(1f),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        if (entries.isEmpty()) {
                            item {
                                Text(
                                    "This folder stands empty.",
                                    style = MaterialTheme.typography.bodyMedium,
                                    color = VioletPale,
                                )
                            }
                        }
                        items(entries, key = { it.path }) { entry ->
                            TabletPanel(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clickable {
                                        if (entry.folder) {
                                            chosen = null
                                            loadFolder(entry.path)
                                        } else {
                                            chosen = entry
                                        }
                                    },
                            ) {
                                Text(
                                    (if (entry.folder) "♪ " else "") + entry.name,
                                    style = MaterialTheme.typography.bodyLarge,
                                    color = Starlight,
                                )
                                Text(
                                    if (entry.folder) {
                                        "${entry.size.toInt()} inside"
                                    } else {
                                        "${LibraryWords.kindWords(entry.kind)} · ${LibraryWords.sizeWords(entry.size)}"
                                    },
                                    style = MaterialTheme.typography.bodySmall,
                                    color = VioletPale,
                                )
                            }
                        }
                    }
                }
            }
            MusicFace.ADD -> {
                val picker = rememberLauncherForActivityResult(
                    ActivityResultContracts.OpenDocument(),
                ) { uri: Uri? ->
                    if (uri == null) return@rememberLauncherForActivityResult
                    busy = true
                    scope.launch {
                        val result = runCatching {
                            val name = pickedName(context, uri) ?: "phone-song"
                            val length = withContext(Dispatchers.IO) {
                                context.contentResolver.openAssetFileDescriptor(uri, "r")?.length ?: -1L
                            }
                            context.contentResolver.openInputStream(uri)?.use { stream ->
                                libraryRepository.upload(
                                    "music", name,
                                    folder.ifBlank { null },
                                    stream, length,
                                )
                            } ?: throw IllegalStateException("That file could not be read.")
                        }
                        busy = false
                        result.fold(
                            onSuccess = { answer ->
                                note = "Home: ${answer.path} (${LibraryWords.sizeWords(answer.size)})."
                                loadFolder(folder)
                            },
                            onFailure = { note = it.message },
                        )
                    }
                }
                TabletPanel(modifier = Modifier.fillMaxWidth()) {
                    Text("BRING A SONG HOME", style = MaterialTheme.typography.titleMedium, color = GoldBright)
                    Spacer(Modifier.height(4.dp))
                    Text(
                        if (folder.isBlank()) {
                            "Pick a song from this phone. It rests in the house's Inbox, " +
                                "riding the sync to your machines."
                        } else {
                            "Pick a song from this phone. It rests in $folder, " +
                                "riding the sync to your machines."
                        },
                        style = MaterialTheme.typography.bodyMedium,
                        color = VioletPale,
                    )
                    Spacer(Modifier.height(12.dp))
                    GardenPrimaryButton(
                        enabled = !busy,
                        onClick = { picker.launch(arrayOf("audio/*")) },
                    ) { Text(if (busy) "CARRYING…" else "PICK A SONG") }
                }
            }
        }
    }
}

/** The picked file's own name, from the phone's books. */
private fun pickedName(context: android.content.Context, uri: Uri): String? {
    return runCatching {
        context.contentResolver.query(uri, null, null, null, null)?.use { cursor ->
            val index = cursor.getColumnIndex(android.provider.OpenableColumns.DISPLAY_NAME)
            if (index >= 0 && cursor.moveToFirst()) cursor.getString(index) else null
        }
    }.getOrNull()
}
