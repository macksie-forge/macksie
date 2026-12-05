package com.macksie.app.ui.notifications

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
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
import com.macksie.app.notifications.MacksieNotification
import com.macksie.app.notifications.NotificationsWords
import com.macksie.app.ui.theme.GoldBright
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.VioletPale
import kotlinx.coroutines.launch

/**
 * NOTIFICATIONS (run 7, item 5) — the member's own inbox, at the
 * centre beside MY LISTS. "Your notifications. Only you can see
 * them." Newest first, as the road answers. Tapping one marks it
 * read; each one can be dismissed. There is no FCM and no
 * WorkManager here by house principle — this inbox is read from
 * the home Core when the member opens it, and knocks (the wake
 * ear, the on-device alarms) are what say something stands here.
 */
@Composable
fun NotificationsScreen(onBack: () -> Unit) {
    val app = LocalContext.current.applicationContext as MacksieApp
    val repo = app.notificationsRepository
    val scope = rememberCoroutineScope()

    var items by remember { mutableStateOf<List<MacksieNotification>?>(null) }
    var note by remember { mutableStateOf<String?>(null) }

    fun reload() {
        scope.launch {
            runCatching { repo.list() }.fold(
                onSuccess = { items = it },
                onFailure = { note = it.message ?: "Your notifications could not be read." },
            )
        }
    }

    LaunchedEffect(Unit) { reload() }

    Column(
        modifier = Modifier.fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 24.dp, vertical = 16.dp),
    ) {
        Button(onClick = onBack) { Text("← THE CENTRE") }
        Spacer(Modifier.height(16.dp))
        Text(NotificationsWords.TITLE, style = MaterialTheme.typography.titleLarge, color = GoldPale)
        Spacer(Modifier.height(6.dp))
        Text(NotificationsWords.INTRO, style = MaterialTheme.typography.bodyMedium, color = VioletPale)
        note?.let {
            Spacer(Modifier.height(8.dp))
            Text(it, style = MaterialTheme.typography.bodySmall, color = GoldBright)
        }
        Spacer(Modifier.height(16.dp))
        val standing = items
        when {
            standing == null ->
                Text("Your notifications are being read…", style = MaterialTheme.typography.bodySmall, color = VioletPale)
            standing.isEmpty() ->
                Text(NotificationsWords.EMPTY, style = MaterialTheme.typography.bodyMedium, color = VioletPale)
            else -> standing.forEach { item ->
                Column(modifier = Modifier.fillMaxWidth()) {
                    Button(
                        onClick = {
                            if (!item.read) {
                                scope.launch {
                                    runCatching { repo.markRead(item.id) }.fold(
                                        onSuccess = { reload() },
                                        onFailure = { note = it.message ?: "It could not be marked read." },
                                    )
                                }
                            }
                        },
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Text(
                            buildString {
                                if (!item.read) append("● ")
                                append(item.summary.ifBlank { item.kind })
                                if (item.sourceIdentity.isNotBlank()) {
                                    append(" — from ")
                                    append(item.sourceIdentity)
                                }
                            },
                        )
                    }
                    Spacer(Modifier.height(4.dp))
                    Row {
                        Spacer(Modifier.width(8.dp))
                        OutlinedButton(onClick = {
                            scope.launch {
                                runCatching { repo.dismiss(item.id) }.fold(
                                    onSuccess = { note = "Dismissed."; reload() },
                                    onFailure = { note = it.message ?: "It could not be dismissed." },
                                )
                            }
                        }) { Text("DISMISS") }
                    }
                }
                Spacer(Modifier.height(12.dp))
            }
        }
    }
}
