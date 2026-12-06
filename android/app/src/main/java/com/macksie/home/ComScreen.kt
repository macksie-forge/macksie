package com.macksie.home

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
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
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.launch

/**
 * Com — signed messaging with an honest outbox. Messages are encrypted by
 * the Core before leaving the phone; delivery status comes straight from
 * `/api/v1/kin/delivery-status`, so a message that is queued for an offline
 * peer is labeled "waiting", never "synced".
 */
@Composable
fun ComScreen(
    repository: MacksieRepository,
    reportStatus: (String) -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()

    var message by remember { mutableStateOf("") }
    var targetIdentity by remember { mutableStateOf("") }
    var federatedMessage by remember { mutableStateOf("") }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(20.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Spacer(modifier = Modifier.height(12.dp))

        SectionHeader("YOUR FEED")

        MacksieCard(title = "SIGNED MESSAGE") {
            OutlinedTextField(
                value = message,
                onValueChange = { message = it },
                modifier = Modifier.fillMaxWidth(),
                label = { Text("Message") },
                minLines = 3,
            )

            Spacer(modifier = Modifier.height(12.dp))

            Button(
                enabled = !repository.busy && message.isNotBlank(),
                modifier = Modifier.fillMaxWidth(),
                onClick = {
                    repository.busyRun(scope, {
                        repository.sendMessage(message)
                    }, reportStatus)
                    message = ""
                },
                colors = ButtonDefaults.buttonColors(
                    containerColor = MacksieYellow,
                    contentColor = Color.Black,
                ),
            ) {
                Text("SEND SIGNED MESSAGE", fontWeight = FontWeight.Black)
            }

            if (repository.messages.isNotEmpty()) {
                Spacer(modifier = Modifier.height(12.dp))

                repository.messages.reversed().forEach { stored ->
                    Text(
                        text = stored.body,
                        color = Color.White,
                        modifier = Modifier.padding(vertical = 6.dp),
                    )
                }
            }
        }

        SectionHeader("SEND TO ANOTHER IDENTITY")

        MacksieCard(title = "ACROSS MACKSIE") {
            Text(
                text = "Ask this phone's Core to relay a signed message to " +
                    "another identity through the directory. Delivery is " +
                    "honest: queued means queued.",
                color = MacksieMuted,
            )

            Spacer(modifier = Modifier.height(12.dp))

            OutlinedTextField(
                value = targetIdentity,
                onValueChange = { targetIdentity = it },
                modifier = Modifier.fillMaxWidth(),
                label = { Text("Their identity") },
                placeholder = { Text("scarlett.macksie.com") },
                singleLine = true,
            )

            Spacer(modifier = Modifier.height(12.dp))

            OutlinedTextField(
                value = federatedMessage,
                onValueChange = { federatedMessage = it },
                modifier = Modifier.fillMaxWidth(),
                label = { Text("Message") },
                minLines = 3,
            )

            Spacer(modifier = Modifier.height(12.dp))

            Button(
                enabled = !repository.busy &&
                    targetIdentity.isNotBlank() &&
                    federatedMessage.isNotBlank(),
                modifier = Modifier.fillMaxWidth(),
                onClick = {
                    repository.busyRun(scope, {
                        repository.sendFederatedMessage(targetIdentity, federatedMessage)
                    }, reportStatus)
                },
                colors = ButtonDefaults.buttonColors(
                    containerColor = MacksieYellow,
                    contentColor = Color.Black,
                ),
            ) {
                Text("SEND ACROSS MACKSIE", fontWeight = FontWeight.Black)
            }
        }

        SectionHeader("DELIVERY STATUS")

        DeliveryCard(repository)

        SectionHeader("NOTIFICATIONS")

        NotificationsCard(repository, context, reportStatus)
    }
}

@Composable
private fun DeliveryCard(repository: MacksieRepository) {
    val delivery = repository.delivery

    MacksieCard(title = "OUTBOX") {
        if (delivery == null) {
            Text(
                text = "Delivery status not available — is the Core reachable?",
                color = MacksieMuted,
            )

            return@MacksieCard
        }

        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Text(
                text = "${delivery.delivered} delivered",
                color = MacksieGood,
                fontWeight = FontWeight.Bold,
            )

            Text(
                text = "${delivery.pending} waiting",
                color = if (delivery.pending > 0) MacksieWarn else MacksieGood,
                fontWeight = FontWeight.Bold,
            )
        }

        if (delivery.pendingEntries.isEmpty()) {
            Spacer(modifier = Modifier.height(6.dp))

            Text(
                text = "Nothing queued for an offline peer.",
                color = MacksieMuted,
            )
        } else {
            delivery.pendingEntries.forEach { entry ->
                Spacer(modifier = Modifier.height(8.dp))

                Text(
                    text = when (entry.kind) {
                        "revocation" -> "Revocation for ${entry.audienceIdentity}"
                        "relationship_proposal" -> "Relationship proposal to ${entry.audienceIdentity}"
                        "relationship_response" -> "Relationship response to ${entry.audienceIdentity}"
                        "relationship_ending" -> "Relationship ending to ${entry.audienceIdentity}"
                        "grant" -> "Grant to ${entry.audienceIdentity}"
                        else -> "${entry.kind} to ${entry.audienceIdentity}"
                    },
                    color = MacksieWarn,
                    fontWeight = FontWeight.Bold,
                )

                entry.lastError?.let { error ->
                    Text(
                        text = "Last attempt failed: $error",
                        color = MacksieMuted,
                    )
                }
            }
        }
    }
}

@Composable
private fun NotificationsCard(
    repository: MacksieRepository,
    context: android.content.Context,
    reportStatus: (String) -> Unit,
) {
    val scope = rememberCoroutineScope()

    val notifications = repository.notifications

    if (notifications.isEmpty()) {
        Text(
            text = "No notifications. Requests and revocations will alert " +
                "you here and as system notifications.",
            color = MacksieMuted,
        )

        return
    }

    notifications.sortedByDescending { it.createdAtUnix }.forEach { item ->
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(vertical = 6.dp),
        ) {
            Text(
                text = item.summary,
                color = if (item.read) MacksieMuted else Color.White,
                modifier = Modifier.weight(1f),
            )

            if (!item.read) {
                Text(
                    text = "NEW",
                    color = MacksieYellow,
                    fontWeight = FontWeight.Black,
                )

                Text(
                    text = "READ",
                    color = MacksieMuted,
                    modifier = Modifier
                        .padding(start = 8.dp)
                        .clickable {
                            repository.busyRun(scope, {
                                repository.markNotificationRead(item.id)
                                "Marked notification read"
                            }, reportStatus)
                        },
                )
            }
        }
    }

    Spacer(modifier = Modifier.height(4.dp))

    Button(
        enabled = !repository.busy,
        modifier = Modifier.fillMaxWidth(),
        onClick = {
            scope.launch {
                runCatching { repository.refreshAll() }
                MacksieNotifications(context).alertNew(repository.notifications)
                reportStatus("Refreshed notifications")
            }
        },
        colors = ButtonDefaults.buttonColors(
            containerColor = MacksieYellow,
            contentColor = Color.Black,
        ),
    ) {
        Text("REFRESH & ALERT", fontWeight = FontWeight.Black)
    }
}
