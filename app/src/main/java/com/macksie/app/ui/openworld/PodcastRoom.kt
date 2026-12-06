package com.macksie.app.ui.openworld
import com.macksie.app.ui.theme.MacksieTextField
import com.macksie.app.ui.theme.MacksieButton
import com.macksie.app.ui.theme.MacksieTextButton

import android.content.Intent
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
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
import com.macksie.app.podcast.ParsedFeed
import com.macksie.app.podcast.PodcastRepository
import com.macksie.app.podcast.ShelfFeed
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
 * The Podcast Room (APP-OPEN-WORLD.md Slice 5), standing at the
 * Herald's space (8): a shelf of voices the reader shelved
 * themselves — by address, or carried in and out as an OPML file,
 * in the website room's exact shape. Feeds are read through the
 * entrance's gated road and parsed on the phone; the shelf itself
 * never leaves the phone.
 *
 * An episode plays in the house player where it stands
 * (completion item (b)); opening at its source remains, one tap
 * further, for whoever wants the source itself. The Herald's
 * other half — the news — now stands in the same room
 * (HeraldRoom): this room is the Herald's podcast section now.
 */
@Composable
fun PodcastRoom(
    repository: PodcastRepository,
    playerHost: com.macksie.app.player.PlayerHost? = null,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var shelf by remember { mutableStateOf<List<ShelfFeed>>(emptyList()) }
    var shelfRead by remember { mutableStateOf(false) }
    var urlField by remember { mutableStateOf("") }
    var message by remember { mutableStateOf<String?>(null) }

    LaunchedEffect(Unit) {
        shelf = runCatching { repository.shelf() }.getOrDefault(emptyList())
        shelfRead = true
    }

    val exportOpml = rememberLauncherForActivityResult(
        ActivityResultContracts.CreateDocument("text/x-opml"),
    ) { uri ->
        if (uri != null) {
            scope.launch {
                runCatching {
                    val text = repository.exportOpml()
                    withContext(Dispatchers.IO) {
                        context.contentResolver.openOutputStream(uri)?.use {
                            it.write(text.toByteArray(Charsets.UTF_8))
                        } ?: throw IllegalStateException("closed")
                    }
                }.fold(
                    onSuccess = { message = "⤓ The shelf is carried out." },
                    onFailure = { message = "✕ That file could not be written." },
                )
            }
        }
    }
    val importOpml = rememberLauncherForActivityResult(
        ActivityResultContracts.OpenDocument(),
    ) { uri ->
        if (uri != null) {
            scope.launch {
                val text = withContext(Dispatchers.IO) {
                    runCatching {
                        context.contentResolver.openInputStream(uri)
                            ?.bufferedReader()?.readText()
                    }.getOrNull()
                }
                if (text == null) {
                    message = "✕ That file could not be read."
                } else {
                    runCatching { repository.importOpml(text) }.fold(
                        onSuccess = { added ->
                            message = if (added > 0) {
                                "⤒ $added shelved from the file."
                            } else {
                                "✕ Nothing new in that file."
                            }
                            if (added > 0) {
                                shelf = runCatching { repository.shelf() }
                                    .getOrDefault(shelf)
                            }
                        },
                        onFailure = { message = "✕ That file could not be read." },
                    )
                }
            }
        }
    }

    LazyColumn(modifier = Modifier.fillMaxSize()) {
        item {
            Text(
                "A shelf of voices you keep yourself. An episode plays here, where it stands.",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
            Spacer(Modifier.height(12.dp))
            MacksieTextField(
                value = urlField,
                onValueChange = { urlField = it },
                modifier = Modifier.fillMaxWidth(),
                label = "Podcast feed address",
                placeholder = "https://…/feed.xml",
                singleLine = true,
            )
            Spacer(Modifier.height(8.dp))
            Row {
                MacksieButton(onClick = {
                    val address = urlField.trim()
                    if (address.isEmpty()) {
                        message = "✕ Write the feed address first — the address box is empty."
                    } else {
                        scope.launch {
                            runCatching { repository.shelve(address) }.fold(
                                onSuccess = {
                                    shelf = it
                                    urlField = ""
                                    message = "⤒ ✓ Shelved."
                                },
                                onFailure = { message = "✕ ${it.message ?: "That feed could not be shelved."}" },
                            )
                        }
                    }
                }) { Text("⤒ SHELVE") }
                Spacer(Modifier.size(12.dp))
                MacksieTextButton(onClick = {
                    exportOpml.launch("macksie-podcast-shelf.opml")
                }) { Text("⤓ OPML") }
                MacksieTextButton(onClick = {
                    importOpml.launch(arrayOf("*/*"))
                }) { Text("⤒ OPML") }
            }
            val said = message
            if (said != null) {
                Spacer(Modifier.height(8.dp))
                Text(said, style = MaterialTheme.typography.bodyMedium, color = GoldBright)
            }
            Spacer(Modifier.height(16.dp))
        }
        if (shelfRead && shelf.isEmpty()) {
            item {
                Text(
                    "◎ · · ·",
                    style = MaterialTheme.typography.titleMedium,
                    color = GoldPale,
                )
                Spacer(Modifier.height(4.dp))
                Text(
                    "No voices shelved yet. Shelve a feed by its address, or carry a shelf in as a file.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                )
            }
        }
        items(shelf, key = { it.url }) { feed ->
            PodcastFeedSection(
                repository = repository,
                feed = feed,
                playerHost = playerHost,
                onUnshelve = {
                    scope.launch {
                        runCatching { repository.unshelve(feed.url) }
                            .onSuccess { shelf = it }
                    }
                },
            )
        }
    }
}

@Composable
private fun PodcastFeedSection(
    repository: PodcastRepository,
    feed: ShelfFeed,
    onUnshelve: () -> Unit,
    playerHost: com.macksie.app.player.PlayerHost? = null,
) {
    var attempt by remember(feed.url) { mutableIntStateOf(0) }
    var parsed by remember(feed.url) { mutableStateOf<ParsedFeed?>(null) }
    var failure by remember(feed.url) { mutableStateOf<String?>(null) }
    LaunchedEffect(feed.url, attempt) {
        failure = null
        runCatching { repository.load(feed) }.fold(
            onSuccess = { parsed = it },
            onFailure = { failure = it.message ?: "That feed could not be read." },
        )
    }
    val context = LocalContext.current
    Column(modifier = Modifier.fillMaxWidth().padding(vertical = 8.dp)) {
        Row(modifier = Modifier.fillMaxWidth()) {
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    parsed?.title?.ifBlank { null } ?: feed.title.ifBlank { feed.url },
                    style = MaterialTheme.typography.titleMedium,
                    color = GoldPale,
                )
                Text(
                    feed.url,
                    style = MaterialTheme.typography.bodySmall,
                    color = VioletPale,
                )
            }
            MacksieTextButton(onClick = onUnshelve) { Text("✕ REMOVE") }
        }
        Spacer(Modifier.height(4.dp))
        val read = parsed
        val refused = failure
        when {
            refused != null -> {
                Text(
                    "◎ ✕ $refused",
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                )
                MacksieTextButton(onClick = { attempt++ }) { Text("↻ Try again") }
            }
            read == null -> Text(
                "◎ ◔",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
            read.episodes.isEmpty() -> Text(
                "◎ · · ·",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
            else -> {
                for (episode in read.episodes.take(100)) {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable {
                                if (playerHost != null) {
                                    playerHost.play(
                                        address = episode.audioUrl,
                                        title = episode.title,
                                        subtitle = parsed?.title?.ifBlank { null }
                                            ?: feed.title,
                                        kind = com.macksie.app.player.PlayerHost.Kind.AUDIO,
                                        live = false,
                                    )
                                } else {
                                    runCatching {
                                        context.startActivity(
                                            Intent(Intent.ACTION_VIEW, Uri.parse(episode.audioUrl)),
                                        )
                                    }
                                }
                            }
                            .padding(vertical = 6.dp),
                    ) {
                        Text(
                            episode.title +
                                (episode.dateMs?.let { " · ${podcastDay(it)}" } ?: ""),
                            style = MaterialTheme.typography.titleSmall,
                            color = GoldPale,
                        )
                        if (episode.description.isNotBlank()) {
                            Spacer(Modifier.height(2.dp))
                            Text(
                                episode.description,
                                style = MaterialTheme.typography.bodyMedium,
                                color = VioletPale,
                            )
                        }
                        Text(
                            if (playerHost != null) "▶ PLAY" else "▶ OPENS AT ITS SOURCE",
                            style = MaterialTheme.typography.bodySmall,
                            color = GoldBright,
                        )
                    }
                }
            }
        }
    }
}

private fun podcastDay(ms: Long): String =
    SimpleDateFormat("yyyy-MM-dd", Locale.US).format(Date(ms))
