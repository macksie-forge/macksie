package com.macksie.app.ui.comments
import com.macksie.app.ui.theme.MacksieTextField
import com.macksie.app.ui.theme.MacksieButton
import com.macksie.app.ui.theme.MacksieSecondaryButton

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.macksie.app.comments.ThreadComment
import com.macksie.app.comments.ThreadCommentRoads
import com.macksie.app.comments.ThreadCommentsRepository
import com.macksie.app.ui.theme.GoldBright
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.VioletPale
import kotlinx.coroutines.launch

/**
 * THE SHARED COMMENT PANEL (Run #10, Lane C2): one panel for
 * every surface the Core grew comment roads for — the thread in
 * the order the words were spoken, a labelled box to add a word,
 * and, for the target's owner alone, the held comments with the
 * release valve. The Core answers the held list only to the
 * owner, so the panel asks for it and shows the valve only when
 * the Core answers with words. An empty box is refused in plain
 * words, never silence — the same rule Ivy's panel keeps.
 */
@Composable
fun ThreadCommentsPanel(
    repository: ThreadCommentsRepository,
    surface: String,
    first: String,
    second: String = "",
    modifier: Modifier = Modifier,
) {
    val scope = rememberCoroutineScope()
    var open by remember(surface, first, second) { mutableStateOf(false) }
    var comments by remember(surface, first, second) { mutableStateOf<List<ThreadComment>?>(null) }
    var held by remember(surface, first, second) { mutableStateOf<List<ThreadComment>>(emptyList()) }
    var draft by remember(surface, first, second) { mutableStateOf("") }
    var note by remember(surface, first, second) { mutableStateOf<String?>(null) }
    var busy by remember(surface, first, second) { mutableStateOf(false) }

    fun load() {
        scope.launch {
            runCatching { repository.comments(surface, first, second) }
                .onSuccess { comments = it }
                .onFailure { note = it.message ?: "Comments did not answer."; if (comments == null) comments = emptyList() }
            held = repository.heldComments(surface, first, second)
        }
    }

    Column(modifier = modifier.fillMaxWidth()) {
        MacksieSecondaryButton(onClick = {
            open = !open
            if (open && comments == null) load()
        }) { Text(if (open) "HIDE COMMENTS" else "COMMENTS") }
        if (!open) return@Column
        Spacer(Modifier.height(8.dp))
        Text(ThreadCommentRoads.INTRO, style = MaterialTheme.typography.bodySmall, color = VioletPale)
        Spacer(Modifier.height(6.dp))
        val standing = comments
        when {
            standing == null -> Text("On the road…", style = MaterialTheme.typography.bodyMedium, color = VioletPale)
            standing.isEmpty() -> Text(ThreadCommentRoads.EMPTY_WORDS, style = MaterialTheme.typography.bodyMedium, color = VioletPale)
            else -> standing.forEach { comment ->
                ThreadCommentRow(comment)
                Spacer(Modifier.height(6.dp))
            }
        }
        if (held.isNotEmpty()) {
            Spacer(Modifier.height(6.dp))
            Text(ThreadCommentRoads.HELD_HEADING, style = MaterialTheme.typography.titleSmall, color = GoldBright)
            Text(ThreadCommentRoads.HELD_LINE, style = MaterialTheme.typography.bodySmall, color = VioletPale)
            held.forEach { comment ->
                Spacer(Modifier.height(6.dp))
                ThreadCommentRow(comment)
                Row {
                    MacksieButton(
                        enabled = !busy,
                        onClick = {
                            busy = true
                            scope.launch {
                                runCatching { repository.placeComment(surface, first, second, comment.commentId, true) }
                                    .onSuccess { placed ->
                                        held = held.filter { it.commentId != comment.commentId }
                                        comments = (comments ?: emptyList()) + placed
                                        note = "Released — the comment now stands for every reader."
                                    }
                                    .onFailure { note = it.message ?: "The valve did not answer." }
                                busy = false
                            }
                        },
                    ) { Text(ThreadCommentRoads.RELEASE_WORDS.uppercase()) }
                    Spacer(Modifier.width(8.dp))
                    MacksieSecondaryButton(
                        enabled = !busy,
                        onClick = {
                            busy = true
                            scope.launch {
                                runCatching { repository.placeComment(surface, first, second, comment.commentId, false) }
                                    .onSuccess {
                                        held = held.filter { it.commentId != comment.commentId }
                                        note = "Refused — the comment is gone."
                                    }
                                    .onFailure { note = it.message ?: "The valve did not answer." }
                                busy = false
                            }
                        },
                    ) { Text(ThreadCommentRoads.REFUSE_WORDS.uppercase()) }
                }
            }
        }
        Spacer(Modifier.height(8.dp))
        MacksieTextField(singleLine = false,
            value = draft,
            onValueChange = { draft = it },
            label = ThreadCommentRoads.BOX_LABEL,
            placeholder = ThreadCommentRoads.BOX_HINT,
            modifier = Modifier.fillMaxWidth(),
            minLines = 2,
            maxLines = 5,
        )
        note?.let { spoken ->
            Spacer(Modifier.height(4.dp))
            Text(spoken, style = MaterialTheme.typography.bodyMedium, color = GoldBright)
        }
        Spacer(Modifier.height(6.dp))
        MacksieButton(
            enabled = !busy,
            onClick = {
                if (draft.isBlank()) {
                    note = ThreadCommentRoads.EMPTY_REFUSAL
                    return@MacksieButton
                }
                busy = true
                scope.launch {
                    runCatching { repository.postComment(surface, first, second, draft) }
                        .onSuccess { spoken ->
                            comments = (comments ?: emptyList()) + spoken
                            draft = ""
                            note = "Your comment stands."
                        }
                        .onFailure { note = it.message ?: "Your comment could not be posted." }
                    busy = false
                }
            },
        ) { Text("POST COMMENT") }
    }
}

/** One comment's words: who spoke, what stands, and the held
 *  mark in the Table's own words when moderation holds it. */
@Composable
private fun ThreadCommentRow(comment: ThreadComment) {
    Column(modifier = Modifier.fillMaxWidth()) {
        Text(comment.authorIdentity, style = MaterialTheme.typography.bodyMedium, color = GoldPale)
        Text(
            if (comment.held) "${comment.body} (held for the Table)" else comment.body,
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
    }
}
