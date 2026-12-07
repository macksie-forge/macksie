package com.macksie.app.ui.play
import com.macksie.app.ui.theme.macksieTile
import com.macksie.app.ui.theme.Space
import com.macksie.app.ui.theme.RoomKit
import com.macksie.app.ui.theme.MacksieEmptyState
import com.macksie.app.ui.theme.MacksieTextButton

import android.graphics.Bitmap
import android.net.Uri
import android.provider.OpenableColumns
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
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
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.macksie.app.play.PlayEntry
import com.macksie.app.ui.theme.ErrorRed
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.OnAccent
import com.macksie.app.ui.theme.Ink
import com.macksie.app.ui.theme.LineTone
import com.macksie.app.ui.theme.Success
import com.macksie.app.ui.theme.SurfaceTone
import com.macksie.app.ui.theme.TextPrimary
import com.macksie.app.ui.theme.TextSecondary
import com.macksie.app.ui.theme.TextTertiary
import com.macksie.app.play.PlayRepository
import com.macksie.app.play.PlaySystem
import com.macksie.app.play.TrayItem
import com.macksie.app.play.UploadOutcome
import kotlinx.coroutines.launch
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

// The Play room wears the app-wide Midnight Garden theme tokens
// (ui/theme/Theme.kt) — its old private duplicate palette is gone
// (2026-12-01 convergence): Ink was Ink, SurfaceTone was
// SurfaceTone, Ink was the ground Ink, GoldPale is the
// theme handle, TextPrimary/TextSecondary/TextTertiary were the three text tones,
// LineTone was LineTone, and Success is the theme's Success token.

private sealed interface PlayView {
    data object Shelves : PlayView
    data class Shelf(val system: PlaySystem) : PlayView
    data class Game(val entry: PlayEntry) : PlayView
    data object Tray : PlayView
}

/**
 * The Melee Arcade (butterfly space 3, PLAY): the member's own
 * library on their own node, shown the way RetroDECK shows it —
 * shelves of systems, a grid of games with their art, one tap to
 * play. The Core is the librarian; this screen only reads its
 * shelves and speaks its launches. Dim games stay visible with
 * their reasons: per-node truth, never fake entries.
 */
@Composable
fun PlayScreen(
    repository: PlayRepository,
    onBack: () -> Unit,
) {
    var view by remember { mutableStateOf<PlayView>(PlayView.Shelves) }
    var systems by remember { mutableStateOf<List<PlaySystem>?>(null) }
    var shelfEntries by remember { mutableStateOf<List<PlayEntry>>(emptyList()) }
    var trayItems by remember { mutableStateOf<List<TrayItem>>(emptyList()) }
    var notice by remember { mutableStateOf<String?>(null) }
    var error by remember { mutableStateOf<String?>(null) }
    var uploadProgress by remember { mutableStateOf<Pair<Long, Long>?>(null) }
    val scope = rememberCoroutineScope()
    val context = LocalContext.current

    suspend fun refreshSystems() {
        systems = repository.systems()
    }

    suspend fun refreshTray() {
        trayItems = repository.tray()
    }

    LaunchedEffect(Unit) {
        runCatching { refreshSystems() }
            .onFailure { error = it.message ?: "The shelves would not open." }
        runCatching { refreshTray() }
    }

    val picker = rememberLauncherForActivityResult(
        ActivityResultContracts.OpenDocument(),
    ) { uri: Uri? ->
        if (uri == null) return@rememberLauncherForActivityResult
        scope.launch {
            error = null
            notice = null
            try {
                val resolver = context.contentResolver
                var name = "upload"
                var size = -1L
                resolver.query(uri, null, null, null, null)?.use { cursor ->
                    if (cursor.moveToFirst()) {
                        val nameIndex = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                        val sizeIndex = cursor.getColumnIndex(OpenableColumns.SIZE)
                        if (nameIndex >= 0) name = cursor.getString(nameIndex) ?: name
                        if (sizeIndex >= 0) size = cursor.getLong(sizeIndex)
                    }
                }
                if (size < 0) {
                    // Some pickers never say a size; count it once.
                    size = resolver.openInputStream(uri)?.use { stream ->
                        val buffer = ByteArray(64 * 1024)
                        var total = 0L
                        while (true) {
                            val read = stream.read(buffer)
                            if (read < 0) break
                            total += read
                        }
                        total
                    } ?: 0L
                }
                uploadProgress = 0L to size
                val outcome = repository.upload(
                    filename = name,
                    size = size,
                    systemHint = (view as? PlayView.Shelf)?.system?.system,
                    openStream = {
                        resolver.openInputStream(uri)
                            ?: throw IllegalStateException("The file would not open again.")
                    },
                    onProgress = { sent, total -> uploadProgress = sent to total },
                )
                uploadProgress = null
                notice = when (outcome) {
                    is UploadOutcome.Shelved -> "$name was shelved."
                    is UploadOutcome.Tray -> "$name waits in the tray — ${outcome.reason}"
                }
                refreshSystems()
                refreshTray()
                (view as? PlayView.Shelf)?.let { shelf ->
                    shelfEntries = repository.shelf(shelf.system.system)
                }
            } catch (e: Exception) {
                uploadProgress = null
                error = e.message ?: "The upload did not land."
            }
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(Ink)
            .padding(horizontal = 18.dp, vertical = 14.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            MacksieTextButton(
                onClick = {
                    when (view) {
                        is PlayView.Shelves -> onBack()
                        is PlayView.Shelf, PlayView.Tray -> view = PlayView.Shelves
                        is PlayView.Game -> {
                            val game = view as PlayView.Game
                            val system = systems?.firstOrNull { it.system == game.entry.system }
                            view = if (system != null) {
                                PlayView.Shelf(system)
                            } else {
                                PlayView.Shelves
                            }
                        }
                    }
                },
            ) { Text("The Butterfly", color = GoldPale) }
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = "Melee arcade",
                    color = GoldPale,
                    style = MaterialTheme.typography.headlineMedium,
                )
                Text(
                    text = when (val v = view) {
                        is PlayView.Shelves -> "Your own game library on your own desk — shelves of systems, one tap to play."
                        is PlayView.Shelf -> v.system.name
                        is PlayView.Game -> v.entry.title
                        PlayView.Tray -> "The doorstep tray"
                    },
                    color = TextSecondary,
                    style = MaterialTheme.typography.bodySmall,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            PlayHeaderButton(label = "Add") {
                picker.launch(arrayOf("*/*"))
            }
            Spacer(modifier = Modifier.padding(horizontal = 4.dp))
            PlayHeaderButton(label = "TRAY${if (trayItems.isNotEmpty()) " · ${trayItems.size}"else""}") {
                view = PlayView.Tray
            }
        }

        Spacer(modifier = Modifier.height(12.dp))

        uploadProgress?.let { (sent, total) ->
            val fraction = if (total > 0) (sent.toFloat() / total).coerceIn(0f, 1f) else 0f
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(8.dp))
                    .background(SurfaceTone)
                    .padding(12.dp),
            ) {
                Column {
                    Text("Carrying your game to the shelf…", color = TextPrimary, fontSize = 13.sp)
                    Spacer(modifier = Modifier.height(8.dp))
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(6.dp)
                            .clip(RoundedCornerShape(3.dp))
                            .background(LineTone),
                    ) {
                        Box(
                            modifier = Modifier
                                .fillMaxWidth(fraction)
                                .height(6.dp)
                                .background(GoldPale),
                        )
                    }
                    Text("$sent of $total", color = TextSecondary, fontSize = 13.sp)
                }
            }
            Spacer(modifier = Modifier.height(12.dp))
        }

        notice?.let {
            Text(
                text = it,
                color = Success,
                fontSize = 13.sp,
                modifier = Modifier.padding(bottom = 8.dp),
            )
        }
        error?.let {
            Text(
                text = it,
                color = ErrorRed,
                fontSize = 13.sp,
                modifier = Modifier.padding(bottom = 8.dp),
            )
        }

        when (val v = view) {
            is PlayView.Shelves -> ShelvesGrid(
                systems = systems,
                onOpen = { system ->
                    view = PlayView.Shelf(system)
                    scope.launch {
                        runCatching { repository.shelf(system.system) }
                            .onSuccess { shelfEntries = it }
                            .onFailure { error = it.message ?: "The shelf would not open." }
                    }
                },
            )

            is PlayView.Shelf -> ShelfGrid(
                repository = repository,
                entries = shelfEntries,
                onOpen = { view = PlayView.Game(it) },
            )

            is PlayView.Game -> GameSheet(
                repository = repository,
                entry = v.entry,
                onLaunched = { notice = "Launched on this desk — look at its screen." },
                onFailed = { error = it },
            )

            PlayView.Tray -> TrayList(
                items = trayItems,
                systems = systems.orEmpty(),
                onShelve = { item, system ->
                    scope.launch {
                        runCatching { repository.shelveTray(item.id, system) }
                            .onSuccess { outcome ->
                                notice = when (outcome) {
                                    is UploadOutcome.Shelved -> "${item.filename} was shelved."
                                    is UploadOutcome.Tray -> outcome.reason
                                }
                                refreshTray()
                                refreshSystems()
                            }
                            .onFailure { error = it.message ?: "It would not shelve." }
                    }
                },
                onTakeBack = { item ->
                    scope.launch {
                        runCatching { repository.takeBackTray(item.id) }
                            .onSuccess {
                                notice = "${item.filename} taken back."
                                refreshTray()
                            }
                            .onFailure { error = it.message ?: "It would not come back." }
                    }
                },
            )
        }
    }
}

@Composable
private fun PlayHeaderButton(label: String, onClick: () -> Unit) {
    Text(
        text = label,
        color = GoldPale,
        fontSize = 13.sp,
        fontWeight = FontWeight.Bold,
        modifier = Modifier
            .clip(RoundedCornerShape(8.dp))
            .border(1.dp, LineTone, RoundedCornerShape(8.dp))
            .background(SurfaceTone)
            .clickable(onClick = onClick)
            .padding(horizontal = 10.dp, vertical = 7.dp),
    )
}

@Composable
private fun ShelvesGrid(
    systems: List<PlaySystem>?,
    onOpen: (PlaySystem) -> Unit,
) {
    when {
        systems == null -> Text("Opening the shelves…", color = TextSecondary, fontSize = 14.sp)
        systems.isEmpty() -> MacksieEmptyState(
            sentence = "No shelves stand on this desk yet.",
            detail = "This desk keeps no game library the Arcade can read — " +
                "or its games live somewhere the librarian has not been told of. " +
                "Add a game with ⤒ ADD and its shelf will be raised.",
        )

        else -> LazyVerticalGrid(
            columns = GridCells.Fixed(2),
            horizontalArrangement = Arrangement.spacedBy(10.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
            modifier = Modifier.fillMaxSize(),
        ) {
            items(systems, key = { it.system }) { system ->
                val allDim = system.ready == 0 && system.total > 0
                // Round 2: the shelf tile is the room tile (one radius,
                // one hairline, the surface); a shelf with nothing
                // playable stays the flat, dim ground it always was.
                Column(
                    modifier = Modifier
                        .clip(RoundedCornerShape(RoomKit.TILE_RADIUS_DP.dp))
                        .then(
                            if (allDim) {
                                Modifier
                                    .background(Ink)
                                    .border(1.dp, LineTone, RoundedCornerShape(RoomKit.TILE_RADIUS_DP.dp))
                            } else {
                                Modifier.macksieTile()
                            },
                        )
                        .clickable { onOpen(system) }
                        .padding(Space.s4),
                ) {
                    Text(
                        text = system.name.ifBlank { system.system },
                        color = if (allDim) TextTertiary else GoldPale,
                        style = MaterialTheme.typography.titleMedium,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Spacer(modifier = Modifier.height(8.dp))
                    Text(
                        text = when {
                            system.total == 0 -> "an empty shelf"
                            allDim -> "${system.total} games · none playable here yet"
                            system.dim > 0 -> "${system.total} games · ${system.ready} ready · ${system.dim} dim"
                            else -> "${system.total} games · all ready"
                        },
                        color = TextSecondary,
                        fontSize = 13.sp,
                    )
                }
            }
        }
    }
}

@Composable
private fun ShelfGrid(
    repository: PlayRepository,
    entries: List<PlayEntry>,
    onOpen: (PlayEntry) -> Unit,
) {
    if (entries.isEmpty()) {
        MacksieEmptyState(sentence = "This shelf stands empty.", compact = true)
        return
    }
    LazyVerticalGrid(
        columns = GridCells.Fixed(3),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
        modifier = Modifier.fillMaxSize(),
    ) {
        items(entries, key = { it.id }) { entry ->
            Column(
                modifier = Modifier.clickable { onOpen(entry) },
            ) {
                EntryArt(
                    repository = repository,
                    entry = entry,
                    modifier = Modifier
                        .fillMaxWidth()
                        .aspectRatio(0.78f)
                        .clip(RoundedCornerShape(8.dp)),
                )
                Spacer(modifier = Modifier.height(4.dp))
                Text(
                    text = entry.title,
                    color = if (entry.ready) TextPrimary else TextTertiary,
                    fontSize = 13.sp,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
                if (!entry.ready) {
                    Text(
                        text = "dim",
                        color = TextTertiary,
                        fontSize = 13.sp,
                    )
                }
            }
        }
    }
}

@Composable
private fun EntryArt(
    repository: PlayRepository,
    entry: PlayEntry,
    modifier: Modifier = Modifier,
) {
    var bitmap by remember(entry.id) { mutableStateOf<Bitmap?>(null) }
    LaunchedEffect(entry.id) {
        if (entry.hasMedia) bitmap = repository.media(entry.id)
    }
    Box(
        modifier = modifier
            .background(if (entry.ready) SurfaceTone else Ink)
            .border(1.dp, LineTone, RoundedCornerShape(8.dp)),
        contentAlignment = Alignment.Center,
    ) {
        val art = bitmap
        if (art != null) {
            Image(
                bitmap = art.asImageBitmap(),
                contentDescription = entry.title,
                contentScale = ContentScale.Crop,
                modifier = Modifier.fillMaxSize(),
            )
        } else {
            Text(
                text = entry.title.take(2).uppercase(),
                color = if (entry.ready) GoldPale else TextTertiary,
                fontSize = 20.sp,
                fontWeight = FontWeight.Bold,
            )
        }
    }
}

@Composable
private fun GameSheet(
    repository: PlayRepository,
    entry: PlayEntry,
    onLaunched: () -> Unit,
    onFailed: (String) -> Unit,
) {
    val scope = rememberCoroutineScope()
    var launching by remember(entry.id) { mutableStateOf(false) }
    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState()),
    ) {
        EntryArt(
            repository = repository,
            entry = entry,
            modifier = Modifier
                .fillMaxWidth()
                .aspectRatio(1.4f)
                .clip(RoundedCornerShape(10.dp)),
        )
        Spacer(modifier = Modifier.height(16.dp))
        Text(
            text = entry.title,
            color = TextPrimary,
            style = MaterialTheme.typography.titleLarge,
        )
        Spacer(modifier = Modifier.height(4.dp))
        entry.lastPlayedUnix?.let { played ->
            val whenText = SimpleDateFormat("MMM d, yyyy", Locale.US).format(Date(played * 1000))
            Text(
                text = "Last played $whenText" +
                    (entry.playCount?.let { "· played $it times" } ?: ""),
                color = TextSecondary,
                fontSize = 13.sp,
            )
        }
        Spacer(modifier = Modifier.height(16.dp))
        if (entry.ready) {
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(10.dp))
                    .background(GoldPale)
                    .clickable(enabled = !launching) {
                        launching = true
                        scope.launch {
                            runCatching { repository.launch(entry.id) }
                                .onSuccess { onLaunched() }
                                .onFailure {
                                    onFailed(it.message ?: "The launch did not take.")
                                }
                            launching = false
                        }
                    }
                    .padding(vertical = 14.dp),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    text = if (launching) "Speaking to the desk…" else "▶  Play here",
                    color = OnAccent,
                    fontSize = 15.sp,
                    fontWeight = FontWeight.Bold,
                    letterSpacing = 1.sp,
                )
            }
            Spacer(modifier = Modifier.height(12.dp))
            Text(
                "It opens on this desk's screen, the way RetroDECK opens it.",
                color = TextSecondary,
                fontSize = 13.sp,
            )
            Spacer(modifier = Modifier.height(18.dp))
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(10.dp))
                    .background(SurfaceTone)
                    .border(1.dp, LineTone, RoundedCornerShape(10.dp))
                    .padding(14.dp),
            ) {
                Text("Play it streamed", color = GoldPale, fontSize = 13.sp, fontWeight = FontWeight.Bold)
                Spacer(modifier = Modifier.height(4.dp))
                Text(
                    "Open Moonlight, choose this desk, and step into its Desktop or " +
                        "RetroDECK — the game runs there and its picture rides to your phone. " +
                        "One tap inside the Arcade itself is a later carving.",
                    color = TextSecondary,
                    fontSize = 13.sp,
                )
            }
        } else {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(10.dp))
                    .background(Ink)
                    .border(1.dp, LineTone, RoundedCornerShape(10.dp))
                    .padding(14.dp),
            ) {
                Text("It cannot be played here — yet", color = TextTertiary, fontSize = 13.sp, fontWeight = FontWeight.Bold)
                Spacer(modifier = Modifier.height(4.dp))
                Text(
                    entry.dimReason ?: "This desk cannot run it.",
                    color = TextSecondary,
                    fontSize = 13.sp,
                )
            }
        }
    }
}

@Composable
private fun TrayList(
    items: List<TrayItem>,
    systems: List<PlaySystem>,
    onShelve: (TrayItem, String) -> Unit,
    onTakeBack: (TrayItem) -> Unit,
) {
    if (items.isEmpty()) {
        MacksieEmptyState(
            sentence = "Nothing waits in the tray. A game that cannot be shelved " +
                "by its name alone waits here until you name its shelf.",
            compact = true,
        )
        return
    }
    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState()),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        items.forEach { item ->
            var picking by remember(item.id) { mutableStateOf(false) }
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(10.dp))
                    .background(SurfaceTone)
                    .border(1.dp, LineTone, RoundedCornerShape(10.dp))
                    .padding(12.dp),
            ) {
                Text(item.filename, color = TextPrimary, fontSize = 14.sp, fontWeight = FontWeight.Bold)
                Text(item.reason, color = TextSecondary, fontSize = 13.sp)
                Spacer(modifier = Modifier.height(8.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    PlayHeaderButton(label = "Name its shelf") { picking = !picking }
                    PlayHeaderButton(label = "Take back") { onTakeBack(item) }
                }
                if (picking) {
                    Spacer(modifier = Modifier.height(8.dp))
                    systems.forEach { system ->
                        Text(
                            text = system.name.ifBlank { system.system },
                            color = GoldPale,
                            fontSize = 13.sp,
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable { onShelve(item, system.system) }
                                .padding(vertical = 5.dp),
                        )
                    }
                }
            }
        }
    }
}
