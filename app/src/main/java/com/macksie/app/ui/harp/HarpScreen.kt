package com.macksie.app.ui.harp

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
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
import androidx.compose.ui.unit.dp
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
import kotlinx.coroutines.launch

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
 * Podcast CREATION stands only on the desktop in this run — it is
 * not hidden, it is simply not built here, and the screen says so.
 */
@Composable
fun HarpScreen(
    repository: HarpRepository,
    playerHost: PlayerHost,
    onBack: () -> Unit,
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
    var speed by remember { mutableFloatStateOf(1f) }
    var playingKey by remember { mutableStateOf<String?>(null) }
    var playingTitle by remember { mutableStateOf<String?>(null) }
    val playerState by playerHost.state.collectAsState()

    fun refreshLibrary() {
        scope.launch {
            runCatching { repository.savedShows() }.onSuccess { savedShows = it }
            runCatching { repository.downloads() }.onSuccess { downloads = it }
            runCatching { repository.tracks() }.onSuccess { tracks = it }
            runCatching { repository.playlists() }.onSuccess { playlists = it }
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
            TextButton(onClick = onBack) { Text("← BACK") }
            Text("HARP", style = MaterialTheme.typography.titleMedium, color = GoldPale)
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
        OutlinedTextField(
            value = term,
            onValueChange = { term = it },
            label = { Text("Search podcasts") },
            modifier = Modifier.fillMaxWidth(),
            singleLine = true,
        )
        Spacer(Modifier.height(8.dp))
        Button(
            onClick = {
                scope.launch {
                    runCatching { repository.searchPodcasts(term) }
                        .onSuccess { feeds = it; notice = null }
                        .onFailure { notice = it.message ?: "Search did not answer." }
                }
            },
            modifier = Modifier.fillMaxWidth(),
        ) { Text("DISCOVER") }
        feeds.forEach { feed ->
            Spacer(Modifier.height(8.dp))
            OutlinedButton(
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

        // -- Episodes of the chosen show -------------------------------------
        val feed = selected
        if (feed != null) {
            Spacer(Modifier.height(16.dp))
            Text(feed.title, style = MaterialTheme.typography.titleMedium)
            if (savedShows.any { it.feedId == feed.id }) {
                OutlinedButton(onClick = {
                    scope.launch {
                        runCatching { repository.unsaveShow(feed.id) }
                            .onSuccess { refreshLibrary() }
                            .onFailure { notice = it.message }
                    }
                }) { Text("SAVED — REMOVE FROM YOUR LIBRARY") }
            } else {
                Button(onClick = {
                    scope.launch {
                        runCatching { repository.saveShow(feed) }
                            .onSuccess { refreshLibrary(); notice = "Show saved to your Harp library." }
                            .onFailure { notice = it.message }
                    }
                }) { Text("SAVE SHOW TO YOUR LIBRARY") }
            }
            episodes.forEach { episode ->
                Spacer(Modifier.height(8.dp))
                Text(episode.title, style = MaterialTheme.typography.bodyLarge)
                Row {
                    Button(onClick = { playPodcast(feed, episode) }) { Text("PLAY") }
                    OutlinedButton(onClick = {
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
                    }) { Text("DOWNLOAD") }
                }
            }
        }

        // -- Now playing ------------------------------------------------------
        if (playingTitle != null) {
            Spacer(Modifier.height(16.dp))
            Text("NOW PLAYING", style = MaterialTheme.typography.labelMedium, color = GoldPale)
            Text(playingTitle!!, style = MaterialTheme.typography.bodyLarge)
            Row {
                OutlinedButton(onClick = { playerHost.toggle() }) {
                    Text(if (playerState.playing) "PAUSE" else "RESUME")
                }
                OutlinedButton(onClick = { savePlace() }) { Text("MARK MY PLACE") }
            }
            Row {
                listOf(0.75f, 1f, 1.25f, 1.5f, 2f).forEach { option ->
                    TextButton(onClick = {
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
            Text("YOUR PODCAST LIBRARY", style = MaterialTheme.typography.labelMedium, color = GoldPale)
            savedShows.forEach { show ->
                Spacer(Modifier.height(8.dp))
                Text(show.title, style = MaterialTheme.typography.bodyLarge)
                Row {
                    OutlinedButton(onClick = {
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
                    }) { Text("EPISODES") }
                    OutlinedButton(onClick = {
                        scope.launch {
                            runCatching { repository.unsaveShow(show.feedId) }
                                .onSuccess { refreshLibrary() }
                                .onFailure { notice = it.message }
                        }
                    }) { Text("REMOVE") }
                }
            }
        }

        // -- Downloads ------------------------------------------------------------
        if (downloads.isNotEmpty()) {
            Spacer(Modifier.height(16.dp))
            Text("DOWNLOADS — ON THIS CORE", style = MaterialTheme.typography.labelMedium, color = GoldPale)
            downloads.forEach { download ->
                Spacer(Modifier.height(8.dp))
                Text(download.title, style = MaterialTheme.typography.bodyLarge)
                Text(HarpLogic.downloadLine(download), style = MaterialTheme.typography.bodySmall)
            }
            OutlinedButton(onClick = { refreshLibrary() }) { Text("REFRESH DOWNLOADS") }
        }

        // -- Music shelf --------------------------------------------------------------
        Spacer(Modifier.height(16.dp))
        Text("YOUR MUSIC LIBRARY", style = MaterialTheme.typography.labelMedium, color = GoldPale)
        if (tracks.isEmpty()) {
            Text(
                "No tracks stand in this Core's Harp yet. Add one from an audio file in your Vault on the desktop, then return here.",
                style = MaterialTheme.typography.bodyMedium,
            )
        }
        tracks.forEach { track ->
            Spacer(Modifier.height(8.dp))
            Text(track.title, style = MaterialTheme.typography.bodyLarge)
            Text(
                "${track.kind} · ${track.durationSeconds / 60} min · signed on this Core",
                style = MaterialTheme.typography.bodySmall,
            )
            Row {
                Button(onClick = { playTrack(track) }) { Text("PLAY") }
                OutlinedButton(onClick = {
                    scope.launch {
                        runCatching { repository.appendToQueue(track.trackId) }
                            .onSuccess { notice = "Added to your listening queue." }
                            .onFailure { notice = it.message }
                    }
                }) { Text("QUEUE") }
            }
            Row {
                val target = playlists.firstOrNull { it.playlistId == chosenPlaylistId }
                OutlinedButton(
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
                ) { Text("ADD TO PLAYLIST") }
                OutlinedButton(onClick = {
                    editingTrackId = track.trackId
                    editTrackTitle = track.title
                }) { Text("EDIT TRACK") }
            }
            Row {
                OutlinedButton(onClick = {
                    scope.launch {
                        runCatching { repository.deleteTrack(track.trackId) }
                            .onSuccess {
                                if (editingTrackId == track.trackId) editingTrackId = null
                                refreshLibrary()
                                notice = "Track deleted — its queue, playlist and playback entries went with it."
                            }
                            .onFailure { notice = it.message }
                    }
                }) { Text("DELETE TRACK") }
            }
            if (editingTrackId == track.trackId) {
                Spacer(Modifier.height(8.dp))
                OutlinedTextField(
                    value = editTrackTitle,
                    onValueChange = { editTrackTitle = it },
                    label = { Text("Track title") },
                    modifier = Modifier.fillMaxWidth(),
                    singleLine = true,
                )
                Spacer(Modifier.height(8.dp))
                Row {
                    Button(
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
                    ) { Text("SAVE NEW TITLE") }
                    OutlinedButton(onClick = { editingTrackId = null }) { Text("KEEP IT AS IT WAS") }
                }
            }
        }

        // -- Playlists ---------------------------------------------------------------------
        Spacer(Modifier.height(16.dp))
        Text("YOUR PLAYLISTS", style = MaterialTheme.typography.labelMedium, color = GoldPale)
        OutlinedTextField(
            value = newPlaylistName,
            onValueChange = { newPlaylistName = it },
            label = { Text("New playlist name") },
            modifier = Modifier.fillMaxWidth(),
            singleLine = true,
        )
        Spacer(Modifier.height(8.dp))
        Button(
            onClick = {
                scope.launch {
                    runCatching { repository.createPlaylist(newPlaylistName) }
                        .onSuccess { newPlaylistName = ""; refreshLibrary() }
                        .onFailure { notice = it.message }
                }
            },
            modifier = Modifier.fillMaxWidth(),
        ) { Text("CREATE PLAYLIST") }
        playlists.forEach { playlist ->
            Spacer(Modifier.height(12.dp))
            Row {
                Text(playlist.name, style = MaterialTheme.typography.bodyLarge)
                TextButton(onClick = { chosenPlaylistId = playlist.playlistId }) {
                    Text(if (chosenPlaylistId == playlist.playlistId) "CHOSEN FOR ADDING" else "CHOOSE")
                }
            }
            playlist.tracks.forEachIndexed { index, track ->
                Row {
                    Text("${index + 1}. ${track.title}", style = MaterialTheme.typography.bodyMedium)
                    TextButton(onClick = { playTrack(track) }) { Text("PLAY") }
                    TextButton(onClick = {
                        val wanted = HarpLogic.moved(playlist.trackIds, index, -1)
                        scope.launch {
                            runCatching { repository.reorderPlaylist(playlist.playlistId, wanted) }
                                .onSuccess { refreshLibrary() }
                                .onFailure { notice = it.message }
                        }
                    }) { Text("UP") }
                    TextButton(onClick = {
                        val wanted = HarpLogic.moved(playlist.trackIds, index, 1)
                        scope.launch {
                            runCatching { repository.reorderPlaylist(playlist.playlistId, wanted) }
                                .onSuccess { refreshLibrary() }
                                .onFailure { notice = it.message }
                        }
                    }) { Text("DOWN") }
                    TextButton(onClick = {
                        scope.launch {
                            runCatching { repository.removeFromPlaylist(playlist.playlistId, track.trackId) }
                                .onSuccess { refreshLibrary() }
                                .onFailure { notice = it.message }
                        }
                    }) { Text("REMOVE") }
                }
            }
            if (playlist.tracks.isNotEmpty()) {
                OutlinedButton(onClick = { playTrack(playlist.tracks.first()) }) {
                    Text("PLAY FROM THIS PLAYLIST")
                }
            }
            Row {
                OutlinedButton(onClick = {
                    scope.launch {
                        runCatching { repository.deletePlaylist(playlist.playlistId) }
                            .onSuccess { refreshLibrary() }
                            .onFailure { notice = it.message }
                    }
                }) { Text("DELETE PLAYLIST") }
            }
        }

        Spacer(Modifier.height(16.dp))
        Text(
            "Podcast discovery is provided by Podcast Index. Creating a podcast of your own " +
                "stands on the desktop Harp in this run — it is not built into this app yet.",
            style = MaterialTheme.typography.bodySmall,
        )
        Spacer(Modifier.height(24.dp))
    }
}
