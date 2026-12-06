package com.macksie.app.ui.openworld
import com.macksie.app.ui.theme.MacksieButton
import com.macksie.app.ui.theme.MacksieTextButton

import android.content.Intent
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.net.Uri
import androidx.compose.foundation.Image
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
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import com.macksie.app.herald.HeraldPiece
import com.macksie.app.herald.HeraldRepository
import com.macksie.app.herald.HeraldWire
import com.macksie.app.herald.MyColumn
import com.macksie.app.herald.NewsFeed
import com.macksie.app.herald.NewsReading
import com.macksie.app.podcast.PodcastRepository
import com.macksie.app.player.PlayerHost
import com.macksie.app.porch.EntranceRepository
import com.macksie.app.troll.TrollRepository
import com.macksie.app.ui.theme.GoldBright
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.VioletPale
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.net.HttpURLConnection
import java.net.URL
import java.text.SimpleDateFormat
import java.time.Instant
import java.time.OffsetDateTime
import java.util.Date
import java.util.Locale

/**
 * The Herald's room (space 8): the kingdom's newspaper corner,
 * whole — the news from named sources on a shelf the reader keeps
 * on their own phone, the Soapbox column where anyone may stand
 * and write, and within it the Podcast Room, voices on a shelf
 * you keep yourself. The behaviour mirrors the website's Herald
 * (entrance public/herald.html) sentence for sentence: the Herald
 * does not rank stories and does not promise they are true; a
 * troll key publishes at once under its frozen name; a mask's
 * piece is born held for the Round Table. Reading the column is
 * anonymous for everyone; the app holds no keeper session here.
 */
@Composable
fun HeraldRoom(
    repository: EntranceRepository,
    heraldRepository: HeraldRepository,
    podcastRepository: PodcastRepository? = null,
    trollRepository: TrollRepository? = null,
    trollKeyName: String? = null,
    playerHost: PlayerHost? = null,
) {
    var section by remember { mutableStateOf("news") }
    Column(modifier = Modifier.fillMaxSize()) {
        Text(
            "The Herald is the kingdom's newspaper corner: news from named sources, " +
                "and a soapbox where anyone may stand and write.",
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        Spacer(Modifier.height(12.dp))
        Row(modifier = Modifier.fillMaxWidth()) {
            for ((key, label) in listOf(
                "news" to "THE NEWS",
                "soapbox" to "THE SOAPBOX",
                "podcast" to "◎ THE PODCAST ROOM",
            )) {
                MacksieTextButton(onClick = { section = key }) {
                    Text(
                        label,
                        color = if (section == key) GoldBright else VioletPale,
                    )
                }
            }
        }
        Spacer(Modifier.height(8.dp))
        when (section) {
            "soapbox" -> SoapboxSection(
                repository = repository,
                trollRepository = trollRepository,
                trollKeyName = trollKeyName,
            )
            "podcast" -> if (podcastRepository != null) {
                PodcastRoom(podcastRepository, playerHost)
            } else {
                Text(
                    "The shelf stands elsewhere just now.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                )
            }
            else -> NewsSection(heraldRepository)
        }
    }
}

/* --------------------------------- News --------------------------------- */

@Composable
private fun NewsSection(heraldRepository: HeraldRepository) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var shelf by remember { mutableStateOf<List<NewsFeed>>(emptyList()) }
    var reading by remember { mutableStateOf<NewsReading?>(null) }
    var loading by remember { mutableStateOf(true) }
    var attempt by remember { mutableIntStateOf(0) }
    var nameField by remember { mutableStateOf("") }
    var urlField by remember { mutableStateOf("") }
    var message by remember { mutableStateOf<String?>(null) }

    LaunchedEffect(attempt) {
        loading = true
        shelf = runCatching { heraldRepository.shelf() }.getOrDefault(shelf)
        reading = runCatching { heraldRepository.loadNews() }.getOrNull()
        loading = false
    }

    LazyColumn(modifier = Modifier.fillMaxSize()) {
        item {
            Text(
                "Every card shows who published it and when they posted it. " +
                    "The Herald does not rank stories and does not promise they are true — " +
                    "it shows the source, and the source answers for it.",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
            Spacer(Modifier.height(12.dp))
        }
        if (loading) {
            item {
                Text(
                    "Reading the shelf…",
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                )
            }
        } else {
            val read = reading
            if (read == null || read.stories.isEmpty()) {
                if (read == null || read.failures.isEmpty()) {
                    item {
                        Text(
                            "No stories stand on this shelf yet.",
                            style = MaterialTheme.typography.bodyMedium,
                            color = VioletPale,
                        )
                    }
                }
            } else {
                items(read.stories) { story ->
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(vertical = 8.dp),
                    ) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                story.title,
                                style = MaterialTheme.typography.titleSmall,
                                color = GoldPale,
                                modifier = if (story.link.isNotBlank()) {
                                    Modifier.clickable {
                                        runCatching {
                                            context.startActivity(
                                                Intent(
                                                    Intent.ACTION_VIEW,
                                                    Uri.parse(story.link),
                                                ),
                                            )
                                        }
                                    }
                                } else {
                                    Modifier
                                },
                            )
                            Spacer(Modifier.height(2.dp))
                            Text(
                                if (story.dateMs != null) {
                                    "${story.source} · ${heraldWhen(story.dateMs)}"
                                } else {
                                    story.source
                                },
                                style = MaterialTheme.typography.bodySmall,
                                color = VioletPale,
                            )
                        }
                        if (story.imageUrl != null) {
                            Spacer(Modifier.size(12.dp))
                            RemoteThumbnail(story.imageUrl)
                        }
                    }
                }
            }
            val failures = read?.failures.orEmpty()
            if (failures.isNotEmpty()) {
                items(failures) { feed ->
                    Text(
                        "${feed.name.ifBlank { feed.url }} could not be read just now. " +
                            "The other sources still stand.",
                        style = MaterialTheme.typography.bodyMedium,
                        color = VioletPale,
                        modifier = Modifier.padding(vertical = 6.dp),
                    )
                }
            }
        }
        item {
            Spacer(Modifier.height(20.dp))
            Text(
                "YOUR SHELF",
                style = MaterialTheme.typography.titleMedium,
                color = GoldPale,
            )
            Spacer(Modifier.height(4.dp))
            Text(
                "These sources live on a shelf in your own phone. The server remembers " +
                    "nothing, and no reading history is kept anywhere. Add a feed by its " +
                    "name and address, take a source down, or reset the shelf to the " +
                    "starter set.",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
            Spacer(Modifier.height(8.dp))
        }
        if (shelf.isEmpty()) {
            item {
                Text(
                    "Your shelf stands empty.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                )
            }
        } else {
            items(shelf, key = { it.url }) { feed ->
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(vertical = 6.dp),
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            feed.name.ifBlank { feed.url },
                            style = MaterialTheme.typography.titleSmall,
                            color = GoldPale,
                        )
                        Text(
                            feed.url,
                            style = MaterialTheme.typography.bodySmall,
                            color = VioletPale,
                        )
                    }
                    MacksieTextButton(onClick = {
                        scope.launch {
                            runCatching { heraldRepository.unshelve(feed.url) }
                                .onSuccess {
                                    shelf = it
                                    message = null
                                    attempt++
                                }
                        }
                    }) { Text("✕ REMOVE") }
                }
            }
        }
        item {
            Spacer(Modifier.height(12.dp))
            OutlinedTextField(
                value = nameField,
                onValueChange = { nameField = it },
                modifier = Modifier.fillMaxWidth(),
                label = { Text("Source name") },
                placeholder = { Text("Source name") },
                singleLine = true,
            )
            Spacer(Modifier.height(8.dp))
            OutlinedTextField(
                value = urlField,
                onValueChange = { urlField = it },
                modifier = Modifier.fillMaxWidth(),
                label = { Text("Feed address") },
                placeholder = { Text("https://…/feed.xml") },
                singleLine = true,
            )
            Spacer(Modifier.height(8.dp))
            Row {
                MacksieButton(onClick = {
                    scope.launch {
                        runCatching { heraldRepository.shelve(nameField, urlField) }.fold(
                            onSuccess = {
                                shelf = it
                                nameField = ""
                                urlField = ""
                                message = "Shelved."
                                attempt++
                            },
                            onFailure = {
                                message = "✕ ${it.message ?: "That source could not be shelved."}"
                            },
                        )
                    }
                }) { Text("⤒ SHELVE IT") }
                Spacer(Modifier.size(12.dp))
                MacksieTextButton(onClick = {
                    scope.launch {
                        runCatching { heraldRepository.resetShelf() }.fold(
                            onSuccess = {
                                shelf = it
                                message = "The starter shelf stands again."
                                attempt++
                            },
                            onFailure = {
                                message = "✕ ${it.message ?: "The shelf could not be reset."}"
                            },
                        )
                    }
                }) { Text("RESET TO THE STARTER SHELF") }
            }
            val said = message
            if (said != null) {
                Spacer(Modifier.height(8.dp))
                Text(said, style = MaterialTheme.typography.bodyMedium, color = GoldBright)
            }
            Spacer(Modifier.height(16.dp))
        }
    }
}

/** A story's picture, fetched at its source and shown small;
 *  a picture that cannot be read simply does not stand. */
@Composable
private fun RemoteThumbnail(url: String) {
    var bitmap by remember(url) { mutableStateOf<Bitmap?>(null) }
    LaunchedEffect(url) {
        bitmap = withContext(Dispatchers.IO) {
            runCatching {
                val connection = URL(url).openConnection() as HttpURLConnection
                try {
                    connection.connectTimeout = 8_000
                    connection.readTimeout = 8_000
                    connection.inputStream.use { BitmapFactory.decodeStream(it) }
                } finally {
                    connection.disconnect()
                }
            }.getOrNull()
        }
    }
    val image = bitmap
    if (image != null) {
        Image(
            bitmap = image.asImageBitmap(),
            contentDescription = null,
            modifier = Modifier.size(width = 96.dp, height = 72.dp),
            contentScale = ContentScale.Crop,
        )
    }
}

private fun heraldWhen(ms: Long): String =
    SimpleDateFormat("MMM d, yyyy, h:mm a", Locale.US).format(Date(ms))

/** A column's ISO moment, in the news cards' own format; the
 *  date alone when the moment cannot be read whole. */
private fun heraldWhen(iso: String): String {
    val ms = runCatching {
        OffsetDateTime.parse(iso).toInstant().toEpochMilli()
    }.getOrNull() ?: runCatching {
        Instant.parse(iso).toEpochMilli()
    }.getOrNull()
    return if (ms != null) heraldWhen(ms) else iso.take(10)
}

/* -------------------------------- Soapbox -------------------------------- */

@Composable
private fun SoapboxSection(
    repository: EntranceRepository,
    trollRepository: TrollRepository?,
    trollKeyName: String?,
) {
    val scope = rememberCoroutineScope()
    var pieces by remember { mutableStateOf<List<HeraldPiece>>(emptyList()) }
    var mine by remember { mutableStateOf<List<MyColumn>>(emptyList()) }
    var loading by remember { mutableStateOf(true) }
    var loadError by remember { mutableStateOf<String?>(null) }
    var attempt by remember { mutableIntStateOf(0) }
    var pieceMessages by remember { mutableStateOf<Map<String, String>>(emptyMap()) }
    var titleField by remember { mutableStateOf("") }
    var bodyField by remember { mutableStateOf("") }
    var maskNameField by remember { mutableStateOf("") }
    var writeMessage by remember { mutableStateOf<String?>(null) }

    val hasKey = trollRepository != null && trollKeyName != null

    LaunchedEffect(attempt) {
        loading = true
        loadError = null
        runCatching { repository.heraldColumn() }.fold(
            onSuccess = { pieces = it },
            onFailure = { loadError = it.message ?: "The column could not be read." },
        )
        if (hasKey) {
            mine = runCatching { trollRepository!!.heraldMine() }.getOrDefault(mine)
        }
        loading = false
    }

    LazyColumn(modifier = Modifier.fillMaxSize()) {
        item {
            Text(
                "The Soapbox is a public writing column. Knights, dames, and trolls " +
                    "with accounts publish under their names; a visitor writing under " +
                    "a mask waits for the Round Table to place the piece before it " +
                    "stands here.",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
            Spacer(Modifier.height(12.dp))
        }
        if (loading) {
            item {
                Text(
                    "Opening the column…",
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                )
            }
        } else if (loadError != null && pieces.isEmpty()) {
            item {
                Text(
                    loadError!!,
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                )
            }
        } else if (pieces.isEmpty()) {
            item {
                Text(
                    "No piece stands in the column yet. The first writer is welcome.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                )
            }
        } else {
            items(pieces, key = { it.id }) { piece ->
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(vertical = 10.dp),
                ) {
                    Text(
                        piece.title,
                        style = MaterialTheme.typography.titleMedium,
                        color = GoldPale,
                    )
                    Spacer(Modifier.height(2.dp))
                    Text(
                        buildString {
                            append(piece.name)
                            append(" · ")
                            append(
                                HeraldWire.classWord(
                                    piece.authorKind,
                                    piece.by,
                                    piece.name,
                                ),
                            )
                            append(" · ")
                            append(heraldWhen(piece.createdAt))
                            if (piece.placedBy != null) {
                                append(" · placed by ${piece.placedBy}")
                            }
                        },
                        style = MaterialTheme.typography.bodySmall,
                        color = VioletPale,
                    )
                    for (paragraph in piece.body.split(Regex("\\n\\s*\\n"))) {
                        val words = paragraph.trim()
                        if (words.isEmpty()) continue
                        Spacer(Modifier.height(6.dp))
                        Text(
                            words,
                            style = MaterialTheme.typography.bodyMedium,
                            color = VioletPale,
                        )
                    }
                    Spacer(Modifier.height(6.dp))
                    Row {
                        for ((kind, sign, word) in listOf(
                            Triple("blade", "⚔", "Blade"),
                            Triple("candle", "🕯", "Candle"),
                            Triple("skull", "💀", "Skull"),
                        )) {
                            val count = piece.marks[kind] ?: 0
                            val markWords = "$sign $word" +
                                if (count > 0) " " + "●".repeat(count.coerceAtMost(33)) else ""
                            if (hasKey) {
                                MacksieTextButton(onClick = {
                                    scope.launch {
                                        runCatching {
                                            trollRepository!!.markColumn(piece.id, kind)
                                        }.fold(
                                            onSuccess = { marks ->
                                                pieces = pieces.map { other ->
                                                    if (other.id == piece.id) {
                                                        other.copy(
                                                            marks = HeraldWire.MARK_KINDS
                                                                .associateWith {
                                                                    marks.byKind[it] ?: 0
                                                                },
                                                            markTotal = marks.total,
                                                        )
                                                    } else {
                                                        other
                                                    }
                                                }
                                                pieceMessages = pieceMessages - piece.id
                                            },
                                            onFailure = { error ->
                                                pieceMessages = pieceMessages +
                                                    (piece.id to
                                                        (error.message ?: "The mark did not land."))
                                            },
                                        )
                                    }
                                }) { Text(markWords) }
                            } else {
                                Text(
                                    markWords,
                                    style = MaterialTheme.typography.bodyMedium,
                                    color = VioletPale,
                                    modifier = Modifier.padding(
                                        horizontal = 8.dp,
                                        vertical = 6.dp,
                                    ),
                                )
                            }
                        }
                    }
                    if (hasKey) {
                        Row {
                            for (reason in listOf("spam", "harassment", "illegal", "other")) {
                                MacksieTextButton(onClick = {
                                    scope.launch {
                                        runCatching {
                                            trollRepository!!.reportColumn(piece.id, reason)
                                        }.fold(
                                            onSuccess = { held ->
                                                if (held) {
                                                    pieceMessages = pieceMessages +
                                                        (piece.id to
                                                            "Held. The piece leaves the column " +
                                                            "and the Round Table will see it.")
                                                    attempt++
                                                } else {
                                                    pieceMessages = pieceMessages +
                                                        (piece.id to "Reported.")
                                                }
                                            },
                                            onFailure = { error ->
                                                pieceMessages = pieceMessages +
                                                    (piece.id to
                                                        (error.message ?: "The report did not land."))
                                            },
                                        )
                                    }
                                }) { Text("⚑ $reason") }
                            }
                        }
                    }
                    val pieceMessage = pieceMessages[piece.id]
                    if (pieceMessage != null) {
                        Spacer(Modifier.height(4.dp))
                        Text(
                            pieceMessage,
                            style = MaterialTheme.typography.bodySmall,
                            color = GoldBright,
                        )
                    }
                }
            }
        }
        if (hasKey) {
            item {
                Spacer(Modifier.height(20.dp))
                Text(
                    "YOUR PIECES",
                    style = MaterialTheme.typography.titleMedium,
                    color = GoldPale,
                )
                Spacer(Modifier.height(8.dp))
            }
            if (mine.isEmpty()) {
                item {
                    Text(
                        "No piece of yours stands yet.",
                        style = MaterialTheme.typography.bodyMedium,
                        color = VioletPale,
                    )
                }
            } else {
                items(mine, key = { it.id }) { column ->
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(vertical = 6.dp),
                    ) {
                        Text(
                            column.title,
                            style = MaterialTheme.typography.titleSmall,
                            color = GoldPale,
                        )
                        Spacer(Modifier.height(2.dp))
                        Text(
                            when {
                                column.status == "public" -> "Standing in the column."
                                column.status == "rejected" ->
                                    "Not accepted by ${column.rejectedBy ?: "the Table"} — the Table is the group of members who review posts here."
                                column.wasPublic -> "Held — the Round Table is looking."
                                else -> "Held — waiting for the Table to place it."
                            },
                            style = MaterialTheme.typography.bodySmall,
                            color = VioletPale,
                        )
                    }
                }
            }
        }
        item {
            Spacer(Modifier.height(20.dp))
            Text(
                "STAND AND WRITE",
                style = MaterialTheme.typography.titleMedium,
                color = GoldPale,
            )
            Spacer(Modifier.height(8.dp))
            if (hasKey) {
                Text(
                    "You write as $trollKeyName, under your troll account. " +
                        "Your piece stands at once.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                )
                Spacer(Modifier.height(8.dp))
            } else {
                OutlinedTextField(
                    value = maskNameField,
                    onValueChange = { maskNameField = it },
                    modifier = Modifier.fillMaxWidth(),
                    label = {
                        Text("Name on the piece — your mask, if you hold no account")
                    },
                    singleLine = true,
                )
                Spacer(Modifier.height(8.dp))
            }
            OutlinedTextField(
                value = titleField,
                onValueChange = { titleField = it },
                modifier = Modifier.fillMaxWidth(),
                label = { Text("TITLE") },
                singleLine = true,
            )
            Spacer(Modifier.height(8.dp))
            OutlinedTextField(
                value = bodyField,
                onValueChange = { bodyField = it },
                modifier = Modifier.fillMaxWidth(),
                label = { Text("YOUR PIECE") },
                minLines = 5,
            )
            Spacer(Modifier.height(8.dp))
            MacksieButton(onClick = {
                scope.launch {
                    runCatching {
                        if (hasKey) {
                            trollRepository!!.createColumn(titleField, bodyField)
                        } else {
                            repository.heraldMaskColumn(
                                titleField,
                                bodyField,
                                maskNameField,
                            )
                        }
                    }.fold(
                        onSuccess = { column ->
                            writeMessage = if (column.status == "public") {
                                "Your piece stands in the column now."
                            } else {
                                "Your piece is held for the Round Table. When the Table " +
                                    "places it, it stands here under your mask."
                            }
                            titleField = ""
                            bodyField = ""
                            attempt++
                        },
                        onFailure = {
                            writeMessage =
                                "✕ ${it.message ?: "The piece could not be written."}"
                        },
                    )
                }
            }) { Text("PUBLISH") }
            val said = writeMessage
            if (said != null) {
                Spacer(Modifier.height(8.dp))
                Text(said, style = MaterialTheme.typography.bodyMedium, color = GoldBright)
            }
            Spacer(Modifier.height(16.dp))
        }
    }
}
