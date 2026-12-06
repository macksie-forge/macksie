package com.macksie.app.ui.devices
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
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.macksie.app.MacksieApp
import com.macksie.app.devices.DeviceJoinStart
import com.macksie.app.devices.JoinStatus
import com.macksie.app.ui.theme.GoldBright
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.TabletPanel
import com.macksie.app.ui.theme.VioletPale
import kotlinx.coroutines.delay

/**
 * JOIN WITH A CODE — the new device's half of LOG IN ONCE.
 *
 * This device asks the door, then shows its code BIG (a TV across
 * the room reads it as well as a phone in the hand — the same
 * screen serves a TV-class join). The member says YES on a device
 * that is already theirs; this screen polls, and lands signed in
 * the moment the YES lands. A NO, or a code that dies of old age,
 * is spoken plainly, with one road back: TRY AGAIN.
 */
@Composable
fun DeviceJoinScreen(onBack: () -> Unit) {
    val app = LocalContext.current.applicationContext as MacksieApp
    val repository = app.deviceJoinRepository

    var start by remember { mutableStateOf<DeviceJoinStart?>(null) }
    var asking by remember { mutableStateOf(false) }
    var outcome by remember { mutableStateOf<String?>(null) }
    var note by remember { mutableStateOf<String?>(null) }

    fun ask() {
        asking = true
        outcome = null
        note = null
    }

    LaunchedEffect(asking) {
        if (!asking) return@LaunchedEffect
        val begun = runCatching { repository.startJoin() }.getOrElse {
            note = it.message ?: "The door could not be reached."
            asking = false
            return@LaunchedEffect
        }
        start = begun
        // Poll until the member answers, or the code dies.
        while (true) {
            delay(3_000)
            val poll = runCatching { repository.pollJoin(begun) }.getOrElse {
                note = it.message ?: "The door could not be reached."
                asking = false
                return@LaunchedEffect
            }
            when (poll.status) {
                JoinStatus.PENDING, JoinStatus.UNKNOWN -> Unit
                JoinStatus.APPROVED -> {
                    outcome = "YES. You are in."
                    asking = false
                    return@LaunchedEffect
                }
                JoinStatus.DENIED -> {
                    outcome = "The answer was NO. This device was not let in."
                    asking = false
                    return@LaunchedEffect
                }
                JoinStatus.EXPIRED -> {
                    outcome = "The code died of old age. Ask for a new one."
                    asking = false
                    return@LaunchedEffect
                }
            }
            if (begun.expiresAtMillis > 0 &&
                System.currentTimeMillis() > begun.expiresAtMillis
            ) {
                outcome = "The code died of old age. Ask for a new one."
                asking = false
                return@LaunchedEffect
            }
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 24.dp, vertical = 16.dp),
    ) {
        MacksieButton(onClick = onBack) { Text("← Back") }
        Spacer(Modifier.height(16.dp))
        TabletPanel(modifier = Modifier.fillMaxWidth()) {
            Text("Join with a code", style = MaterialTheme.typography.titleLarge, color = GoldPale)
            Spacer(Modifier.height(8.dp))
            val begun = start
            when {
                outcome != null -> {
                    Text(outcome!!, style = MaterialTheme.typography.bodyLarge, color = GoldBright)
                    if (!outcome!!.startsWith("Yes")) {
                        Spacer(Modifier.height(16.dp))
                        MacksieButton(
                            onClick = { start = null; ask() },
                            modifier = Modifier.fillMaxWidth(),
                        ) { Text("Try again") }
                    }
                }
                begun == null -> {
                    Text(
                        "This device asks your house to let it in. " +
                            "No name, no password here — a device you already hold says YES.",
                        style = MaterialTheme.typography.bodyMedium,
                        color = VioletPale,
                    )
                    note?.let {
                        Spacer(Modifier.height(8.dp))
                        Text(it, color = MaterialTheme.colorScheme.error)
                    }
                    Spacer(Modifier.height(16.dp))
                    MacksieButton(
                        onClick = { ask() },
                        enabled = !asking,
                        modifier = Modifier.fillMaxWidth(),
                    ) { Text("Ask to join") }
                }
                else -> {
                    Text(
                        begun.userCode,
                        style = MaterialTheme.typography.displayLarge,
                        color = GoldBright,
                        textAlign = TextAlign.Center,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    Spacer(Modifier.height(12.dp))
                    Text(
                        "On your other device, say YES to this code.",
                        style = MaterialTheme.typography.bodyLarge,
                        color = GoldPale,
                        textAlign = TextAlign.Center,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    Spacer(Modifier.height(8.dp))
                    Text(
                        "Waiting for the YES…",
                        style = MaterialTheme.typography.bodySmall,
                        color = VioletPale,
                        textAlign = TextAlign.Center,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    note?.let {
                        Spacer(Modifier.height(8.dp))
                        Text(it, color = MaterialTheme.colorScheme.error)
                    }
                }
            }
        }
    }
}
