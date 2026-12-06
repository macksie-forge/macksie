package com.macksie.app.ui.iptv
import com.macksie.app.ui.theme.MacksieTextField
import com.macksie.app.ui.theme.MacksieButton
import com.macksie.app.ui.theme.MacksieTextButton
import com.macksie.app.ui.theme.MacksieSecondaryButton

import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.horizontalScroll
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
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import com.macksie.app.data.MemberRepository
import com.macksie.app.iptv.EpgListing
import com.macksie.app.iptv.IptvCategory
import com.macksie.app.iptv.IptvChannel
import com.macksie.app.iptv.IptvKeeping
import com.macksie.app.iptv.IptvParse
import com.macksie.app.iptv.IptvRepository
import com.macksie.app.iptv.IptvSource
import com.macksie.app.iptv.IptvStore
import com.macksie.app.iptv.RecordAlarm
import com.macksie.app.iptv.RecordSchedule
import com.macksie.app.iptv.Recording
import com.macksie.app.iptv.RecordingService
import com.macksie.app.iptv.RecordingsStore
import com.macksie.app.player.PlayerHost
import com.macksie.app.troll.TrollRepository
import com.macksie.app.ui.theme.GoldBright
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.VioletPale
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/**
 * The Channels (completion item (b)): a full bring-your-own IPTV
 * player inside the Ivy — live television, films, series, the
 * guide, catch-up, favourites, channel groups, and a DVR that
 * records one-touch or by the clock into the member's own
 * keeping.
 *
 * The laws stand as the website's: codes travel only in POST
 * bodies to the entrance's gate, are never stored by the
 * entrance, never appear in a served address, and nobody's
 * channels are preloaded — the founder's own catalog least of
 * all. Playback runs through the gate's short-lived tokens. A
 * stream that cannot be recorded is refused in plain words.
 */
@Composable
fun ChannelsRoom(
    repository: IptvRepository,
    store: IptvStore,
    memberRepository: MemberRepository?,
    memberSignedIn: Boolean,
    trollRepository: TrollRepository?,
    trollKeyHeld: Boolean,
    playerHost: PlayerHost,
    recordingsStore: RecordingsStore?,
    onBack: () -> Unit,
    libraryRepository: com.macksie.app.library.LibraryRepository? = null,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val keeping by store.keeping.collectAsState()
    var spoken by remember { mutableStateOf<String?>(null) }

    LaunchedEffect(Unit) {
        store.load()
        if (memberSignedIn && memberRepository != null) {
            runCatching { store.pullFromCore(memberRepository) }
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(horizontal = 24.dp, vertical = 16.dp),
    ) {
        Row(modifier = Modifier.fillMaxWidth()) {
            MacksieTextButton(onClick = onBack) { Text("‹ THE BUTTERFLY") }
            Column {
                Text("❧", style = MaterialTheme.typography.headlineMedium, color = GoldBright)
                Text("THE CHANNELS", style = MaterialTheme.typography.titleMedium, color = GoldPale)
                Text(
                    "Your own television, from a source you bring yourself — an Xtream login or a playlist.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                )
            }
        }
        spoken?.let {
            Text(
                it,
                style = MaterialTheme.typography.bodyMedium,
                color = GoldBright,
                modifier = Modifier.padding(vertical = 8.dp),
            )
        }
        val source = keeping.source
        if (source == null) {
            SourceGate(
                onBring = { newSource, pasted ->
                    scope.launch {
                        val verdict = runCatching { validateSource(repository, newSource, pasted) }
                        verdict.fold(
                            onSuccess = { count ->
                                val next = keeping.copy(
                                    source = newSource,
                                    pastedText = if (newSource == IptvSource.M3uText) pasted else "",
                                )
                                store.save(next)
                                if (memberSignedIn && memberRepository != null) {
                                    runCatching { store.pushToCore(memberRepository) }
                                        .onFailure {
                                            spoken = "Kept on this device. Your Core would not take it just now: ${it.message}"
                                        }
                                }
                                if (spoken == null) {
                                    spoken = "Your source is in: $count channels read."
                                }
                            },
                            onFailure = { spoken = it.message ?: "That source could not be read." },
                        )
                    }
                },
            )
        } else {
            Catalog(
                repository = repository,
                source = source,
                keeping = keeping,
                playerHost = playerHost,
                recordingsStore = recordingsStore,
                libraryRepository = libraryRepository,
                memberSignedIn = memberSignedIn,
                trollRepository = trollRepository,
                trollKeyHeld = trollKeyHeld,
                onToggleFavorite = { key ->
                    scope.launch {
                        val favorites = keeping.favorites.toMutableSet()
                        if (!favorites.add(key)) favorites.remove(key)
                        store.save(keeping.copy(favorites = favorites))
                        if (memberSignedIn && memberRepository != null) {
                            runCatching { store.pushToCore(memberRepository) }
                        }
                    }
                },
                onForgetSource = {
                    scope.launch {
                        store.save(keeping.copy(source = null, pastedText = ""))
                        if (memberSignedIn && memberRepository != null) {
                            runCatching { store.pushToCore(memberRepository) }
                        }
                        spoken = "The source is forgotten here. Your favourites stay."
                    }
                },
                onForgetAll = {
                    scope.launch {
                        store.save(IptvKeeping())
                        if (memberSignedIn && memberRepository != null) {
                            runCatching { store.pushToCore(memberRepository) }
                        }
                        spoken = "Everything is forgotten: source and favourites alike."
                    }
                },
                speak = { spoken = it },
            )
        }
    }
}

/** Read a source once, to prove it answers before it is kept.
 *  Returns the channel count read. */
private suspend fun validateSource(
    repository: IptvRepository,
    source: IptvSource,
    pasted: String,
): Int = when (source) {
    is IptvSource.Xtream -> repository.liveStreams(source).size
    is IptvSource.M3u -> {
        val text = repository.m3u(source.url)
        IptvParse.parseM3u(text, IptvParse.originOf(source.url)).size
    }
    IptvSource.M3uText -> {
        val count = IptvParse.parseM3u(pasted, null).size
        if (count == 0) throw IptvRepository.IptvFailure("No channels could be read in that playlist.")
        count
    }
}

/* ------------------------------ The gate ------------------------------ */

@Composable
private fun SourceGate(onBring: (IptvSource, String) -> Unit) {
    val context = LocalContext.current
    var mode by remember { mutableStateOf("xtream") }
    var server by remember { mutableStateOf("") }
    var username by remember { mutableStateOf("") }
    var password by remember { mutableStateOf("") }
    var address by remember { mutableStateOf("") }
    var pasted by remember { mutableStateOf("") }

    val filePicker = rememberLauncherForActivityResult(
        ActivityResultContracts.OpenDocument(),
    ) { uri: Uri? ->
        if (uri != null) {
            Thread {
                val text = runCatching {
                    context.contentResolver.openInputStream(uri)
                        ?.bufferedReader()?.readText().orEmpty()
                }.getOrDefault("")
                pasted = text
                mode = "paste"
            }.start()
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState()),
    ) {
        Text(
            "Bring your own television. An Xtream login, a playlist address, " +
                "or a playlist itself — your codes go to your provider through the " +
                "gate and are never kept by the entrance.",
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        Spacer(Modifier.height(16.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            for ((key, label) in listOf(
                "xtream" to "XTREAM LOGIN",
                "m3u" to "PLAYLIST ADDRESS",
                "paste" to "PASTE A PLAYLIST",
            )) {
                if (mode == key) {
                    MacksieButton(onClick = { mode = key }) { Text(label) }
                } else {
                    MacksieSecondaryButton(onClick = { mode = key }) { Text(label) }
                }
            }
        }
        Spacer(Modifier.height(16.dp))
        when (mode) {
            "xtream" -> {
                MacksieTextField(singleLine = false,
                    value = server, onValueChange = { server = it },
                    label = "Server address (http://…)",
                    modifier = Modifier.fillMaxWidth(),
                )
                MacksieTextField(singleLine = false,
                    value = username, onValueChange = { username = it },
                    label = "Username",
                    modifier = Modifier.fillMaxWidth(),
                )
                MacksieTextField(singleLine = false,
                    value = password, onValueChange = { password = it },
                    label = "Password",
                    modifier = Modifier.fillMaxWidth(),
                )
                Spacer(Modifier.height(16.dp))
                MacksieButton(
                    onClick = {
                        onBring(
                            IptvSource.Xtream(
                                server = server.trim().trimEnd('/'),
                                username = username.trim(),
                                password = password,
                            ),
                            "",
                        )
                    },
                    modifier = Modifier.fillMaxWidth(),
                ) { Text("BRING IT IN") }
            }
            "m3u" -> {
                MacksieTextField(singleLine = false,
                    value = address, onValueChange = { address = it },
                    label = "Playlist address (http://….m3u)",
                    modifier = Modifier.fillMaxWidth(),
                )
                Spacer(Modifier.height(16.dp))
                MacksieButton(
                    onClick = { onBring(IptvSource.M3u(url = address.trim()), "") },
                    modifier = Modifier.fillMaxWidth(),
                ) { Text("BRING IT IN") }
            }
            else -> {
                MacksieTextField(singleLine = false,
                    value = pasted, onValueChange = { pasted = it },
                    label = "Paste the playlist words",
                    modifier = Modifier.fillMaxWidth(),
                    minLines = 5,
                )
                Spacer(Modifier.height(8.dp))
                MacksieSecondaryButton(
                    onClick = { filePicker.launch(arrayOf("text/*", "application/*")) },
                    modifier = Modifier.fillMaxWidth(),
                ) { Text("OR OPEN A PLAYLIST FILE") }
                Spacer(Modifier.height(8.dp))
                MacksieButton(
                    onClick = { onBring(IptvSource.M3uText, pasted) },
                    modifier = Modifier.fillMaxWidth(),
                ) { Text("BRING IT IN") }
                Text(
                    "A pasted playlist rests only on this device — never on your Core, never anywhere else.",
                    style = MaterialTheme.typography.bodySmall,
                    color = VioletPale,
                    modifier = Modifier.padding(top = 8.dp),
                )
            }
        }
    }
}

/* ----------------------------- The catalog ----------------------------- */

private data class CatalogData(
    val liveCats: List<IptvCategory> = emptyList(),
    val live: List<IptvChannel> = emptyList(),
    val vodCats: List<IptvCategory> = emptyList(),
    val vod: List<IptvChannel> = emptyList(),
    val seriesCats: List<IptvCategory> = emptyList(),
    val series: List<IptvChannel> = emptyList(),
    val notes: List<String> = emptyList(),
)

private sealed interface CatalogReading {
    data object OnTheRoad : CatalogReading
    data class InHand(val data: CatalogData) : CatalogReading
    data class Refused(val reason: String) : CatalogReading
}

private enum class Shelf { LIVE, FILMS, SERIES, FAVORITES, KEPT }

@Composable
private fun Catalog(
    repository: IptvRepository,
    source: IptvSource,
    keeping: IptvKeeping,
    playerHost: PlayerHost,
    recordingsStore: RecordingsStore?,
    memberSignedIn: Boolean,
    trollRepository: TrollRepository?,
    trollKeyHeld: Boolean,
    onToggleFavorite: (String) -> Unit,
    onForgetSource: () -> Unit,
    onForgetAll: () -> Unit,
    speak: (String) -> Unit,
    libraryRepository: com.macksie.app.library.LibraryRepository? = null,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var attempt by remember { mutableIntStateOf(0) }
    var reading by remember { mutableStateOf<CatalogReading>(CatalogReading.OnTheRoad) }
    var shelf by remember { mutableStateOf(Shelf.LIVE) }
    var group by remember { mutableStateOf<String?>(null) }
    var query by remember { mutableStateOf("") }
    var guideFor by remember { mutableStateOf<IptvChannel?>(null) }
    var openSeries by remember { mutableStateOf<IptvChannel?>(null) }
    var managing by remember { mutableStateOf(false) }
    val activeRecordings = remember { mutableStateOf(setOf<String>()) }

    LaunchedEffect(source, attempt) {
        reading = CatalogReading.OnTheRoad
        reading = runCatching { loadCatalog(repository, source, keeping) }.fold(
            onSuccess = { CatalogReading.InHand(it) },
            onFailure = {
                CatalogReading.Refused(it.message ?: "Your channel list could not be loaded. Check the address and your connection, then try again.")
            },
        )
    }

    fun play(channel: IptvChannel, title: String = channel.name, live: Boolean = channel.live) {
        scope.launch {
            runCatching { repository.playAddress(channel.url, channel.origin) }.fold(
                onSuccess = { address ->
                    playerHost.play(
                        address = address,
                        title = title,
                        subtitle = channel.name,
                        kind = if (live) PlayerHost.Kind.LIVE else PlayerHost.Kind.VIDEO,
                        live = live,
                    )
                },
                onFailure = { speak(it.message ?: "The gate would not open for that stream.") },
            )
        }
    }

    fun recordNow(channel: IptvChannel, title: String, stopAtMs: Long = 0L) {
        if (recordingsStore == null) {
            speak("The keeping shelf stands elsewhere just now.")
            return
        }
        val id = "rec-${System.currentTimeMillis()}"
        RecordingService.recordNow(
            context = context,
            id = id,
            title = title,
            channel = channel.name,
            streamUrl = channel.url,
            origin = channel.origin,
            stopAtMs = stopAtMs,
        )
        activeRecordings.value = activeRecordings.value + id
        speak("● Keeping $title — find it under KEPT.")
    }

    Column(modifier = Modifier.fillMaxSize()) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            MacksieSecondaryButton(onClick = { managing = !managing }) { Text("SOURCE") }
            MacksieSecondaryButton(onClick = { attempt++ }) { Text("↻ READ AGAIN") }
        }
        if (managing) {
            SourceManagement(
                source = source,
                memberSignedIn = memberSignedIn,
                trollRepository = trollRepository,
                trollKeyHeld = trollKeyHeld,
                onForgetSource = onForgetSource,
                onForgetAll = onForgetAll,
                speak = speak,
            )
        }
        Spacer(Modifier.height(12.dp))

        val guideChannel = guideFor
        val seriesChannel = openSeries
        when {
            guideChannel != null -> GuidePanel(
                repository = repository,
                source = source,
                channel = guideChannel,
                recordingsStore = recordingsStore,
                onBack = { guideFor = null },
                onPlay = { play(it) },
                onPlayAddress = { url, origin, title ->
                    scope.launch {
                        runCatching { repository.playAddress(url, origin) }.fold(
                            onSuccess = { address ->
                                playerHost.play(
                                    address, title, guideChannel.name,
                                    PlayerHost.Kind.VIDEO, live = false,
                                )
                            },
                            onFailure = {
                                speak(it.message ?: "The gate would not open for that hour.")
                            },
                        )
                    }
                },
                onRecordNow = { title, stopAt -> recordNow(guideChannel, title, stopAt) },
                speak = speak,
            )
            seriesChannel != null -> SeriesPanel(
                repository = repository,
                source = source,
                series = seriesChannel,
                onBack = { openSeries = null },
                onPlayEpisode = { episodeChannel -> play(episodeChannel, live = false) },
                onRecordEpisode = { episodeChannel ->
                    recordNow(episodeChannel, episodeChannel.name)
                },
                speak = speak,
            )
            else -> {
                Row(
                    modifier = Modifier.horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    for ((key, label) in listOf(
                        Shelf.LIVE to "LIVE",
                        Shelf.FILMS to "FILMS",
                        Shelf.SERIES to "SERIES",
                        Shelf.FAVORITES to "★ FAVOURITES",
                        Shelf.KEPT to "● KEPT",
                    )) {
                        if (shelf == key) {
                            MacksieButton(onClick = { shelf = key; group = null }) { Text(label) }
                        } else {
                            MacksieSecondaryButton(onClick = { shelf = key; group = null }) {
                                Text(label)
                            }
                        }
                    }
                }
                Spacer(Modifier.height(8.dp))
                when (val state = reading) {
                    CatalogReading.OnTheRoad -> Text(
                        "Reading your source…",
                        style = MaterialTheme.typography.bodyMedium,
                        color = VioletPale,
                    )
                    is CatalogReading.Refused -> Column {
                        Text(
                            "Your source stands dim just now.",
                            style = MaterialTheme.typography.titleMedium,
                            color = GoldPale,
                        )
                        Text(
                            state.reason,
                            style = MaterialTheme.typography.bodyMedium,
                            color = VioletPale,
                        )
                        Spacer(Modifier.height(12.dp))
                        MacksieButton(onClick = { attempt++ }) { Text("↻ TRY AGAIN") }
                    }
                    is CatalogReading.InHand -> {
                        val data = state.data
                        for (note in data.notes) {
                            Text(
                                note,
                                style = MaterialTheme.typography.bodySmall,
                                color = GoldBright,
                            )
                        }
                        if (shelf == Shelf.KEPT) {
                            KeptShelf(
                                recordingsStore = recordingsStore,
                                activeRecordings = activeRecordings.value,
                                playerHost = playerHost,
                                libraryRepository = libraryRepository,
                                onStopRecording = { id ->
                                    RecordingService.stop(context, id)
                                    activeRecordings.value = activeRecordings.value - id
                                },
                                speak = speak,
                            )
                        } else {
                            val channels = when (shelf) {
                                Shelf.LIVE -> data.live
                                Shelf.FILMS -> data.vod
                                Shelf.SERIES -> data.series
                                Shelf.FAVORITES -> (data.live + data.vod + data.series)
                                    .filter { it.key in keeping.favorites }
                                Shelf.KEPT -> emptyList()
                            }
                            val cats = when (shelf) {
                                Shelf.LIVE -> data.liveCats
                                Shelf.FILMS -> data.vodCats
                                Shelf.SERIES -> data.seriesCats
                                else -> emptyList()
                            }
                            val groups: List<Pair<String?, String>> =
                                if (source is IptvSource.Xtream) {
                                    listOf(null to "ALL") +
                                        cats.map { it.id to it.name }
                                } else {
                                    listOf(null to "ALL") +
                                        channels.map { it.group }.distinct()
                                            .filter { it.isNotBlank() }
                                            .map { it to it }
                                }
                            if (groups.size > 2) {
                                Row(
                                    modifier = Modifier.horizontalScroll(rememberScrollState()),
                                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                                ) {
                                    for ((id, name) in groups) {
                                        if (group == id) {
                                            MacksieButton(onClick = { group = id }) { Text(name) }
                                        } else {
                                            MacksieSecondaryButton(onClick = { group = id }) {
                                                Text(name)
                                            }
                                        }
                                    }
                                }
                                Spacer(Modifier.height(8.dp))
                            }
                            MacksieTextField(singleLine = false,
                                value = query, onValueChange = { query = it },
                                label = "Seek a channel",
                                modifier = Modifier.fillMaxWidth(),
                            )
                            Spacer(Modifier.height(8.dp))
                            val shown = channels.filter { channel ->
                                (group == null || channel.group == group) &&
                                    (query.isBlank() ||
                                        channel.name.contains(query, ignoreCase = true))
                            }
                            if (shown.isEmpty()) {
                                Text(
                                    when (shelf) {
                                        Shelf.FAVORITES ->
                                            "No favourites yet. Star a channel and it stands here."
                                        else -> "Nothing stands on this shelf."
                                    },
                                    style = MaterialTheme.typography.bodyMedium,
                                    color = VioletPale,
                                )
                            }
                            LazyColumn(modifier = Modifier.fillMaxSize()) {
                                // Keyed by place, not by the
                                // channel's own key: one playlist
                                // may carry a channel twice (two
                                // groups, one address).
                                itemsIndexed(shown) { _, channel ->
                                    ChannelRow(
                                        channel = channel,
                                        groupName = cats.firstOrNull {
                                            it.id == channel.group
                                        }?.name ?: channel.group,
                                        favorite = channel.key in keeping.favorites,
                                        onToggleFavorite = { onToggleFavorite(channel.key) },
                                        onPlay = {
                                            if (shelf == Shelf.SERIES) {
                                                openSeries = channel
                                            } else {
                                                play(channel)
                                            }
                                        },
                                        onGuide = if (channel.live && source is IptvSource.Xtream) {
                                            { guideFor = channel }
                                        } else {
                                            null
                                        },
                                        onRecord = {
                                            recordNow(channel, channel.name)
                                        },
                                    )
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

private suspend fun loadCatalog(
    repository: IptvRepository,
    source: IptvSource,
    keeping: IptvKeeping,
): CatalogData = when (source) {
    is IptvSource.Xtream -> {
        val notes = mutableListOf<String>()
        suspend fun <T> shelfOr(
            label: String,
            fallback: T,
            ask: suspend () -> T,
        ): T = runCatching { ask() }.getOrElse {
            notes += "$label would not answer: ${it.message}"
            fallback
        }
        CatalogData(
            liveCats = shelfOr("The live groups", emptyList()) {
                repository.liveCategories(source)
            },
            live = shelfOr("The live channels", emptyList()) {
                repository.liveStreams(source)
            },
            vodCats = shelfOr("The film groups", emptyList()) {
                repository.vodCategories(source)
            },
            vod = shelfOr("The films", emptyList()) { repository.vodStreams(source) },
            seriesCats = shelfOr("The series groups", emptyList()) {
                repository.seriesCategories(source)
            },
            series = shelfOr("The series", emptyList()) { repository.series(source) },
            notes = notes,
        )
    }
    is IptvSource.M3u -> CatalogData(
        live = IptvParse.parseM3u(
            repository.m3u(source.url),
            IptvParse.originOf(source.url),
        ),
    )
    IptvSource.M3uText -> CatalogData(
        live = IptvParse.parseM3u(keeping.pastedText, null),
    )
}

@Composable
private fun ChannelRow(
    channel: IptvChannel,
    groupName: String,
    favorite: Boolean,
    onToggleFavorite: () -> Unit,
    onPlay: () -> Unit,
    onGuide: (() -> Unit)?,
    onRecord: () -> Unit,
) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(vertical = 6.dp),
    ) {
        Text(channel.name, style = MaterialTheme.typography.titleSmall, color = GoldPale)
        if (groupName.isNotBlank()) {
            Text(
                groupName,
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
        }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            MacksieButton(onClick = onPlay) {
                Text(if (channel.key.startsWith("series/")) "OPEN" else "▶ PLAY")
            }
            MacksieSecondaryButton(onClick = onToggleFavorite) {
                Text(if (favorite) "★ KEPT" else "☆ STAR")
            }
            if (onGuide != null) {
                MacksieSecondaryButton(onClick = onGuide) { Text("GUIDE") }
            }
            if (!channel.key.startsWith("series/")) {
                MacksieSecondaryButton(onClick = onRecord) { Text("● KEEP") }
            }
        }
    }
}

/* --------------------------- Source management --------------------------- */

@Composable
private fun SourceManagement(
    source: IptvSource,
    memberSignedIn: Boolean,
    trollRepository: TrollRepository?,
    trollKeyHeld: Boolean,
    onForgetSource: () -> Unit,
    onForgetAll: () -> Unit,
    speak: (String) -> Unit,
) {
    val scope = rememberCoroutineScope()
    var trollKept by remember { mutableStateOf<Boolean?>(null) }
    LaunchedEffect(trollKeyHeld) {
        if (trollKeyHeld && trollRepository != null) {
            trollKept = runCatching { trollRepository.me().iptvSource != null }
                .getOrDefault(null)
        }
    }
    Column(modifier = Modifier.padding(vertical = 8.dp)) {
        Text(
            when (source) {
                is IptvSource.Xtream -> "Source: an Xtream login (${source.server})."
                is IptvSource.M3u -> "Source: a playlist address."
                IptvSource.M3uText -> "Source: a pasted playlist — on this device only."
            },
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        Text(
            if (memberSignedIn && source != IptvSource.M3uText) {
                "Your keeping also stands on your own Core, so your other screens find it."
            } else if (memberSignedIn) {
                "A pasted playlist never leaves this device; your favourites still ride to your Core."
            } else {
                "Your keeping rests on this device."
            },
            style = MaterialTheme.typography.bodySmall,
            color = VioletPale,
        )
        if (trollKeyHeld && trollRepository != null && source != IptvSource.M3uText) {
            Spacer(Modifier.height(8.dp))
            if (trollKept == true) {
                MacksieSecondaryButton(onClick = {
                    scope.launch {
                        runCatching { trollRepository.setIptv(null) }.fold(
                            onSuccess = { trollKept = false; speak("Your mask's record no longer keeps this source.") },
                            onFailure = { speak(it.message ?: "The mask's record would not open.") },
                        )
                    }
                }) { Text("⚿ FORGET IT FROM MY MASK") }
            } else {
                MacksieSecondaryButton(onClick = {
                    scope.launch {
                        runCatching { trollRepository.setIptv(source) }.fold(
                            onSuccess = { trollKept = true; speak("Kept in your mask's own record.") },
                            onFailure = { speak(it.message ?: "The mask's record would not open.") },
                        )
                    }
                }) { Text("⚿ KEEP IT UNDER MY MASK") }
            }
        }
        Spacer(Modifier.height(8.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            MacksieSecondaryButton(onClick = onForgetSource) { Text("CHANGE SOURCE") }
            MacksieSecondaryButton(onClick = onForgetAll) { Text("FORGET EVERYTHING") }
        }
    }
}

/* ------------------------------- The guide ------------------------------- */

@Composable
private fun GuidePanel(
    repository: IptvRepository,
    source: IptvSource,
    channel: IptvChannel,
    recordingsStore: RecordingsStore?,
    onBack: () -> Unit,
    onPlay: (IptvChannel) -> Unit,
    onPlayAddress: (String, String?, String) -> Unit,
    onRecordNow: (String, Long) -> Unit,
    speak: (String) -> Unit,
) {
    val context = LocalContext.current
    var attempt by remember { mutableIntStateOf(0) }
    var listings by remember { mutableStateOf<List<Pair<EpgListing, String?>>?>(null) }
    var refused by remember { mutableStateOf<String?>(null) }
    val xtream = source as? IptvSource.Xtream
    val streamId = channel.key.removePrefix("live/")
    LaunchedEffect(attempt, channel.key) {
        listings = null
        refused = null
        if (xtream == null) {
            refused = "The guide rides with an Xtream source; this source carries none."
            return@LaunchedEffect
        }
        runCatching { repository.guide(xtream, streamId) }.fold(
            onSuccess = { listings = it },
            onFailure = { refused = it.message ?: "The guide would not open." },
        )
    }
    Column(modifier = Modifier.fillMaxSize()) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            MacksieTextButton(onClick = onBack) { Text("← Channels") }
            MacksieButton(onClick = { onPlay(channel) }) { Text("▶ WATCH LIVE") }
        }
        Text(
            channel.name,
            style = MaterialTheme.typography.titleMedium,
            color = GoldPale,
            modifier = Modifier.padding(vertical = 8.dp),
        )
        val rows = listings
        when {
            refused != null -> Column {
                Text(refused!!, style = MaterialTheme.typography.bodyMedium, color = VioletPale)
                Spacer(Modifier.height(12.dp))
                MacksieButton(onClick = { attempt++ }) { Text("↻ TRY AGAIN") }
            }
            rows == null -> Text(
                "Reading the guide…",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
            rows.isEmpty() -> Text(
                "This channel's guide is empty — the source offers none.",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
            else -> {
                val nowSec = System.currentTimeMillis() / 1000
                val timeFormat = SimpleDateFormat("HH:mm", Locale.US)
                LazyColumn(modifier = Modifier.fillMaxSize()) {
                    items(rows, key = { it.first.startSec }) { (listing, startText) ->
                        Column(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(vertical = 6.dp),
                        ) {
                            Text(
                                "${timeFormat.format(Date(listing.startSec * 1000))}–" +
                                    timeFormat.format(Date(listing.endSec * 1000)) +
                                    (if (listing.nowPlaying) " · ● NOW" else "") +
                                    " · ${listing.title.ifBlank { "·" }}",
                                style = MaterialTheme.typography.titleSmall,
                                color = GoldPale,
                            )
                            if (listing.description.isNotBlank()) {
                                Text(
                                    listing.description,
                                    style = MaterialTheme.typography.bodySmall,
                                    color = VioletPale,
                                )
                            }
                            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                if (listing.archive && listing.startSec < nowSec && xtream != null) {
                                    MacksieSecondaryButton(onClick = {
                                        onPlayAddress(
                                            IptvParse.timeshiftUrl(
                                                xtream, streamId, listing, startText,
                                            ),
                                            IptvParse.originOf(xtream.server),
                                            listing.title.ifBlank { channel.name },
                                        )
                                    }) { Text("↺ FROM THE START") }
                                }
                                if (listing.endSec > nowSec) {
                                    MacksieSecondaryButton(onClick = {
                                        if (listing.startSec <= nowSec) {
                                            onRecordNow(
                                                listing.title.ifBlank { channel.name },
                                                listing.endSec * 1000,
                                            )
                                        } else if (recordingsStore != null) {
                                            val schedule = RecordSchedule(
                                                id = "sched-${System.currentTimeMillis()}",
                                                title = listing.title.ifBlank { channel.name },
                                                channel = channel.name,
                                                streamUrl = channel.url,
                                                origin = channel.origin,
                                                startAtMs = listing.startSec * 1000,
                                                durationMs = (listing.endSec - listing.startSec) * 1000,
                                                exact = true,
                                            )
                                            val exact = RecordAlarm.arm(context, schedule)
                                            recordingsStore.putSchedule(
                                                schedule.copy(exact = exact),
                                            )
                                            speak(
                                                if (exact) {
                                                    "Set to keep: ${schedule.title}."
                                                } else {
                                                    "Set to keep: ${schedule.title} — the phone may start it a few minutes late (exact alarms are off)."
                                                },
                                            )
                                        } else {
                                            speak("The keeping shelf stands elsewhere just now.")
                                        }
                                    }) { Text("● KEEP THIS") }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/* ------------------------------- The series ------------------------------- */

@Composable
private fun SeriesPanel(
    repository: IptvRepository,
    source: IptvSource,
    series: IptvChannel,
    onBack: () -> Unit,
    onPlayEpisode: (IptvChannel) -> Unit,
    onRecordEpisode: (IptvChannel) -> Unit,
    speak: (String) -> Unit,
) {
    var attempt by remember { mutableIntStateOf(0) }
    var episodes by remember {
        mutableStateOf<List<com.macksie.app.iptv.IptvEpisode>?>(null)
    }
    var refused by remember { mutableStateOf<String?>(null) }
    val xtream = source as? IptvSource.Xtream
    val seriesId = series.key.removePrefix("series/")
    LaunchedEffect(attempt, series.key) {
        episodes = null
        refused = null
        if (xtream == null) {
            refused = "A series opens only under an Xtream source."
            return@LaunchedEffect
        }
        runCatching { repository.seriesEpisodes(xtream, seriesId) }.fold(
            onSuccess = { episodes = it },
            onFailure = { refused = it.message ?: "The series would not open." },
        )
    }
    Column(modifier = Modifier.fillMaxSize()) {
        MacksieTextButton(onClick = onBack) { Text("← Channels") }
        Text(
            series.name,
            style = MaterialTheme.typography.titleMedium,
            color = GoldPale,
            modifier = Modifier.padding(vertical = 8.dp),
        )
        val rows = episodes
        when {
            refused != null -> Column {
                Text(refused!!, style = MaterialTheme.typography.bodyMedium, color = VioletPale)
                Spacer(Modifier.height(12.dp))
                MacksieButton(onClick = { attempt++ }) { Text("↻ TRY AGAIN") }
            }
            rows == null -> Text(
                "Opening the series…",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
            rows.isEmpty() -> Text(
                "No episodes stand in this series.",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
            else -> LazyColumn(modifier = Modifier.fillMaxSize()) {
                items(rows, key = { it.id }) { episode ->
                    val episodeChannel = IptvChannel(
                        key = "ep/${episode.id}",
                        name = "S${episode.season} E${episode.episodeNum} · ${episode.title}",
                        group = series.name,
                        url = if (xtream != null) {
                            IptvParse.episodeUrl(xtream, episode.id, episode.containerExtension)
                        } else {
                            ""
                        },
                        origin = xtream?.let { IptvParse.originOf(it.server) },
                        live = false,
                    )
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(vertical = 6.dp),
                    ) {
                        Text(
                            episodeChannel.name +
                                (episode.durationSec?.let {
                                    " · ${it / 60}:${"%02d".format(it % 60)}"
                                } ?: ""),
                            style = MaterialTheme.typography.titleSmall,
                            color = GoldPale,
                        )
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            MacksieButton(onClick = { onPlayEpisode(episodeChannel) }) {
                                Text("▶ PLAY")
                            }
                            MacksieSecondaryButton(onClick = { onRecordEpisode(episodeChannel) }) {
                                Text("● KEEP")
                            }
                        }
                    }
                }
            }
        }
    }
}

/* ------------------------------- The kept shelf ------------------------------- */

@Composable
private fun KeptShelf(
    recordingsStore: RecordingsStore?,
    activeRecordings: Set<String>,
    playerHost: PlayerHost,
    onStopRecording: (String) -> Unit,
    speak: (String) -> Unit,
    libraryRepository: com.macksie.app.library.LibraryRepository? = null,
) {
    val liftScope = androidx.compose.runtime.rememberCoroutineScope()
    var lifting by remember { mutableStateOf<String?>(null) }
    val context = LocalContext.current
    var tick by remember { mutableIntStateOf(0) }
    var schedules by remember { mutableStateOf<List<RecordSchedule>>(emptyList()) }
    var kept by remember { mutableStateOf<List<Recording>>(emptyList()) }
    LaunchedEffect(tick, activeRecordings) {
        withContext(Dispatchers.IO) {
            schedules = recordingsStore?.schedules().orEmpty()
            kept = recordingsStore?.recordings().orEmpty()
        }
    }
    if (recordingsStore == null) {
        Text(
            "The keeping shelf stands elsewhere just now.",
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        return
    }
    val dayFormat = SimpleDateFormat("EEE d MMM, HH:mm", Locale.US)
    LazyColumn(modifier = Modifier.fillMaxSize()) {
        if (activeRecordings.isNotEmpty()) {
            item {
                Text(
                    "KEEPING NOW",
                    style = MaterialTheme.typography.titleSmall,
                    color = GoldBright,
                    modifier = Modifier.padding(vertical = 8.dp),
                )
            }
            items(activeRecordings.toList(), key = { it }) { id ->
                Row(
                    modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Text(
                        "● A keeping is under way.",
                        style = MaterialTheme.typography.bodyMedium,
                        color = VioletPale,
                        modifier = Modifier.weight(1f),
                    )
                    MacksieSecondaryButton(onClick = { onStopRecording(id); tick++ }) {
                        Text("■ STOP")
                    }
                }
            }
        }
        if (schedules.isNotEmpty()) {
            item {
                Text(
                    "SET TO KEEP",
                    style = MaterialTheme.typography.titleSmall,
                    color = GoldBright,
                    modifier = Modifier.padding(vertical = 8.dp),
                )
            }
            items(schedules, key = { it.id }) { schedule ->
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(vertical = 6.dp),
                ) {
                    Text(
                        schedule.title,
                        style = MaterialTheme.typography.titleSmall,
                        color = GoldPale,
                    )
                    Text(
                        "${schedule.channel} · ${dayFormat.format(Date(schedule.startAtMs))}" +
                            if (schedule.exact) "" else " · may start a few minutes late",
                        style = MaterialTheme.typography.bodySmall,
                        color = VioletPale,
                    )
                    MacksieSecondaryButton(onClick = {
                        RecordAlarm.disarm(context, schedule.id)
                        recordingsStore.removeSchedule(schedule.id)
                        tick++
                    }) { Text("CANCEL") }
                }
            }
        }
        item {
            Text(
                "KEPT",
                style = MaterialTheme.typography.titleSmall,
                color = GoldBright,
                modifier = Modifier.padding(vertical = 8.dp),
            )
        }
        if (kept.isEmpty() && activeRecordings.isEmpty() && schedules.isEmpty()) {
            item {
                Text(
                    "Nothing kept yet. ● KEEP on a channel keeps it here.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                )
            }
        }
        items(kept, key = { it.id }) { recording ->
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(vertical = 6.dp),
            ) {
                Text(
                    recording.title,
                    style = MaterialTheme.typography.titleSmall,
                    color = GoldPale,
                )
                Text(
                    "${recording.channel} · ${dayFormat.format(Date(recording.startedAtMs))}" +
                        (if (recording.bytes > 0) {
                            " · ${recording.bytes / (1024 * 1024)} MB · ${recording.wallSec / 60} min"
                        } else {
                            ""
                        }),
                    style = MaterialTheme.typography.bodySmall,
                    color = VioletPale,
                )
                recording.note?.let {
                    Text(
                        it,
                        style = MaterialTheme.typography.bodySmall,
                        color = GoldBright,
                    )
                }
                recording.liftedPath?.let { housePath ->
                    Text(
                        "In the house: $housePath",
                        style = MaterialTheme.typography.bodySmall,
                        color = GoldBright,
                    )
                }
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    if (recording.bytes > 0) {
                        MacksieButton(onClick = {
                            val file = recordingsStore.recordingFile(recording.id)
                            playerHost.play(
                                address = file.toURI().toString(),
                                title = recording.title,
                                subtitle = recording.channel,
                                kind = PlayerHost.Kind.VIDEO,
                                live = false,
                            )
                        }) { Text("▶ PLAY") }
                    }
                    if (recording.bytes > 0 && recording.liftedPath == null && libraryRepository != null) {
                        MacksieSecondaryButton(
                            enabled = lifting == null,
                            onClick = {
                                lifting = recording.id
                                liftScope.launch {
                                    val result = runCatching {
                                        val file = recordingsStore.recordingFile(recording.id)
                                        val day = java.text.SimpleDateFormat(
                                            "yyyy-MM-dd", java.util.Locale.US,
                                        ).format(java.util.Date(recording.startedAtMs))
                                        val safeTitle = recording.title
                                            .replace(Regex("[^A-Za-z0-9 .'-]"), "")
                                            .trim().ifBlank { "Recording" }
                                        java.io.FileInputStream(file).use { stream ->
                                            libraryRepository.upload(
                                                "files", "$safeTitle — $day.ts",
                                                "Recordings", stream, file.length(),
                                            )
                                        }
                                    }
                                    lifting = null
                                    result.fold(
                                        onSuccess = { answer ->
                                            recordingsStore.markLifted(recording.id, answer.path)
                                            tick++
                                            speak("In the house: ${answer.path}. The phone copy stays until you let it go.")
                                        },
                                        onFailure = { speak(it.message ?: "The lift failed.") },
                                    )
                                }
                            },
                        ) { Text(if (lifting == recording.id) "LIFTING…" else "LIFT TO THE HOUSE") }
                    }
                    MacksieSecondaryButton(onClick = {
                        recordingsStore.removeRecording(recording.id)
                        tick++
                        speak("Let go: ${recording.title}.")
                    }) { Text("LET GO") }
                }
            }
        }
    }
}
