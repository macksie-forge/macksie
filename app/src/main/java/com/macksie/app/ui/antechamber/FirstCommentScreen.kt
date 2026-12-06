package com.macksie.app.ui.antechamber
import com.macksie.app.ui.theme.MacksieTextField
import com.macksie.app.ui.theme.MacksieButton

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import com.macksie.app.MacksieApp
import com.macksie.app.joining.FirstCommentState
import com.macksie.app.joining.JoiningWords
import com.macksie.app.ui.theme.GoldPale
import kotlinx.coroutines.launch

/**
 * The first-comment screen: the last step of joining, standing
 * between the antechamber and the butterfly for exactly the
 * members the Core marked at activation (Run #10, Lane C). The
 * root renders it only while the Core says the step stands and
 * the welcome surface is ready; there is no skip on this face —
 * the step is completed by speaking, through the normal Plaza
 * comment road, or it stands. A refusal is shown in the Core's
 * own sentence, whole, and the words are not lost.
 */
@Composable
fun FirstCommentScreen(onDone: () -> Unit) {
    val app = LocalContext.current.applicationContext as MacksieApp
    val scope = rememberCoroutineScope()
    var state by remember { mutableStateOf<FirstCommentState?>(null) }
    var draft by remember { mutableStateOf("") }
    var busy by remember { mutableStateOf(false) }
    var note by remember { mutableStateOf<String?>(null) }

    LaunchedEffect(Unit) {
        state = runCatching { app.joiningRepository.firstCommentState() }.getOrNull()
        // If the step no longer stands (finished on another
        // device, or never laid), the joining is done.
        val standing = state
        if (standing != null && !standing.required) onDone()
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 24.dp, vertical = 48.dp),
    ) {
        Text(JoiningWords.TITLE, style = MaterialTheme.typography.headlineMedium, color = GoldPale)
        Spacer(Modifier.height(8.dp))
        Text(JoiningWords.INTRO, style = MaterialTheme.typography.bodyLarge)
        Spacer(Modifier.height(24.dp))
        MacksieTextField(singleLine = false,
            value = draft,
            onValueChange = { draft = it },
            label = JoiningWords.HINT,
            modifier = Modifier.fillMaxWidth(),
        )
        note?.let {
            Spacer(Modifier.height(12.dp))
            Text(it, style = MaterialTheme.typography.bodyMedium)
        }
        Spacer(Modifier.height(16.dp))
        MacksieButton(
            onClick = {
                val text = draft.trim()
                if (busy) return@MacksieButton
                if (text.isEmpty()) {
                    note = "Write your first comment first — the box is empty."
                    return@MacksieButton
                }
                busy = true
                note = null
                scope.launch {
                    try {
                        app.joiningRepository.postFirstComment(text)
                        onDone()
                    } catch (error: Exception) {
                        note = error.message ?: "The comment road is closed just now."
                        busy = false
                    }
                }
            },
        ) { Text(JoiningWords.POST_BUTTON) }
    }
}
