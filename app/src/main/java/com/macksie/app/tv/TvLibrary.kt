package com.macksie.app.tv

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.view.ViewGroup
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.Image
import androidx.compose.foundation.focusable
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
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.itemsIndexed
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.media3.ui.PlayerView
import com.macksie.app.MacksieApp
import com.macksie.app.ivy.IvyClip
import com.macksie.app.ivy.IvyFeedKind
import com.macksie.app.library.LibraryEntry
import com.macksie.app.library.LibraryRepository
import com.macksie.app.player.PlayerHost
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File

/** Largest file the TV face will bring to its cache to play (the bytes road reads whole). */
const val TV_FETCH_CAP_BYTES = 150L * 1024 * 1024

fun fitsTvFetch(sizeBytes: Long): Boolean = sizeBytes in 1..TV_FETCH_CAP_BYTES

@Composable
private fun TvHeader(title: String, note: String?, onBack: () -> Unit) {
    Row(horizontalArrangement = Arrangement.spacedBy(24.dp), verticalAlignment = Alignment.CenterVertically) {
        TvButton("Back", onClick = onBack)
        Text(title, style = TvType.Title)
    }
    if (note != null) { Spacer(Modifier.height(8.dp)); Text(note, style = TvType.Quiet) }
    Spacer(Modifier.height(16.dp))
}

/* ------------------------------- Photos ------------------------------- */

@Composable
fun TvPhotos(library: LibraryRepository, onBack: () -> Unit) {
    var entries by remember { mutableStateOf<List<LibraryEntry>>(emptyList()) }
    var note by remember { mutableStateOf<String?>("Reading your pictures…") }
    var open by remember { mutableStateOf<Int?>(null) }
    val cache = remember { mutableStateMapOf<String, Bitmap>() }

    LaunchedEffect(Unit) {
        runCatching { library.photos(0, 120) }.fold(
            onSuccess = { entries = it.first.filter { e -> e.kind == "image" }; note = if (entries.isEmpty()) "No pictures on your nodes yet." else null },
            onFailure = { note = it.message ?: "Your pictures could not be reached." },
        )
    }
    BackHandler { if (open != null) open = null else onBack() }

    val at = open
    if (at != null) {
        PhotoFull(library, entries, at, cache, onMove = { open = it })
        return
    }
    Column(Modifier.fillMaxSize().padding(horizontal = 64.dp, vertical = 40.dp)) {
        TvHeader("Photos", note, onBack)
        val first = remember { FocusRequester() }
        LaunchedEffect(entries.size) { if (entries.isNotEmpty()) runCatching { first.requestFocus() } }
        LazyVerticalGrid(
            columns = GridCells.Fixed(4),
            horizontalArrangement = Arrangement.spacedBy(16.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            itemsIndexed(entries, key = { i, e -> "$i-${e.path}" }) { i, entry ->
                TvTarget(onClick = { open = i }, requester = if (i == 0) first else null, modifier = Modifier.aspectRatio(1.4f)) {
                    val bmp by rememberTvBitmap(library, entry, cache, sample = 4)
                    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                        val b = bmp
                        if (b != null) Image(b.asImageBitmap(), entry.name, contentScale = ContentScale.Crop, modifier = Modifier.fillMaxSize())
                        else Text(entry.name, style = TvType.Quiet, maxLines = 2)
                    }
                }
            }
        }
    }
}

@Composable
private fun rememberTvBitmap(
    library: LibraryRepository,
    entry: LibraryEntry,
    cache: MutableMap<String, Bitmap>,
    sample: Int,
) = produceState<Bitmap?>(cache[entry.path], entry.path, sample) {
    cache[entry.path]?.let { value = it; return@produceState }
    if (!fitsTvFetch(entry.size) && entry.size != 0L) return@produceState
    val decoded = runCatching {
        val bytes = library.bytes("pictures", entry.path)
        withContext(Dispatchers.Default) {
            BitmapFactory.decodeByteArray(bytes, 0, bytes.size, BitmapFactory.Options().apply { inSampleSize = sample })
        }
    }.getOrNull()
    if (decoded != null) { cache[entry.path] = decoded; value = decoded }
}

@Composable
private fun PhotoFull(
    library: LibraryRepository,
    entries: List<LibraryEntry>,
    index: Int,
    cache: MutableMap<String, Bitmap>,
    onMove: (Int) -> Unit,
) {
    val entry = entries[index]
    val bmp by rememberTvBitmap(library, entry, cache, sample = 1)
    val grab = remember { FocusRequester() }
    LaunchedEffect(Unit) { grab.requestFocus() }
    Box(
        Modifier.fillMaxSize()
            .focusRequester(grab)
            .onPreviewKeyEvent { e ->
                if (e.type != KeyEventType.KeyDown) return@onPreviewKeyEvent false
                when (e.key) {
                    Key.DirectionLeft -> { onMove((index - 1).coerceAtLeast(0)); true }
                    Key.DirectionRight -> { onMove((index + 1).coerceAtMost(entries.size - 1)); true }
                    else -> false
                }
            }
            .focusable(),
        contentAlignment = Alignment.Center,
    ) {
        val b = bmp
        if (b != null) Image(b.asImageBitmap(), entry.name, contentScale = ContentScale.Fit, modifier = Modifier.fillMaxSize())
        else Text("Loading…", style = TvType.Title)
        Text(entry.name, style = TvType.Quiet, modifier = Modifier.align(Alignment.BottomStart).padding(32.dp))
    }
}

/* -------------------------------- Files -------------------------------- */

@Composable
fun TvFiles(app: MacksieApp, library: LibraryRepository, onBack: () -> Unit) {
    val scope = rememberCoroutineScope()
    var folder by remember { mutableStateOf("") }
    var entries by remember { mutableStateOf<List<LibraryEntry>>(emptyList()) }
    var note by remember { mutableStateOf<String?>("Reading your files…") }
    var picture by remember { mutableStateOf<LibraryEntry?>(null) }
    var watching by remember { mutableStateOf(false) }
    val cache = remember { mutableStateMapOf<String, Bitmap>() }

    LaunchedEffect(folder) {
        note = "Reading your files…"
        runCatching { library.files(folder) }.fold(
            onSuccess = { entries = it.first; note = if (entries.isEmpty()) "This folder is empty." else null },
            onFailure = { note = it.message ?: "Your files could not be reached." },
        )
    }
    BackHandler {
        when {
            watching -> { app.playerHost.stop(); watching = false }
            picture != null -> picture = null
            folder.isNotEmpty() -> folder = folder.substringBeforeLast('/', "")
            else -> onBack()
        }
    }
    if (watching) { TvVideoSurface(app.playerHost); return }
    picture?.let { shown ->
        PhotoFull(library, listOf(shown), 0, cache, onMove = {})
        return
    }
    Column(Modifier.fillMaxSize().padding(horizontal = 64.dp, vertical = 40.dp)) {
        TvHeader(if (folder.isEmpty()) "Files" else "Files / $folder", note, onBack)
        val first = remember { FocusRequester() }
        LaunchedEffect(entries) { if (entries.isNotEmpty()) runCatching { first.requestFocus() } }
        LazyColumn(verticalArrangement = Arrangement.spacedBy(10.dp)) {
            itemsIndexed(entries, key = { i, e -> "$i-${e.path}" }) { i, entry ->
                TvTarget(
                    requester = if (i == 0) first else null,
                    modifier = Modifier.fillMaxWidth(),
                    onClick = {
                        when {
                            entry.folder -> folder = entry.path
                            entry.kind == "image" -> picture = entry
                            entry.kind == "video" || entry.kind == "audio" -> {
                                if (!fitsTvFetch(entry.size)) note = "That file is too large to bring to the TV here."
                                else scope.launch {
                                    note = "Bringing ${entry.name} to the TV…"
                                    runCatching {
                                        val bytes = library.bytes("files", entry.path)
                                        withContext(Dispatchers.IO) {
                                            File(app.cacheDir, "tv-play").apply { mkdirs() }
                                                .resolve("now." + entry.name.substringAfterLast('.', "bin"))
                                                .also { it.writeBytes(bytes) }
                                        }
                                    }.fold(
                                        onSuccess = {
                                            note = null
                                            app.playerHost.playFile(it, entry.name, "Files")
                                            watching = entry.kind == "video"
                                        },
                                        onFailure = { note = it.message ?: "That file would not come." },
                                    )
                                }
                            }
                            else -> note = "${entry.name} cannot be shown on the TV."
                        }
                    },
                ) {
                    Text((if (entry.folder) "▸ " else "") + entry.name, style = TvType.Body, maxLines = 1)
                }
            }
        }
    }
}

/* --------------------------------- Ivy --------------------------------- */

@Composable
fun TvIvy(app: MacksieApp, onBack: () -> Unit) {
    val repo = app.ivyRepository
    var kind by remember { mutableStateOf(IvyFeedKind.LATEST) }
    var clips by remember { mutableStateOf<List<IvyClip>>(emptyList()) }
    var note by remember { mutableStateOf<String?>("Reading Ivy…") }
    var at by remember { mutableStateOf<Int?>(null) }

    LaunchedEffect(kind) {
        note = "Reading Ivy…"
        runCatching { repo.feed(kind, null, 40) }.fold(
            onSuccess = { clips = it.items; note = if (clips.isEmpty()) "Nothing here yet." else null },
            onFailure = { note = it.message ?: "Ivy could not be reached." },
        )
    }
    fun play(i: Int) {
        val clip = clips.getOrNull(i) ?: return
        at = i
        app.playerHost.play(repo.streamUrl(clip.videoId), clip.title, clip.authorIdentity, PlayerHost.Kind.VIDEO, false)
    }
    BackHandler { if (at != null) { app.playerHost.stop(); at = null } else onBack() }
    if (at != null) { TvVideoSurface(app.playerHost); return }

    Column(Modifier.fillMaxSize().padding(horizontal = 64.dp, vertical = 40.dp)) {
        TvHeader("Ivy", note, onBack)
        TvButton("Showing: ${kind.label} (press to switch)", onClick = {
            kind = if (kind == IvyFeedKind.LATEST) IvyFeedKind.FOLLOWING else IvyFeedKind.LATEST
        })
        Spacer(Modifier.height(16.dp))
        LazyColumn(verticalArrangement = Arrangement.spacedBy(10.dp)) {
            itemsIndexed(clips, key = { i, c -> "$i-${c.videoId}" }) { i, clip ->
                TvTarget(onClick = { play(i) }, modifier = Modifier.fillMaxWidth()) {
                    Column {
                        Text(clip.title, style = TvType.Body, maxLines = 1)
                        Text(clip.authorIdentity, style = TvType.Quiet, maxLines = 1)
                    }
                }
            }
        }
    }
}

/** Full-screen picture for anything the house player is holding. OK pauses/plays; Left/Right seek. */
@Composable
fun TvVideoSurface(host: PlayerHost) {
    val grab = remember { FocusRequester() }
    LaunchedEffect(Unit) { grab.requestFocus() }
    Box(
        Modifier.fillMaxSize()
            .focusRequester(grab)
            .onPreviewKeyEvent { e ->
                if (e.type != KeyEventType.KeyDown) return@onPreviewKeyEvent false
                when (e.key) {
                    Key.DirectionCenter, Key.Enter, Key.MediaPlayPause -> { host.toggle(); true }
                    Key.DirectionLeft -> { host.seekBy(-10_000); true }
                    Key.DirectionRight -> { host.seekBy(10_000); true }
                    else -> false
                }
            }
            .focusable(),
    ) {
        AndroidView(
            factory = { c ->
                PlayerView(c).apply {
                    layoutParams = ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT)
                    useController = false
                    player = host.player
                }
            },
            update = { if (it.player != host.player) it.player = host.player },
            onRelease = { it.player = null },
            modifier = Modifier.fillMaxSize(),
        )
    }
}
