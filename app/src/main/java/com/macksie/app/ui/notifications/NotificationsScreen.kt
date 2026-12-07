package com.macksie.app.ui.notifications
import com.macksie.app.ui.theme.MacksieEmptyState
import com.macksie.app.ui.theme.MacksieButton
import com.macksie.app.ui.theme.MacksieSecondaryButton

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
import com.macksie.app.notifications.payloadFields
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
 *
 * Run 8 (lane D): every row carries its kind's short label in
 * words (MESSAGE, ROOM, YOUR VIDEO, FOLLOWER, FRIENDS, REMINDER;
 * a kind the app does not know reads NOTICE) and the moment it
 * stood. Tap-through goes only where an honest target stands in
 * this app: a MESSAGE row opens that Talk conversation, and a
 * REMINDER row opens MY LISTS. The Ivy feed cannot be opened at
 * one video, the rooms cannot be opened at one topic, and no
 * creator page can be opened from outside Ivy, so those rows are
 * words only — no dead taps.
 */
@Composable
fun NotificationsScreen(
    onBack: () -> Unit,
    onOpenTalk: (String) -> Unit = {},
    onOpenPlanner: () -> Unit = {},
) {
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
        MacksieButton(onClick = onBack) { Text("← The centre") }
        Spacer(Modifier.height(16.dp))
        Text(NotificationsWords.TITLE, style = MaterialTheme.typography.titleLarge, color = GoldPale)
        Spacer(Modifier.height(8.dp))
        Text(NotificationsWords.INTRO, style = MaterialTheme.typography.bodyMedium, color = VioletPale)
        items?.let { standing ->
            val unread = NotificationsWords.unreadCount(standing)
            if (unread > 0) {
                Spacer(Modifier.height(8.dp))
                Text(
                    "$unread new",
                    style = MaterialTheme.typography.bodyMedium,
                    color = GoldBright,
                )
            }
        }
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
                MacksieEmptyState(sentence = NotificationsWords.EMPTY)
            else -> standing.forEach { item ->
                Column(modifier = Modifier.fillMaxWidth()) {
                    Text(
                        NotificationsWords.kindLabel(item.kind),
                        style = MaterialTheme.typography.bodySmall,
                        color = GoldBright,
                    )
                    Spacer(Modifier.height(4.dp))
                    MacksieButton(
                        onClick = {
                            // The honest targets, and only those:
                            // a talk row with a named counterpart
                            // opens that conversation; a reminder
                            // opens the planner. Every other kind
                            // is words only — the tap marks read.
                            val talkWith = if (item.kind == "talk") {
                                item.payloadFields().withName
                            } else {
                                null
                            }
                            val openPlanner = item.kind == "reminder"
                            scope.launch {
                                if (!item.read) {
                                    runCatching { repo.markRead(item.id) }.fold(
                                        onSuccess = {},
                                        onFailure = { note = it.message ?: "It could not be marked read." },
                                    )
                                }
                                when {
                                    talkWith != null -> onOpenTalk(talkWith)
                                    openPlanner -> onOpenPlanner()
                                    else -> reload()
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
                                    append("— from")
                                    append(item.sourceIdentity)
                                }
                            },
                        )
                    }
                    Spacer(Modifier.height(4.dp))
                    Row {
                        Spacer(Modifier.width(8.dp))
                        MacksieSecondaryButton(onClick = {
                            scope.launch {
                                runCatching { repo.dismiss(item.id) }.fold(
                                    onSuccess = { note = "Dismissed."; reload() },
                                    onFailure = { note = it.message ?: "It could not be dismissed." },
                                )
                            }
                        }) { Text("Dismiss") }
                        val moment = NotificationsWords.momentLine(item.createdAtUnix)
                        if (moment.isNotBlank()) {
                            Spacer(Modifier.width(12.dp))
                            Text(
                                moment,
                                style = MaterialTheme.typography.bodySmall,
                                color = VioletPale,
                                modifier = Modifier.padding(top = 10.dp),
                            )
                        }
                    }
                }
                Spacer(Modifier.height(12.dp))
            }
        }
    }
}
