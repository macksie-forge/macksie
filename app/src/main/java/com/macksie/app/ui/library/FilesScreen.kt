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
import androidx.compose.material3.OutlinedTextField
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
import com.macksie.app.library.FileVersion
import com.macksie.app.library.LibraryEntry
import com.macksie.app.library.LibraryRepository
import com.macksie.app.library.LibraryWords
import com.macksie.app.ui.theme.GardenPrimaryButton
import com.macksie.app.ui.theme.GoldBright
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.Starlight
import com.macksie.app.ui.theme.TabletPanel
import com.macksie.app.ui.theme.VioletPale
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

private enum class FilesFace { TREE, ADD }

/**
 * FILES (space 32, sign ▦) — PHOTOS-AND-FILES.md §3: the
 * house strongbox. THE TREE browses the files shelf folder by
 * folder; a file's facts stand with a DOWNLOAD that hands the
 * bytes to wherever the member points the phone's own save
 * dialog; ADD carries a phone file home to the folder the
 * member stands in (or the Inbox at the root). Documents stay
 * plain files in plain formats — the room opens nothing into
 * a proprietary prison. An unlit shelf speaks honestly.
 */
@Composable
fun FilesScreen(
    libraryRepository: LibraryRepository,
    onBack: () -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var face by remember { mutableStateOf(FilesFace.TREE) }
    var lit by remember { mutableStateOf<Boolean?>(null) }
    var folder by remember { mutableStateOf("") }
    var entries by remember { mutableStateOf<List<LibraryEntry>>(emptyList()) }
    var chosen by remember { mutableStateOf<LibraryEntry?>(null) }
    var note by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    var versions by remember { mutableStateOf<List<FileVersion>>(emptyList()) }
    var versionsRefusal by remember { mutableStateOf<String?>(null) }
    var versionNote by remember { mutableStateOf("") }
    var pendingRestore by remember { mutableStateOf<FileVersion?>(null) }

    fun loadVersions(path: String) {
        scope.launch {
            runCatching { libraryRepository.versions(path) }
                .onSuccess {
                    versions = it
                    versionsRefusal = null
                }
                .onFailure { error ->
                    versions = emptyList()
                    versionsRefusal =
                        if (error.message == LibraryWords.VERSIONS_FAMILY_SENTENCE) {
                            error.message
                        } else {
                            null
                        }
                    if (error.message != LibraryWords.VERSIONS_FAMILY_SENTENCE) {
                        note = error.message
                    }
                }
        }
    }

    fun loadFolder(path: String) {
        folder = path
        scope.launch {
            runCatching { libraryRepository.summary() }
                .onSuccess { lit = it.files.lit }
            runCatching { libraryRepository.files(path) }
                .onSuccess { (items, _) -> entries = items }
                .onFailure { note = it.message }
        }
    }
    LaunchedEffect(Unit) { loadFolder("") }

    /* The save dialog: the phone asks where the file lands;
       the bytes then ride from the house to that place. */
    val saver = rememberLauncherForActivityResult(
        ActivityResultContracts.CreateDocument("application/octet-stream"),
    ) { uri: Uri? ->
        val entry = chosen
        if (uri == null || entry == null) return@rememberLauncherForActivityResult
        busy = true
        scope.launch {
            val result = runCatching {
                val bytes = libraryRepository.bytes("files", entry.path)
                withContext(Dispatchers.IO) {
                    context.contentResolver.openOutputStream(uri)?.use { it.write(bytes) }
                        ?: throw IllegalStateException("That place could not be written.")
                }
            }
            busy = false
            result.fold(
                onSuccess = { note = "${entry.name} is on this phone now." },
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
        Text("▦ FILES", style = MaterialTheme.typography.titleLarge, color = GoldPale)
        Spacer(Modifier.height(8.dp))
        Text(
            "The house's files — the same tree your computers keep, folder by folder. " +
                "What you add lands in the house and rides the sync onward.",
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        Spacer(Modifier.height(16.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            if (face == FilesFace.TREE) {
                MacksieButton(onClick = { face = FilesFace.TREE }) { Text("THE TREE") }
            } else {
                MacksieSecondaryButton(onClick = { face = FilesFace.TREE }) { Text("THE TREE") }
            }
            if (face == FilesFace.ADD) {
                MacksieButton(onClick = { face = FilesFace.ADD }) { Text("ADD") }
            } else {
                MacksieSecondaryButton(onClick = { face = FilesFace.ADD }) { Text("ADD") }
            }
        }
        note?.let { spoken ->
            Spacer(Modifier.height(10.dp))
            Text(spoken, style = MaterialTheme.typography.bodyMedium, color = GoldBright)
        }
        Spacer(Modifier.height(16.dp))

        when (face) {
            FilesFace.TREE -> {
                if (lit == false) {
                    TabletPanel(modifier = Modifier.fillMaxWidth()) {
                        Text(
                            "This shelf is not set on this house yet. The files folder has no " +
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
                            Spacer(Modifier.height(10.dp))
                            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                MacksieButton(
                                    enabled = !busy,
                                    onClick = { saver.launch(picked.name) },
                                ) { Text(if (busy) "CARRYING…" else "DOWNLOAD") }
                                MacksieSecondaryButton(onClick = { chosen = null }) { Text("CLOSE") }
                            }
                            Spacer(Modifier.height(14.dp))
                            Text(
                                "VERSIONS",
                                style = MaterialTheme.typography.titleSmall,
                                color = GoldBright,
                            )
                            Spacer(Modifier.height(4.dp))
                            val refusal = versionsRefusal
                            if (refusal != null) {
                                // The Versions roads are a work room:
                                // the Core's family sentence stands
                                // here, whole, and nothing else.
                                Text(
                                    refusal,
                                    style = MaterialTheme.typography.bodyMedium,
                                    color = VioletPale,
                                )
                            } else {
                                Text(
                                    "A version keeps this file's words as they stand now, " +
                                        "so you can come back to them later.",
                                    style = MaterialTheme.typography.bodySmall,
                                    color = VioletPale,
                                )
                                Spacer(Modifier.height(8.dp))
                                OutlinedTextField(
                                    value = versionNote,
                                    onValueChange = {
                                        if (it.length <= 120) versionNote = it
                                    },
                                    label = {
                                        Text("What this version is, in your words (${versionNote.length} of 120)")
                                    },
                                    modifier = Modifier.fillMaxWidth(),
                                    singleLine = true,
                                )
                                Spacer(Modifier.height(8.dp))
                                MacksieButton(
                                    enabled = !busy && versionNote.isNotBlank(),
                                    onClick = {
                                        busy = true
                                        scope.launch {
                                            val result = runCatching {
                                                libraryRepository.takeVersion(
                                                    picked.path,
                                                    versionNote.trim(),
                                                    "files",
                                                )
                                            }
                                            busy = false
                                            result.fold(
                                                onSuccess = {
                                                    note = "A version of ${picked.name} is kept."
                                                    versionNote = ""
                                                    loadVersions(picked.path)
                                                },
                                                onFailure = { error ->
                                                    if (error.message ==
                                                        LibraryWords.VERSIONS_FAMILY_SENTENCE
                                                    ) {
                                                        versionsRefusal = error.message
                                                    } else {
                                                        note = error.message
                                                    }
                                                },
                                            )
                                        }
                                    },
                                ) { Text("TAKE A VERSION") }
                                if (versions.isEmpty()) {
                                    Spacer(Modifier.height(8.dp))
                                    Text(
                                        "No versions of this file are kept yet.",
                                        style = MaterialTheme.typography.bodySmall,
                                        color = VioletPale,
                                    )
                                }
                                versions.forEach { version ->
                                    Spacer(Modifier.height(10.dp))
                                    Text(
                                        LibraryWords.versionLine(version),
                                        style = MaterialTheme.typography.bodyMedium,
                                        color = Starlight,
                                    )
                                    if (pendingRestore?.id == version.id) {
                                        Spacer(Modifier.height(4.dp))
                                        Text(
                                            LibraryWords.restoreWords(version),
                                            style = MaterialTheme.typography.bodySmall,
                                            color = GoldBright,
                                        )
                                        Spacer(Modifier.height(4.dp))
                                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                            MacksieButton(
                                                enabled = !busy,
                                                onClick = {
                                                    busy = true
                                                    scope.launch {
                                                        val result = runCatching {
                                                            libraryRepository.restoreVersion(version.id)
                                                        }
                                                        busy = false
                                                        pendingRestore = null
                                                        result.fold(
                                                            onSuccess = {
                                                                note = "${picked.name} now holds the words of that version."
                                                                loadFolder(folder)
                                                                loadVersions(picked.path)
                                                            },
                                                            onFailure = { note = it.message },
                                                        )
                                                    }
                                                },
                                            ) { Text("YES, RESTORE THESE WORDS") }
                                            MacksieSecondaryButton(onClick = { pendingRestore = null }) {
                                                Text("NOT YET")
                                            }
                                        }
                                    } else {
                                        Spacer(Modifier.height(4.dp))
                                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                            MacksieSecondaryButton(onClick = { pendingRestore = version }) {
                                                Text("RESTORE")
                                            }
                                            MacksieSecondaryButton(
                                                onClick = {
                                                    busy = true
                                                    scope.launch {
                                                        val result = runCatching {
                                                            libraryRepository.forgetVersion(version.id)
                                                        }
                                                        busy = false
                                                        result.fold(
                                                            onSuccess = {
                                                                note = "That version is forgotten. The file stands untouched."
                                                                loadVersions(picked.path)
                                                            },
                                                            onFailure = { note = it.message },
                                                        )
                                                    }
                                                },
                                            ) { Text("FORGET") }
                                        }
                                    }
                                }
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
                                            versionNote = ""
                                            pendingRestore = null
                                            versions = emptyList()
                                            loadVersions(entry.path)
                                        }
                                    },
                            ) {
                                Text(
                                    (if (entry.folder) "▦ " else "") + entry.name,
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
            FilesFace.ADD -> {
                val picker = rememberLauncherForActivityResult(
                    ActivityResultContracts.OpenDocument(),
                ) { uri: Uri? ->
                    if (uri == null) return@rememberLauncherForActivityResult
                    busy = true
                    scope.launch {
                        val result = runCatching {
                            val name = pickedName(context, uri) ?: "phone-file"
                            val length = withContext(Dispatchers.IO) {
                                context.contentResolver.openAssetFileDescriptor(uri, "r")?.length ?: -1L
                            }
                            context.contentResolver.openInputStream(uri)?.use { stream ->
                                libraryRepository.upload(
                                    "files", name,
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
                    Text("BRING A FILE HOME", style = MaterialTheme.typography.titleMedium, color = GoldBright)
                    Spacer(Modifier.height(4.dp))
                    Text(
                        if (folder.isBlank()) {
                            "Pick a file from this phone. It rests in the house's Inbox, " +
                                "riding the sync to your machines."
                        } else {
                            "Pick a file from this phone. It rests in $folder, " +
                                "riding the sync to your machines."
                        },
                        style = MaterialTheme.typography.bodyMedium,
                        color = VioletPale,
                    )
                    Spacer(Modifier.height(12.dp))
                    GardenPrimaryButton(
                        enabled = !busy,
                        onClick = { picker.launch(arrayOf("*/*")) },
                    ) { Text(if (busy) "CARRYING…" else "PICK A FILE") }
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
