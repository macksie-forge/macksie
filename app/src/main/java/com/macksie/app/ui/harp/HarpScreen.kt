package com.macksie.app.ui.harp
import com.macksie.app.ui.theme.MacksieEmptyState
import com.macksie.app.ui.theme.RoomPanel
import com.macksie.app.ui.theme.RoomRow
import com.macksie.app.ui.theme.MacksieTextField
import com.macksie.app.ui.theme.MacksieButton
import com.macksie.app.ui.theme.MacksieTextButton
import com.macksie.app.ui.theme.MacksieSecondaryButton

import android.net.Uri
import android.provider.OpenableColumns
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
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
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import com.macksie.app.harp.HarpCreatedEpisode
import com.macksie.app.harp.HarpCreatedShow
import com.macksie.app.harp.HarpDownload
import com.macksie.app.harp.HarpEpisode
import com.macksie.app.harp.HarpFeed
import com.macksie.app.harp.HarpLogic
import com.macksie.app.harp.HarpPlaylist
import com.macksie.app.harp.HarpRepository
import com.macksie.app.harp.HarpSavedShow
import com.macksie.app.harp.HarpTrack
import com.macksie.app.player.PlayerHost
import com.macksie.app.ui.theme.GoldPale
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * Harp — music and podcasts (Run #4, Lane 2): the Android face of
 * the Core's Harp, at parity with the desktop HarpPage for
 * listening. Search Podcast Index, open a show's episodes, save
 * shows, download episodes (the Core checks its daily trickle cap
 * before anything moves, and its refusal is shown in its own plain
 * words), and play through the house player with the Core's shared
 * playback state — resume position and speed are the same record
 * for podcasts and music, so a place saved here is the place the
 * desktop resumes from.
 *
 * The music shelf adds this run's named playlists: create, rename,
 * delete, add and remove tracks, reorder, and play from a playlist.
 * A member's own tracks can be deleted here too (a delete takes the
 * track out of queues, playlists and playback state with it).
 *
 * Run #5 adds the track edit the shelf was missing: EDIT TRACK on a
 * member's own track renames it through the Core's PATCH track road.
 * Title is the field a member edits — the Core's road carries no
 * artist or album, and its other fields (audio_ref, kind, duration)
 * are facts about the file, not words to rename. The Core re-signs
 * the edited track and answers with it; the new title then stands
 * on the shelf, in any playlist already on this screen that holds
 * the track, in this screen's now-playing line, and in the house
 * player's own now-playing name (the dock and the playback
 * notification read that) when it is the track playing. A refusal
 * is shown in the Core's own plain words.
 *
 * Run #6 brings podcast CREATION to the phone, on the same Core
 * roads the desktop uses: make a show, pick an audio file from
 * this phone for an episode (the file first rests in the Vault
 * through the Vault's own road, under its 50 MB limit for one
 * file, and the episode then names the stored file), and see the
 * show standing with the address of the feed this Core hosts for
 * it. Creation lives on this Core alone — nothing here sends a
 * show to Podcast Index or anywhere else.
 */
@Composable
fun HarpScreen(
    repository: HarpRepository,
    playerHost: PlayerHost,
    onBack: () -> Unit,
    commentsRepository: com.macksie.app.comments.ThreadCommentsRepository? = null,
) {
    val scope = rememberCoroutineScope()
    var notice by remember { mutableStateOf<String?>(null) }
    var term by remember { mutableStateOf("") }
    var feeds by remember { mutableStateOf<List<HarpFeed>>(emptyList()) }
    var selected by remember { mutableStateOf<HarpFeed?>(null) }
    var episodes by remember { mutableStateOf<List<HarpEpisode>>(emptyList()) }
    var savedShows by remember { mutableStateOf<List<HarpSavedShow>>(emptyList()) }
    var downloads by remember { mutableStateOf<List<HarpDownload>>(emptyList()) }
    var tracks by remember { mutableStateOf<List<HarpTrack>>(emptyList()) }
    var playlists by remember { mutableStateOf<List<HarpPlaylist>>(emptyList()) }
    var newPlaylistName by remember { mutableStateOf("") }
    var editingTrackId by remember { mutableStateOf<String?>(null) }
    var editTrackTitle by remember { mutableStateOf("") }
    var chosenPlaylistId by remember { mutableStateOf<String?>(null) }
    var myShows by remember { mutableStateOf<List<HarpCreatedShow>>(emptyList()) }
    var createdEpisodes by remember { mutableStateOf<Map<String, List<HarpCreatedEpisode>>>(emptyMap()) }
    var episodesOpenFor by remember { mutableStateOf<String?>(null) }
    var showTitle by remember { mutableStateOf("") }
    var showAuthor by remember { mutableStateOf("") }
    var showDescription by remember { mutableStateOf("") }
    var showLanguage by remember { mutableStateOf("") }
    var showCategories by remember { mutableStateOf("") }
    var episodeShowId by remember { mutableStateOf<String?>(null) }
    var episodeTitle by remember { mutableStateOf("") }
    var episodeDescription by remember { mutableStateOf("") }
    var pickedAudio by remember { mutableStateOf<PickedAudio?>(null) }
    var creating by remember { mutableStateOf(false) }
    val context = LocalContext.current
    var speed by remember { mutableFloatStateOf(1f) }
    var playingKey by remember { mutableStateOf<String?>(null) }
    var playingTitle by remember { mutableStateOf<String?>(null) }
    val playerState by playerHost.state.collectAsState()

    val audioPicker = rememberLauncherForActivityResult(
        ActivityResultContracts.OpenDocument(),
    ) { uri: Uri? ->
        if (uri == null) return@rememberLauncherForActivityResult
        pickedAudio = pickedAudioOf(context, uri)
        if (pickedAudio == null) {
            notice = "That file could not be read. Pick another audio file."
        }
    }

    fun refreshLibrary() {
        scope.launch {
            runCatching { repository.savedShows() }.onSuccess { savedShows = it }
            runCatching { repository.downloads() }.onSuccess { downloads = it }
            runCatching { repository.tracks() }.onSuccess { tracks = it }
            runCatching { repository.playlists() }.onSuccess { playlists = it }
            runCatching { repository.myShows() }.onSuccess { myShows = it }
        }
    }

    LaunchedEffect(Unit) { refreshLibrary() }

    fun savePlace() {
        val key = playingKey ?: return
        scope.launch {
            runCatching {
                repository.setPlayback(
                    key = key,
                    positionSeconds = playerState.positionMs / 1000,
                    durationSeconds = playerState.durationMs / 1000,
                    finished = false,
                    speed = speed,
                )
            }
        }
    }

    fun playPodcast(feed: HarpFeed, episode: HarpEpisode) {
        savePlace()
        val key = HarpLogic.episodeKey(feed.id, episode.id)
        scope.launch {
            val saved = runCatching { repository.playback(key) }.getOrNull()
            val resume = HarpLogic.resumeSeconds(saved)
            if (saved != null) {
                speed = HarpLogic.speedFloat(saved.speedMilli)
            }
            playingKey = key
            playingTitle = episode.title
            playerHost.play(
                episode.enclosureUrl,
                episode.title,
                feed.title,
                PlayerHost.Kind.AUDIO,
                live = false,
            )
            playerHost.player.setPlaybackSpeed(speed)
            if (resume > 0) playerHost.seekTo(resume * 1000)
        }
    }

    fun playTrack(track: HarpTrack) {
        val fileId = HarpLogic.vaultFileId(track.audioRef)
        if (fileId == null) {
            notice = "This track points to an external source. Open it from its original source."
            return
        }
        savePlace()
        scope.launch {
            val saved = runCatching { repository.playback(track.trackId) }.getOrNull()
            val resume = HarpLogic.resumeSeconds(saved)
            if (saved != null) {
                speed = HarpLogic.speedFloat(saved.speedMilli)
            }
            playingKey = track.trackId
            playingTitle = track.title
            playerHost.play(
                repository.vaultContentUrl(fileId),
                track.title,
                "Your music library",
                PlayerHost.Kind.AUDIO,
                live = false,
            )
            playerHost.player.setPlaybackSpeed(speed)
            if (resume > 0) playerHost.seekTo(resume * 1000)
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(horizontal = 24.dp, vertical = 16.dp)
            .verticalScroll(rememberScrollState()),
    ) {
        Row(modifier = Modifier.fillMaxWidth()) {
            MacksieTextButton(onClick = onBack) { Text("← Back") }
            Text("Harp", style = MaterialTheme.typography.titleMedium, color = GoldPale)
        }
        Text(
            "Find independent shows, save the ones you love, and listen — " +
                "your place and your speed are kept by your Core, for podcasts and music alike.",
            style = MaterialTheme.typography.bodyMedium,
        )
        Spacer(Modifier.height(12.dp))
        if (notice != null) {
            Text(notice!!, style = MaterialTheme.typography.bodyMedium)
            Spacer(Modifier.height(8.dp))
        }

        // -- Podcast search ------------------------------------------------
        MacksieTextField(
            value = term,
            onValueChange = { term = it },
            label = "Search podcasts",
            modifier = Modifier.fillMaxWidth(),
            singleLine = true,
        )
        Spacer(Modifier.height(8.dp))
        MacksieButton(
            onClick = {
                scope.launch {
                    runCatching { repository.searchPodcasts(term) }
                        .onSuccess { feeds = it; notice = null }
                        .onFailure { notice = it.message ?: "Search did not answer." }
                }
            },
            modifier = Modifier.fillMaxWidth(),
        ) { Text("Discover") }
        feeds.forEach { feed ->
            Spacer(Modifier.height(8.dp))
            RoomPanel(selected = selected?.id == feed.id) {
                HarpArtwork(repository, feed.image, feed.title)
                MacksieSecondaryButton(
                    onClick = {
                        selected = feed
                        scope.launch {
                            runCatching { repository.episodes(feed.id) }
                                .onSuccess { episodes = it }
                                .onFailure { notice = it.message ?: "Episodes did not answer." }
                        }
                    },
                    modifier = Modifier.fillMaxWidth(),
                ) { Text("${feed.title} — ${feed.episodeCount} episodes") }
            }
        }

        // -- Episodes of the chosen show -------------------------------------
        val feed = selected
        if (feed != null) {
            Spacer(Modifier.height(16.dp))
            HarpArtwork(repository, feed.image, feed.title)
            Text(feed.title, style = MaterialTheme.typography.titleMedium)
            if (savedShows.any { it.feedId == feed.id }) {
                MacksieSecondaryButton(onClick = {
                    scope.launch {
                        runCatching { repository.unsaveShow(feed.id) }
                            .onSuccess { refreshLibrary() }
                            .onFailure { notice = it.message }
                    }
                }) { Text("Saved — remove from your library") }
            } else {
                MacksieButton(onClick = {
                    scope.launch {
                        runCatching { repository.saveShow(feed) }
                            .onSuccess { refreshLibrary(); notice = "Show saved to your Harp library." }
                            .onFailure { notice = it.message }
                    }
                }) { Text("Save show to your library") }
            }
            episodes.forEach { episode ->
                Spacer(Modifier.height(8.dp))
                RoomRow {
                    HarpArtwork(repository, HarpLogic.episodeArtwork(episode, feed.image), episode.title)
                    Text(episode.title, style = MaterialTheme.typography.bodyLarge)
                    Row {
                        MacksieButton(onClick = { playPodcast(feed, episode) }) { Text("PLAY") }
                        MacksieSecondaryButton(onClick = {
                            scope.launch {
                                runCatching { repository.startDownload(feed.id, episode) }
                                    .onSuccess {
                                        refreshLibrary()
                                        notice = "Download started. Its progress stands in your downloads below."
                                    }
                                    .onFailure { error ->
                                        notice = if (HarpLogic.isTrickleCapMessage(error.message)) {
                                            HarpLogic.TRICKLE_CAP_WORDS
                                        } else {
                                            error.message ?: "That download could not start."
                                        }
                                    }
                            }
                        }) { Text("Download") }
                    }
                }
            }
        }

        // -- Now playing ------------------------------------------------------
        if (playingTitle != null) {
            Spacer(Modifier.height(16.dp))
            Text("Now playing", style = MaterialTheme.typography.labelMedium, color = GoldPale)
            Text(playingTitle!!, style = MaterialTheme.typography.bodyLarge)
            Row {
                MacksieSecondaryButton(onClick = { playerHost.toggle() }) {
                    Text(if (playerState.playing) "Pause" else "Resume")
                }
                MacksieSecondaryButton(onClick = { savePlace() }) { Text("Mark my place") }
            }
            Row {
                listOf(0.75f, 1f, 1.25f, 1.5f, 2f).forEach { option ->
                    MacksieTextButton(onClick = {
                        speed = option
                        playerHost.player.setPlaybackSpeed(option)
                        savePlace()
                    }) { Text("${option}×") }
                }
            }
        }

        // -- Saved shows ---------------------------------------------------------
        if (savedShows.isNotEmpty()) {
            Spacer(Modifier.height(16.dp))
            Text("Your podcast library", style = MaterialTheme.typography.labelMedium, color = GoldPale)
            savedShows.forEach { show ->
                Spacer(Modifier.height(8.dp))
                RoomPanel {
                    HarpArtwork(repository, show.image, show.title)
                    Text(show.title, style = MaterialTheme.typography.bodyLarge)
                    Row {
                        MacksieSecondaryButton(onClick = {
                            val asFeed = HarpFeed(
                                id = show.feedId,
                                title = show.title,
                                author = show.author,
                                description = show.description,
                                image = show.image,
                                url = show.feedUrl,
                                episodeCount = 0,
                            )
                            selected = asFeed
                            scope.launch {
                                runCatching { repository.episodes(show.feedId) }
                                    .onSuccess { episodes = it }
                                    .onFailure { notice = it.message }
                            }
                        }) { Text("Episodes") }
                        MacksieSecondaryButton(onClick = {
                            scope.launch {
                                runCatching { repository.unsaveShow(show.feedId) }
                                    .onSuccess { refreshLibrary() }
                                    .onFailure { notice = it.message }
                            }
                        }) { Text("Remove") }
                    }
                }
            }
        }

        // -- Downloads ------------------------------------------------------------
        if (downloads.isNotEmpty()) {
            Spacer(Modifier.height(16.dp))
            Text("Downloads — on this core", style = MaterialTheme.typography.labelMedium, color = GoldPale)
            downloads.forEach { download ->
                Spacer(Modifier.height(8.dp))
                RoomRow {
                    Text(download.title, style = MaterialTheme.typography.bodyLarge)
                    Text(HarpLogic.downloadLine(download), style = MaterialTheme.typography.bodySmall)
                }
            }
            MacksieSecondaryButton(onClick = { refreshLibrary() }) { Text("Refresh downloads") }
        }

        // -- Your own podcasts ---------------------------------------------------------
        Spacer(Modifier.height(16.dp))
        Text("Make your own podcast", style = MaterialTheme.typography.labelMedium, color = GoldPale)
        Text(
            "Start a show here, then add episodes from audio files on this phone. " +
                "Your Core hosts the show and its feed — the feed address stands under each show.",
            style = MaterialTheme.typography.bodyMedium,
        )
        Spacer(Modifier.height(8.dp))
        MacksieTextField(
            value = showTitle,
            onValueChange = { showTitle = it },
            label = "Show title",
            modifier = Modifier.fillMaxWidth(),
            singleLine = true,
        )
        Spacer(Modifier.height(8.dp))
        MacksieTextField(
            value = showAuthor,
            onValueChange = { showAuthor = it },
            label = "Your name, as the show's author",
            modifier = Modifier.fillMaxWidth(),
            singleLine = true,
        )
        Spacer(Modifier.height(8.dp))
        MacksieTextField(singleLine = false,
            value = showDescription,
            onValueChange = { showDescription = it },
            label = "What is the show about?",
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(8.dp))
        MacksieTextField(
            value = showLanguage,
            onValueChange = { showLanguage = it },
            label = "Language (leave empty for en)",
            modifier = Modifier.fillMaxWidth(),
            singleLine = true,
        )
        Spacer(Modifier.height(8.dp))
        MacksieTextField(
            value = showCategories,
            onValueChange = { showCategories = it },
            label = "Categories, separated by commas (up to 10)",
            modifier = Modifier.fillMaxWidth(),
            singleLine = true,
        )
        Spacer(Modifier.height(8.dp))
        MacksieButton(
            enabled = !creating,
            onClick = {
                val title = HarpLogic.cleanedShowTitle(showTitle)
                val author = HarpLogic.cleanedShowAuthor(showAuthor)
                val description = HarpLogic.cleanedShowDescription(showDescription)
                val language = HarpLogic.cleanedShowLanguage(showLanguage)
                val categories = HarpLogic.parsedShowCategories(showCategories)
                when {
                    title == null ->
                        notice = "A show needs a title — at least one letter, and at most 256 bytes."
                    author == null ->
                        notice = "A show needs an author — at least one letter, and at most 256 bytes."
                    description == null ->
                        notice = "Say what the show is about, in at least a few words and at most 4000 bytes."
                    language == null ->
                        notice = "The language needs to be a short tag like en or en-us."
                    categories.size > HarpLogic.MAX_SHOW_CATEGORIES ->
                        notice = "A show has at most 10 categories. Take a few out and try again."
                    else -> {
                        creating = true
                        scope.launch {
                            runCatching { repository.createShow(title, description, author, language, categories) }
                                .onSuccess { created ->
                                    myShows = myShows + created
                                    showTitle = ""
                                    showAuthor = ""
                                    showDescription = ""
                                    showLanguage = ""
                                    showCategories = ""
                                    episodeShowId = created.showId
                                    notice = "Show made. ${created.title} stands below — add its first episode."
                                }
                                .onFailure { notice = it.message ?: "That show could not be made." }
                            creating = false
                        }
                    }
                }
            },
            modifier = Modifier.fillMaxWidth(),
        ) { Text("Create show") }
        myShows.forEach { show ->
            Spacer(Modifier.height(12.dp))
            RoomPanel {
                Text(show.title, style = MaterialTheme.typography.bodyLarge)
                Text(
                    "by ${show.author}" +
                        if (show.categories.isNotEmpty()) "· ${show.categories.joinToString(", ")}" else "",
                    style = MaterialTheme.typography.bodySmall,
                )
                Text(
                    "Feed: ${repository.showFeedUrl(show.showId)}",
                    style = MaterialTheme.typography.bodySmall,
                )
                if (commentsRepository != null) {
                    Spacer(Modifier.height(8.dp))
                    com.macksie.app.ui.comments.ThreadCommentsPanel(
                        repository = commentsRepository,
                        surface = com.macksie.app.comments.ThreadCommentRoads.HARP,
                        first = show.showId,
                    )
                }
                HarpArtwork(repository, repository.createdShowArtworkUrl(show), show.title)
                if (episodesOpenFor != show.showId) {
                    MacksieSecondaryButton(onClick = {
                        episodesOpenFor = show.showId
                        scope.launch {
                            runCatching { repository.createdEpisodes(show.showId) }
                                .onSuccess { createdEpisodes = createdEpisodes + (show.showId to it) }
                                .onFailure { notice = it.message ?: "Episodes did not answer." }
                        }
                    }) { Text("Episodes") }
                } else {
                    val ownEpisodes = createdEpisodes[show.showId] ?: emptyList()
                    if (ownEpisodes.isEmpty()) {
                        MacksieEmptyState(
                            sentence = "No episodes stand in this show yet. Add the first one below.",
                            compact = true,
                        )
                    }
                    ownEpisodes.forEach { episode ->
                        Spacer(Modifier.height(8.dp))
                        Text(episode.title, style = MaterialTheme.typography.bodyLarge)
                        if (episode.description.isNotBlank()) {
                            Text(episode.description, style = MaterialTheme.typography.bodySmall)
                        }
                        Row {
                            MacksieButton(onClick = {
                                playingKey = HarpLogic.createdEpisodeKey(show.showId, episode.episodeId)
                                playingTitle = episode.title
                                playerHost.play(
                                    repository.createdEpisodeAudioUrl(show.showId, episode.episodeId),
                                    episode.title,
                                    show.title,
                                    PlayerHost.Kind.AUDIO,
                                    live = false,
                                )
                            }) { Text("PLAY") }
                            MacksieSecondaryButton(onClick = {
                                scope.launch {
                                    runCatching { repository.startCreatedDownload(show, episode) }
                                        .onSuccess {
                                            refreshLibrary()
                                            notice = "Download started. Its progress stands in your downloads below."
                                        }
                                        .onFailure { error ->
                                            notice = if (HarpLogic.isTrickleCapMessage(error.message)) {
                                                HarpLogic.TRICKLE_CAP_WORDS
                                            } else {
                                                error.message ?: "That download could not start."
                                            }
                                        }
                                }
                            }) { Text("Download") }
                        }
                    }
                }
                if (episodeShowId != show.showId) {
                    MacksieSecondaryButton(onClick = {
                        episodeShowId = show.showId
                        pickedAudio = null
                    }) { Text("Add an episode") }
                } else {
                    Spacer(Modifier.height(8.dp))
                    MacksieTextField(
                        value = episodeTitle,
                        onValueChange = { episodeTitle = it },
                        label = "Episode title",
                        modifier = Modifier.fillMaxWidth(),
                        singleLine = true,
                    )
                    Spacer(Modifier.height(8.dp))
                    MacksieTextField(singleLine = false,
                        value = episodeDescription,
                        onValueChange = { episodeDescription = it },
                        label = "What is this episode about? (can be left empty)",
                        modifier = Modifier.fillMaxWidth(),
                    )
                    Spacer(Modifier.height(8.dp))
                    val picked = pickedAudio
                    Text(
                        if (picked != null) {
                            "Audio: ${picked.name}"
                        } else {
                            "No audio picked yet. An episode's audio rests in your Vault, " +
                                "and one file can be up to 50 MB."
                        },
                        style = MaterialTheme.typography.bodySmall,
                    )
                    Row {
                        MacksieSecondaryButton(onClick = { audioPicker.launch(arrayOf("audio/*")) }) {
                            Text("Pick an audio file")
                        }
                        MacksieSecondaryButton(onClick = {
                            episodeShowId = null
                            pickedAudio = null
                        }) { Text("Not now") }
                    }
                    MacksieButton(
                        enabled = picked != null && !creating,
                        onClick = {
                            val audio = picked ?: return@MacksieButton
                            val title = HarpLogic.cleanedEpisodeTitle(episodeTitle)
                            val description = HarpLogic.cleanedEpisodeDescription(episodeDescription)
                            val contentType = HarpLogic.episodeContentType(audio.mimeType, audio.name)
                            when {
                                title == null ->
                                    notice = "An episode needs a title — at least one letter, and at most 256 bytes."
                                description == null ->
                                    notice = "The episode description is too long — at most 4000 bytes."
                                HarpLogic.episodeAudioTooLarge(audio.sizeBytes) ->
                                    notice = HarpLogic.EPISODE_AUDIO_TOO_LARGE_WORDS
                                contentType == null ->
                                    notice = "That file does not look like an audio file. Pick an audio recording."
                                else -> {
                                    creating = true
                                    scope.launch {
                                        runCatching {
                                            val bytes = withContext(Dispatchers.IO) {
                                                context.contentResolver.openInputStream(audio.uri)
                                                    ?.use { it.readBytes() }
                                                    ?: throw IllegalStateException("That file could not be read.")
                                            }
                                            val stored = repository.uploadEpisodeAudio(audio.name, contentType, bytes)
                                            repository.addEpisode(
                                                showId = show.showId,
                                                title = title,
                                                description = description,
                                                audioFileId = stored.fileId,
                                                durationSeconds = HarpLogic.durationSeconds(audio.durationMillis),
                                            )
                                        }
                                            .onSuccess {
                                                episodeTitle = ""
                                                episodeDescription = ""
                                                pickedAudio = null
                                                episodeShowId = null
                                                notice = "Episode added to ${show.title}. It is in the show's feed now."
                                            }
                                            .onFailure { notice = it.message ?: "That episode could not be added." }
                                        creating = false
                                    }
                                }
                            }
                        },
                        modifier = Modifier.fillMaxWidth(),
                    ) { Text(if (creating) "Adding…" else "Add episode") }
                }
            }
        }

        // -- Music shelf --------------------------------------------------------------
        Spacer(Modifier.height(16.dp))
        Text("Your music library", style = MaterialTheme.typography.labelMedium, color = GoldPale)
        if (tracks.isEmpty()) {
            MacksieEmptyState(
                sentence = "No tracks stand in this Core's Harp yet. Add one from an audio file in your Vault on the desktop, then return here.",
            )
        }
        tracks.forEach { track ->
            Spacer(Modifier.height(8.dp))
            RoomPanel {
                Text(track.title, style = MaterialTheme.typography.bodyLarge)
                Text(
                    "${track.kind} · ${track.durationSeconds / 60} min · signed on this Core",
                    style = MaterialTheme.typography.bodySmall,
                )
                Row {
                    MacksieButton(onClick = { playTrack(track) }) { Text("PLAY") }
                    MacksieSecondaryButton(onClick = {
                        scope.launch {
                            runCatching { repository.appendToQueue(track.trackId) }
                                .onSuccess { notice = "Added to your listening queue." }
                                .onFailure { notice = it.message }
                        }
                    }) { Text("Queue") }
                }
                Row {
                    val target = playlists.firstOrNull { it.playlistId == chosenPlaylistId }
                    MacksieSecondaryButton(
                        onClick = {
                            if (target == null) {
                                notice = "Choose a playlist below first, then add this track to it."
                            } else {
                                scope.launch {
                                    runCatching { repository.addToPlaylist(target.playlistId, track.trackId) }
                                        .onSuccess { refreshLibrary(); notice = "Added to ${target.name}." }
                                        .onFailure { notice = it.message }
                                }
                            }
                        },
                    ) { Text("Add to playlist") }
                    MacksieSecondaryButton(onClick = {
                        editingTrackId = track.trackId
                        editTrackTitle = track.title
                    }) { Text("Edit track") }
                }
                Row {
                    MacksieSecondaryButton(onClick = {
                        scope.launch {
                            runCatching { repository.deleteTrack(track.trackId) }
                                .onSuccess {
                                    if (editingTrackId == track.trackId) editingTrackId = null
                                    refreshLibrary()
                                    notice = "Track deleted — its queue, playlist and playback entries went with it."
                                }
                                .onFailure { notice = it.message }
                        }
                    }) { Text("Delete track") }
                }
                if (editingTrackId == track.trackId) {
                    Spacer(Modifier.height(8.dp))
                    MacksieTextField(
                        value = editTrackTitle,
                        onValueChange = { editTrackTitle = it },
                        label = "Track title",
                        modifier = Modifier.fillMaxWidth(),
                        singleLine = true,
                    )
                    Spacer(Modifier.height(8.dp))
                    Row {
                        MacksieButton(
                            enabled = HarpLogic.cleanedTrackTitle(editTrackTitle) != null,
                            onClick = {
                                val title = HarpLogic.cleanedTrackTitle(editTrackTitle)
                                if (title == null) {
                                    notice = "A track title needs at least one letter, and at most 256 bytes."
                                } else {
                                    scope.launch {
                                        runCatching { repository.updateTrack(track.trackId, title) }
                                            .onSuccess { updated ->
                                                tracks = HarpLogic.withRenamedTrack(tracks, updated)
                                                playlists = HarpLogic.withRenamedTrackInPlaylists(playlists, updated)
                                                playingTitle = HarpLogic.renamedPlayingTitle(playingKey, playingTitle, updated)
                                                if (playingKey == updated.trackId) {
                                                    playerHost.retitleNowPlaying(updated.title)
                                                }
                                                editingTrackId = null
                                                notice = "Track renamed. ${updated.title} stands."
                                            }
                                            .onFailure { notice = it.message ?: "That track could not be renamed." }
                                    }
                                }
                            },
                        ) { Text("Save new title") }
                        MacksieSecondaryButton(onClick = { editingTrackId = null }) { Text("Keep it as it was") }
                    }
                }
            }
        }

        // -- Playlists ---------------------------------------------------------------------
        Spacer(Modifier.height(16.dp))
        Text("Your playlists", style = MaterialTheme.typography.labelMedium, color = GoldPale)
        MacksieTextField(
            value = newPlaylistName,
            onValueChange = { newPlaylistName = it },
            label = "New playlist name",
            modifier = Modifier.fillMaxWidth(),
            singleLine = true,
        )
        Spacer(Modifier.height(8.dp))
        MacksieButton(
            onClick = {
                scope.launch {
                    runCatching { repository.createPlaylist(newPlaylistName) }
                        .onSuccess { newPlaylistName = ""; refreshLibrary() }
                        .onFailure { notice = it.message }
                }
            },
            modifier = Modifier.fillMaxWidth(),
        ) { Text("Create playlist") }
        playlists.forEach { playlist ->
            Spacer(Modifier.height(12.dp))
            RoomPanel {
                Row {
                    Text(playlist.name, style = MaterialTheme.typography.bodyLarge)
                    MacksieTextButton(onClick = { chosenPlaylistId = playlist.playlistId }) {
                        Text(if (chosenPlaylistId == playlist.playlistId) "Chosen for adding" else "Choose")
                    }
                }
                playlist.tracks.forEachIndexed { index, track ->
                    Row {
                        Text("${index + 1}. ${track.title}", style = MaterialTheme.typography.bodyMedium)
                        MacksieTextButton(onClick = { playTrack(track) }) { Text("PLAY") }
                        MacksieTextButton(onClick = {
                            val wanted = HarpLogic.moved(playlist.trackIds, index, -1)
                            scope.launch {
                                runCatching { repository.reorderPlaylist(playlist.playlistId, wanted) }
                                    .onSuccess { refreshLibrary() }
                                    .onFailure { notice = it.message }
                            }
                        }) { Text("Up") }
                        MacksieTextButton(onClick = {
                            val wanted = HarpLogic.moved(playlist.trackIds, index, 1)
                            scope.launch {
                                runCatching { repository.reorderPlaylist(playlist.playlistId, wanted) }
                                    .onSuccess { refreshLibrary() }
                                    .onFailure { notice = it.message }
                            }
                        }) { Text("Down") }
                        MacksieTextButton(onClick = {
                            scope.launch {
                                runCatching { repository.removeFromPlaylist(playlist.playlistId, track.trackId) }
                                    .onSuccess { refreshLibrary() }
                                    .onFailure { notice = it.message }
                            }
                        }) { Text("Remove") }
                    }
                }
                if (playlist.tracks.isNotEmpty()) {
                    MacksieSecondaryButton(onClick = { playTrack(playlist.tracks.first()) }) {
                        Text("Play from this playlist")
                    }
                }
                Row {
                    MacksieSecondaryButton(onClick = {
                        scope.launch {
                            runCatching { repository.deletePlaylist(playlist.playlistId) }
                                .onSuccess { refreshLibrary() }
                                .onFailure { notice = it.message }
                        }
                    }) { Text("Delete playlist") }
                }
            }
        }

        Spacer(Modifier.height(16.dp))
        Text(
            "Podcast discovery is provided by Podcast Index. Shows you make here live on " +
                "your own Core, with a feed your Core hosts — this app does not send them " +
                "to Podcast Index or anywhere else.",
            style = MaterialTheme.typography.bodySmall,
        )
        Spacer(Modifier.height(24.dp))
    }
}

private data class PickedAudio(
    val uri: Uri,
    val name: String,
    val sizeBytes: Long,
    val mimeType: String?,
    val durationMillis: Long,
)

/** A picked audio file's facts, from the phone's own books: its
 *  name and size, its type, and its playing length when the phone
 *  can read one. An unknown size reads as -1 (the Core's own
 *  limit still guards the upload), an unknown length as 0. */
private fun pickedAudioOf(context: android.content.Context, uri: Uri): PickedAudio? {
    val resolver = context.contentResolver
    var name = "episode-audio"
    var size = -1L
    runCatching {
        resolver.query(uri, null, null, null, null)?.use { cursor ->
            if (cursor.moveToFirst()) {
                val nameIndex = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                if (nameIndex >= 0) cursor.getString(nameIndex)?.takeIf { it.isNotBlank() }?.let { name = it }
                val sizeIndex = cursor.getColumnIndex(OpenableColumns.SIZE)
                if (sizeIndex >= 0 && !cursor.isNull(sizeIndex)) size = cursor.getLong(sizeIndex)
            }
        }
    }
    val duration = runCatching {
        val retriever = android.media.MediaMetadataRetriever()
        try {
            retriever.setDataSource(context, uri)
            retriever.extractMetadata(android.media.MediaMetadataRetriever.METADATA_KEY_DURATION)
                ?.toLongOrNull() ?: 0L
        } finally {
            retriever.release()
        }
    }.getOrDefault(0L)
    return PickedAudio(uri, name, size, resolver.getType(uri), duration)
}

/** A show's or episode's art (Run #9, Lane C), where the data
 *  carries it: the Podcast Index art a feed or episode names, a
 *  saved show's image, or a created show's Vault artwork. Loaded
 *  through the repository (Core art rides with the session, web
 *  art is fetched plainly); when nothing decodes, nothing stands —
 *  the title alone carries the row, as before. */
@Composable
private fun HarpArtwork(repository: HarpRepository, url: String?, contentDescription: String) {
    if (url.isNullOrBlank()) return
    var bitmap by remember(url) { mutableStateOf<android.graphics.Bitmap?>(null) }
    LaunchedEffect(url) { bitmap = repository.artworkBitmap(url) }
    val image = bitmap ?: return
    Image(
        bitmap = image.asImageBitmap(),
        contentDescription = contentDescription,
        contentScale = ContentScale.Crop,
        modifier = Modifier.size(56.dp),
    )
}
