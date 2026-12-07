package com.macksie.app.ui.library

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.unit.dp
import com.macksie.app.library.LibraryRepository
import com.macksie.app.library.PlazaEntry
import com.macksie.app.library.PlazaWall
import com.macksie.app.library.PlazaWords
import com.macksie.app.ui.theme.MacksieEmptyState
import com.macksie.app.ui.theme.GoldBright
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.TabletPanel
import com.macksie.app.ui.theme.VioletPale
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/**
 * THE PLAZA PICTURE WALL (space 12, the grown-up branch): the
 * published pictures, fed by the Core — the wall list from
 * GET /library/plaza and each picture's bytes from the wall's
 * own bytes road, which serves the stripped copy alone. The
 * reach is said truly at the top, in the Plaza's own words:
 * public inside this house's Macksie world, the node's
 * members — not the open internet. A bare wall speaks its
 * honest empty words. This panel never stands for a family
 * account: the kid branch of space 12 is the Charter door,
 * and it is untouched by this face.
 */
@Composable
fun PlazaWallPanel(
    libraryRepository: LibraryRepository,
    modifier: Modifier = Modifier,
    threadCommentsRepository: com.macksie.app.comments.ThreadCommentsRepository? = null,
) {
    var wall by remember { mutableStateOf<PlazaWall?>(null) }
    var note by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(Unit) {
        runCatching { libraryRepository.plazaWall() }
            .onSuccess { wall = it }
            .onFailure { note = it.message }
    }
    Column(modifier = modifier.fillMaxWidth()) {
        Text("The picture wall", style = MaterialTheme.typography.titleMedium, color = GoldBright)
        Spacer(Modifier.height(4.dp))
        Text(
            PlazaWords.INTRO,
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        Spacer(Modifier.height(12.dp))
        note?.let { spoken ->
            Text(spoken, style = MaterialTheme.typography.bodyMedium, color = GoldBright)
            Spacer(Modifier.height(8.dp))
        }
        val standing = wall
        when {
            standing == null && note == null -> Text(
                "On the road…",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
            standing != null && standing.items.isEmpty() -> MacksieEmptyState(
                sentence = PlazaWords.EMPTY_WORDS,
                compact = true,
            )
            standing != null -> standing.items.forEach { entry ->
                PlazaWallEntry(libraryRepository = libraryRepository, entry = entry, threadCommentsRepository = threadCommentsRepository)
                Spacer(Modifier.height(12.dp))
            }
        }
    }
}

/** One picture on the wall: its stripped copy, sampled, with
 *  its name, size, and who put it up in plain words. */
@Composable
private fun PlazaWallEntry(
    libraryRepository: LibraryRepository,
    entry: PlazaEntry,
    threadCommentsRepository: com.macksie.app.comments.ThreadCommentsRepository? = null,
) {
    var bitmap by remember(entry.id) { mutableStateOf<Bitmap?>(null) }
    LaunchedEffect(entry.id) {
        bitmap = runCatching {
            val bytes = libraryRepository.plazaBytes(entry.id)
            withContext(Dispatchers.Default) {
                val options = BitmapFactory.Options().apply { inSampleSize = 2 }
                BitmapFactory.decodeByteArray(bytes, 0, bytes.size, options)
            }
        }.getOrNull()
    }
    TabletPanel(modifier = Modifier.fillMaxWidth()) {
        val shown = bitmap
        if (shown != null) {
            Image(
                bitmap = shown.asImageBitmap(),
                contentDescription = entry.name,
                contentScale = ContentScale.Fit,
                modifier = Modifier
                    .fillMaxWidth()
                    .aspectRatio(4f / 3f),
            )
            Spacer(Modifier.height(8.dp))
        }
        Text(entry.name, style = MaterialTheme.typography.titleSmall, color = GoldPale)
        Text(
            PlazaWords.entryLine(entry),
            style = MaterialTheme.typography.bodySmall,
            color = VioletPale,
            modifier = Modifier.padding(top = 2.dp),
        )
        if (threadCommentsRepository != null) {
            Spacer(Modifier.height(8.dp))
            com.macksie.app.ui.comments.ThreadCommentsPanel(
                repository = threadCommentsRepository,
                surface = com.macksie.app.comments.ThreadCommentRoads.LIBRARY,
                first = entry.id,
            )
        }
    }
}
