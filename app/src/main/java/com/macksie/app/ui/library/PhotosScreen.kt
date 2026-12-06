package com.macksie.app.ui.library
import com.macksie.app.ui.theme.MacksieTextField
import com.macksie.app.ui.theme.MacksieButton
import com.macksie.app.ui.theme.MacksieTextButton
import com.macksie.app.ui.theme.MacksieSecondaryButton

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Image
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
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
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import com.macksie.app.library.LibraryAlbum
import com.macksie.app.library.LibraryEntry
import com.macksie.app.library.LibraryRepository
import com.macksie.app.library.LibraryWords
import com.macksie.app.library.PlazaEntry
import com.macksie.app.library.PlazaWords
import com.macksie.app.ui.theme.GardenPrimaryButton
import com.macksie.app.ui.theme.GoldBright
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.Starlight
import com.macksie.app.ui.theme.TabletPanel
import com.macksie.app.ui.theme.VioletPale
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

private enum class PhotosFace { WALL, ALBUMS, ADD }

/**
 * PHOTOS (space 7, sign ◫) — PHOTOS-AND-FILES.md §3: the
 * house's pictures, on the phone, over the sync the house
 * already keeps. THE WALL is the timeline (newest first);
 * ALBUMS are made by hand; ADD brings a phone picture home
 * through the door that strips its location marks — and says
 * so. An unlit shelf speaks its honest sentence.
 */
@Composable
fun PhotosScreen(
    libraryRepository: LibraryRepository,
    onBack: () -> Unit,
    familyMode: Boolean = false,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var face by remember { mutableStateOf(PhotosFace.WALL) }
    var lit by remember { mutableStateOf<Boolean?>(null) }
    var wall by remember { mutableStateOf<List<LibraryEntry>>(emptyList()) }
    var total by remember { mutableStateOf(0) }
    var albums by remember { mutableStateOf<List<LibraryAlbum>>(emptyList()) }
    var openAlbum by remember { mutableStateOf<LibraryAlbum?>(null) }
    var albumWall by remember { mutableStateOf<List<LibraryEntry>>(emptyList()) }
    var chosen by remember { mutableStateOf<LibraryEntry?>(null) }
    var note by remember { mutableStateOf<String?>(null) }
    var query by remember { mutableStateOf("") }

    fun loadWall() {
        scope.launch {
            runCatching { libraryRepository.summary() }
                .onSuccess { lit = it.pictures.lit }
                .onFailure { note = it.message }
            runCatching { libraryRepository.photos(limit = 120, query = query) }
                .onSuccess { (items, count) -> wall = items; total = count }
                .onFailure { note = it.message }
            runCatching { libraryRepository.albums() }
                .onSuccess { albums = it }
        }
    }
    LaunchedEffect(Unit) { loadWall() }

    fun loadAlbum(album: LibraryAlbum) {
        openAlbum = album
        scope.launch {
            runCatching { libraryRepository.photos(limit = 120, album = album.id) }
                .onSuccess { (items, _) -> albumWall = items }
                .onFailure { note = it.message }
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
        Text("◫ PHOTOS", style = MaterialTheme.typography.titleLarge, color = GoldPale)
        Spacer(Modifier.height(8.dp))
        Text(
            "The house's pictures — the same shelf your computers keep, " +
                "carried here through the door. What you add lands in the house " +
                "and rides the sync onward.",
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        Spacer(Modifier.height(16.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            if (face == PhotosFace.WALL) {
                MacksieButton(onClick = { face = PhotosFace.WALL; openAlbum = null }) { Text("THE WALL") }
            } else {
                MacksieSecondaryButton(onClick = { face = PhotosFace.WALL; openAlbum = null }) { Text("THE WALL") }
            }
            if (face == PhotosFace.ALBUMS) {
                MacksieButton(onClick = { face = PhotosFace.ALBUMS }) { Text("ALBUMS") }
            } else {
                MacksieSecondaryButton(onClick = { face = PhotosFace.ALBUMS }) { Text("ALBUMS") }
            }
            if (face == PhotosFace.ADD) {
                MacksieButton(onClick = { face = PhotosFace.ADD }) { Text("ADD") }
            } else {
                MacksieSecondaryButton(onClick = { face = PhotosFace.ADD }) { Text("ADD") }
            }
        }
        note?.let { spoken ->
            Spacer(Modifier.height(10.dp))
            Text(spoken, style = MaterialTheme.typography.bodyMedium, color = GoldBright)
        }
        Spacer(Modifier.height(16.dp))

        val picked = chosen
        if (picked != null) {
            PhotoDetail(
                repository = libraryRepository,
                entry = picked,
                albums = albums,
                familyMode = familyMode,
                onClose = { chosen = null },
                onLabels = { labels ->
                    scope.launch {
                        runCatching { libraryRepository.setLabels("pictures", picked.path, labels) }.fold(
                            onSuccess = {
                                note = "Your words stand on ${picked.name}."
                                chosen = picked.copy(labels = labels)
                                loadWall()
                            },
                            onFailure = { note = it.message },
                        )
                    }
                },
                onAlbumAdd = { album ->
                    scope.launch {
                        runCatching { libraryRepository.albumAdd(album.id, picked.path) }.fold(
                            onSuccess = { albums = it; note = "${picked.name} stands in ${album.name}." },
                            onFailure = { note = it.message },
                        )
                    }
                },
            )
            return@Column
        }

        when (face) {
            PhotosFace.WALL -> {
                if (lit == false) {
                    UnlitShelf("pictures")
                } else {
                    MacksieTextField(
                        value = query,
                        onValueChange = { query = it },
                        label = "Seek by name, folder, or your labels",
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    Spacer(Modifier.height(8.dp))
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        MacksieButton(onClick = { loadWall() }) { Text("SEEK") }
                        Text(
                            "$total in the house",
                            style = MaterialTheme.typography.bodyMedium,
                            color = VioletPale,
                            modifier = Modifier.padding(top = 10.dp),
                        )
                    }
                    Spacer(Modifier.height(12.dp))
                    PhotoGrid(
                        repository = libraryRepository,
                        entries = (if (openAlbum != null) albumWall else wall)
                            .filter { it.kind == "image" || it.kind == "video" },
                        onPick = { chosen = it },
                    )
                }
            }
            PhotosFace.ALBUMS -> {
                LazyColumn(
                    modifier = Modifier.weight(1f),
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    item {
                        var newName by remember { mutableStateOf("") }
                        TabletPanel(modifier = Modifier.fillMaxWidth()) {
                            Text("MAKE AN ALBUM", style = MaterialTheme.typography.titleMedium, color = GoldBright)
                            Spacer(Modifier.height(8.dp))
                            MacksieTextField(
                                value = newName,
                                onValueChange = { newName = it.take(60) },
                                label = "The album's name",
                                singleLine = true,
                                modifier = Modifier.fillMaxWidth(),
                            )
                            Spacer(Modifier.height(8.dp))
                            MacksieButton(
                                enabled = newName.isNotBlank(),
                                onClick = {
                                    val name = newName.trim()
                                    newName = ""
                                    scope.launch {
                                        runCatching { libraryRepository.makeAlbum(name) }.fold(
                                            onSuccess = { albums = it; note = "The album $name stands." },
                                            onFailure = { note = it.message },
                                        )
                                    }
                                },
                            ) { Text("MAKE IT") }
                        }
                    }
                    if (albums.isEmpty()) {
                        item {
                            Text(
                                "No albums yet. An album is a gathering you make by hand — " +
                                    "open a picture from the wall and stand it in one.",
                                style = MaterialTheme.typography.bodyMedium,
                                color = VioletPale,
                            )
                        }
                    }
                    items(albums, key = { it.id }) { album ->
                        TabletPanel(modifier = Modifier.fillMaxWidth()) {
                            Text(album.name, style = MaterialTheme.typography.titleMedium, color = GoldBright)
                            Text(
                                "${album.paths.size} gathered",
                                style = MaterialTheme.typography.bodySmall,
                                color = VioletPale,
                            )
                            Spacer(Modifier.height(8.dp))
                            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                MacksieButton(onClick = { face = PhotosFace.WALL; loadAlbum(album) }) { Text("OPEN") }
                                MacksieSecondaryButton(onClick = {
                                    scope.launch {
                                        runCatching { libraryRepository.albumDrop(album.id) }.fold(
                                            onSuccess = { albums = it; note = "The album ${album.name} is let go. Its pictures stay in the house." },
                                            onFailure = { note = it.message },
                                        )
                                    }
                                }) { Text("LET GO") }
                            }
                        }
                    }
                }
            }
            PhotosFace.ADD -> {
                var busy by remember { mutableStateOf(false) }
                val picker = rememberLauncherForActivityResult(
                    ActivityResultContracts.GetContent(),
                ) { uri: Uri? ->
                    if (uri == null) return@rememberLauncherForActivityResult
                    busy = true
                    scope.launch {
                        val result = runCatching {
                            val name = displayName(context, uri) ?: "phone-picture.jpg"
                            val length = withContext(Dispatchers.IO) {
                                context.contentResolver.openAssetFileDescriptor(uri, "r")?.length ?: -1L
                            }
                            context.contentResolver.openInputStream(uri)?.use { stream ->
                                libraryRepository.upload("pictures", name, null, stream, length)
                            } ?: throw IllegalStateException("That picture could not be read.")
                        }
                        busy = false
                        result.fold(
                            onSuccess = { answer ->
                                note = "Home: ${answer.path}. ${LibraryWords.strippedWords(answer.stripped)}"
                                loadWall()
                            },
                            onFailure = { note = it.message },
                        )
                    }
                }
                TabletPanel(modifier = Modifier.fillMaxWidth()) {
                    Text("BRING A PICTURE HOME", style = MaterialTheme.typography.titleMedium, color = GoldBright)
                    Spacer(Modifier.height(4.dp))
                    Text(
                        "Pick a picture from this phone. At the door its location and camera " +
                            "marks are stripped — always, with no switch to forget — and then it " +
                            "rests in the house's Inbox, riding the sync to your machines.",
                        style = MaterialTheme.typography.bodyMedium,
                        color = VioletPale,
                    )
                    Spacer(Modifier.height(12.dp))
                    GardenPrimaryButton(enabled = !busy, onClick = { picker.launch("image/*") }) {
                        Text(if (busy) "CARRYING…" else "PICK A PICTURE")
                    }
                }
            }
        }
    }
}

@Composable
private fun UnlitShelf(shelf: String) {
    TabletPanel(modifier = Modifier.fillMaxWidth()) {
        Text(
            "This shelf is not set on this house yet. The $shelf folder has no place " +
                "in this node's keeping — when the house sets it, the room lights.",
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
    }
}

/** The wall itself: a grid of sampled pictures, fetched through
 *  the door. A video wears its kind in words (v1 fetches no
 *  frames for moving pictures). */
@Composable
private fun PhotoGrid(
    repository: LibraryRepository,
    entries: List<LibraryEntry>,
    onPick: (LibraryEntry) -> Unit,
) {
    if (entries.isEmpty()) {
        Text(
            "Nothing stands here yet. ADD brings the first picture home.",
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        return
    }
    LazyVerticalGrid(
        columns = GridCells.Fixed(3),
        horizontalArrangement = Arrangement.spacedBy(6.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp),
        modifier = Modifier.fillMaxSize(),
    ) {
        items(entries, key = { it.path }) { entry ->
            val bitmap by rememberPhotoBitmap(repository, entry, sample = 6)
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clickable { onPick(entry) },
            ) {
                val shown = bitmap
                if (shown != null && entry.kind == "image") {
                    Image(
                        bitmap = shown.asImageBitmap(),
                        contentDescription = entry.name,
                        contentScale = ContentScale.Crop,
                        modifier = Modifier
                            .fillMaxWidth()
                            .aspectRatio(1f),
                    )
                } else {
                    Text(
                        if (entry.kind == "video") "▶ ${entry.name}" else entry.name,
                        style = MaterialTheme.typography.bodySmall,
                        color = GoldPale,
                        modifier = Modifier
                            .fillMaxWidth()
                            .aspectRatio(1f)
                            .padding(6.dp),
                    )
                }
                Text(
                    LibraryWords.dateWords(entry.modified),
                    style = MaterialTheme.typography.labelSmall,
                    color = VioletPale,
                )
            }
        }
    }
}

/** One picture, full: the bytes fetched once, decoded sampled
 *  to the ask. The cache lives for the room's life. */
@Composable
private fun rememberPhotoBitmap(
    repository: LibraryRepository,
    entry: LibraryEntry,
    sample: Int,
): androidx.compose.runtime.State<Bitmap?> {
    val cache = remember { mutableStateMapOf<String, Bitmap>() }
    return produceState<Bitmap?>(initialValue = cache[entry.path], entry.path, sample) {
        if (entry.kind != "image") return@produceState
        cache[entry.path]?.let { value = it; return@produceState }
        val decoded = runCatching {
            val bytes = repository.bytes("pictures", entry.path)
            withContext(Dispatchers.Default) {
                val options = BitmapFactory.Options().apply { inSampleSize = sample }
                BitmapFactory.decodeByteArray(bytes, 0, bytes.size, options)
            }
        }.getOrNull()
        if (decoded != null) {
            cache[entry.path] = decoded
            value = decoded
        }
    }
}

@Composable
private fun PhotoDetail(
    repository: LibraryRepository,
    entry: LibraryEntry,
    albums: List<LibraryAlbum>,
    familyMode: Boolean = false,
    onClose: () -> Unit,
    onLabels: (List<String>) -> Unit,
    onAlbumAdd: (LibraryAlbum) -> Unit,
) {
    val bitmap by rememberPhotoBitmap(repository, entry, sample = 2)
    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        item {
            Row(modifier = Modifier.fillMaxWidth()) {
                MacksieTextButton(onClick = onClose) { Text("‹ THE WALL", color = VioletPale) }
            }
        }
        item {
            val shown = bitmap
            if (shown != null && entry.kind == "image") {
                Image(
                    bitmap = shown.asImageBitmap(),
                    contentDescription = entry.name,
                    contentScale = ContentScale.Fit,
                    modifier = Modifier
                        .fillMaxWidth()
                        .aspectRatio(4f / 3f),
                )
            }
            Spacer(Modifier.height(8.dp))
            Text(entry.name, style = MaterialTheme.typography.titleMedium, color = GoldBright)
            Text(
                "${LibraryWords.kindWords(entry.kind)} · ${LibraryWords.sizeWords(entry.size)}" +
                    (LibraryWords.dateWords(entry.modified).takeIf { it.isNotBlank() }?.let { " · $it" } ?: "") +
                    "\n${entry.path}",
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
        }
        if (!familyMode) {
            item {
                PlazaPublishAct(repository = repository, entry = entry)
            }
        }
        item {
            var labelText by remember(entry.path) { mutableStateOf(entry.labels.joinToString(", ")) }
            TabletPanel(modifier = Modifier.fillMaxWidth()) {
                Text("YOUR WORDS ON IT", style = MaterialTheme.typography.labelMedium, color = GoldPale)
                Spacer(Modifier.height(6.dp))
                MacksieTextField(singleLine = false,
                    value = labelText,
                    onValueChange = { labelText = it.take(200) },
                    label = "Labels, parted by commas",
                    modifier = Modifier.fillMaxWidth(),
                )
                Spacer(Modifier.height(8.dp))
                MacksieButton(onClick = {
                    onLabels(labelText.split(",").map { it.trim() }.filter { it.isNotBlank() })
                }) { Text("SET THE LABELS") }
            }
        }
        if (albums.isNotEmpty()) {
            item {
                Text("STAND IT IN AN ALBUM", style = MaterialTheme.typography.labelMedium, color = GoldPale)
            }
            items(albums, key = { it.id }) { album ->
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    MacksieSecondaryButton(onClick = { onAlbumAdd(album) }) { Text(album.name.uppercase()) }
                    if (entry.path in album.paths) {
                        Text(
                            "it stands here",
                            style = MaterialTheme.typography.bodyMedium,
                            color = VioletPale,
                            modifier = Modifier.padding(top = 10.dp),
                        )
                    }
                }
            }
        }
    }
}

/**
 * The Plaza publish act on one picture's face (space 12):
 * its standing comes from the wall read itself — a published
 * picture wears the On your Plaza badge and the taking-down
 * act; an unpublished one wears the putting-up act. A kind
 * the strip cannot cover (HEIC, HEIF, WebP, GIF, known from
 * the picture's ending as the music face knows WMA) carries
 * the Core's unstrippable sentence up front, in place of the
 * act. Any refusal the Core answers lands WHOLE under the
 * picture where the act was tried — the sentence stands,
 * nothing is hidden. This act is never composed for a family
 * account: the caller leaves it out whole (the vanishing
 * fuse), and the Core refuses regardless.
 */
@Composable
private fun PlazaPublishAct(
    repository: LibraryRepository,
    entry: LibraryEntry,
) {
    val scope = rememberCoroutineScope()
    var standing by remember(entry.path) { mutableStateOf<PlazaEntry?>(null) }
    var loaded by remember(entry.path) { mutableStateOf(false) }
    var busy by remember(entry.path) { mutableStateOf(false) }
    var spoken by remember(entry.path) { mutableStateOf<String?>(null) }

    fun loadWall() {
        scope.launch {
            runCatching { repository.plazaWall() }
                .onSuccess { wall -> standing = wall.entryForPath(entry.path); loaded = true }
                .onFailure { spoken = it.message; loaded = true }
        }
    }
    LaunchedEffect(entry.path) { loadWall() }

    TabletPanel(modifier = Modifier.fillMaxWidth()) {
        Text("THE PLAZA", style = MaterialTheme.typography.labelMedium, color = GoldPale)
        Spacer(Modifier.height(6.dp))
        val unstrippable = PlazaWords.unstrippableWords(entry.name.ifBlank { entry.path })
        when {
            standing != null -> {
                Text(
                    PlazaWords.PUBLISHED_BADGE,
                    style = MaterialTheme.typography.titleSmall,
                    color = GoldBright,
                )
                Spacer(Modifier.height(8.dp))
                MacksieButton(
                    enabled = !busy,
                    onClick = {
                        busy = true
                        scope.launch {
                            runCatching { repository.unpublish(entry.path) }.fold(
                                onSuccess = {
                                    standing = null
                                    spoken = "${entry.name} is off your Plaza. It is private again."
                                },
                                onFailure = { spoken = it.message },
                            )
                            busy = false
                        }
                    },
                ) { Text(PlazaWords.TAKE_WORDS.uppercase()) }
            }
            unstrippable != null -> {
                Text(
                    unstrippable,
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                )
            }
            else -> {
                MacksieButton(
                    enabled = !busy && loaded,
                    onClick = {
                        busy = true
                        scope.launch {
                            runCatching { repository.publish(entry.path) }.fold(
                                onSuccess = { published ->
                                    standing = published
                                    spoken = "${entry.name} stands on your Plaza."
                                },
                                onFailure = { spoken = it.message },
                            )
                            busy = false
                        }
                    },
                ) { Text(PlazaWords.PUT_WORDS.uppercase()) }
            }
        }
        spoken?.let { words ->
            Spacer(Modifier.height(8.dp))
            Text(words, style = MaterialTheme.typography.bodyMedium, color = GoldBright)
        }
    }
}

/** The picked picture's own name, from the phone's books. */
private fun displayName(context: android.content.Context, uri: Uri): String? {
    return runCatching {
        context.contentResolver.query(uri, null, null, null, null)?.use { cursor ->
            val index = cursor.getColumnIndex(android.provider.OpenableColumns.DISPLAY_NAME)
            if (index >= 0 && cursor.moveToFirst()) cursor.getString(index) else null
        }
    }.getOrNull()
}
