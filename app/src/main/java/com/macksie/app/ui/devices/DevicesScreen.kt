package com.macksie.app.ui.devices
import com.macksie.app.ui.theme.MacksieTextField
import com.macksie.app.ui.theme.MacksieButton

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
import com.macksie.app.devices.MemberDevice
import com.macksie.app.devices.PendingJoin
import com.macksie.app.devices.deviceClassSign
import com.macksie.app.ui.theme.GoldBright
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.TabletPanel
import com.macksie.app.ui.theme.VioletPale
import kotlinx.coroutines.launch
import java.text.DateFormat
import java.util.Date

/**
 * MY DEVICES — the centre's face for LOG IN ONCE.
 *
 * Every device that can speak for the member, in rows: its class
 * sign and name, THIS DEVICE marked, when it was last seen, and
 * who let it in. Waiting joins stand at the top with YES / NO.
 * The ADD A DEVICE road is the same words the new device hears:
 * type the code it shows, the join appears, say YES or NO.
 * REVOKE asks once, in plain words, before it speaks.
 */
@Composable
fun DevicesScreen(onBack: () -> Unit) {
    val app = LocalContext.current.applicationContext as MacksieApp
    val repository = app.deviceJoinRepository
    val scope = rememberCoroutineScope()

    var devices by remember { mutableStateOf<List<MemberDevice>?>(null) }
    var pending by remember { mutableStateOf<List<PendingJoin>>(emptyList()) }
    var note by remember { mutableStateOf<String?>(null) }
    var codeText by remember { mutableStateOf("") }
    var foundCode by remember { mutableStateOf<String?>(null) }
    var revokeAsk by remember { mutableStateOf<MemberDevice?>(null) }

    fun reload() {
        scope.launch {
            runCatching { repository.devices() }.fold(
                onSuccess = { devices = it },
                onFailure = { note = it.message ?: "Your devices could not be read." },
            )
            runCatching { repository.pendingJoins() }.fold(
                onSuccess = { pending = it },
                onFailure = { note = it.message ?: "The waiting joins could not be read." },
            )
        }
    }

    LaunchedEffect(Unit) { reload() }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 24.dp, vertical = 16.dp),
    ) {
        MacksieButton(onClick = onBack) { Text("← THE CENTRE") }
        Spacer(Modifier.height(16.dp))
        Text("MY DEVICES", style = MaterialTheme.typography.titleLarge, color = GoldPale)
        note?.let {
            Spacer(Modifier.height(8.dp))
            Text(it, style = MaterialTheme.typography.bodySmall, color = GoldBright)
        }

        if (pending.isNotEmpty()) {
            Spacer(Modifier.height(20.dp))
            Text("WAITING TO JOIN", style = MaterialTheme.typography.titleMedium, color = GoldBright)
            pending.forEach { join ->
                Spacer(Modifier.height(10.dp))
                PendingJoinRow(
                    join = join,
                    onYes = {
                        scope.launch {
                            runCatching { repository.approve(join) }.fold(
                                onSuccess = { note = "YES spoken. ${join.name} is in." },
                                onFailure = { note = it.message ?: "The YES could not be spoken." },
                            )
                            reload()
                        }
                    },
                    onNo = {
                        scope.launch {
                            runCatching { repository.deny(join.userCode) }.fold(
                                onSuccess = { note = "NO spoken. ${join.name} was not let in." },
                                onFailure = { note = it.message ?: "The NO could not be spoken." },
                            )
                            reload()
                        }
                    },
                )
            }
        }

        Spacer(Modifier.height(20.dp))
        Text("ADD A DEVICE", style = MaterialTheme.typography.titleMedium, color = GoldBright)
        Spacer(Modifier.height(6.dp))
        Text(
            "On the new device, choose JOIN WITH A CODE. Type the code it shows here.",
            style = MaterialTheme.typography.bodySmall,
            color = VioletPale,
        )
        Spacer(Modifier.height(8.dp))
        Row(modifier = Modifier.fillMaxWidth()) {
            MacksieTextField(
                value = codeText,
                onValueChange = { codeText = it },
                label = "The code",
                singleLine = true,
                modifier = Modifier.weight(1f),
            )
            Spacer(Modifier.width(12.dp))
            MacksieButton(
                onClick = {
                    foundCode = codeText.trim()
                    reload()
                },
            ) { Text("FIND IT") }
        }
        val wanted = foundCode
        if (wanted != null) {
            val match = pending.firstOrNull { it.userCode.equals(wanted, ignoreCase = true) }
            Spacer(Modifier.height(10.dp))
            if (match == null) {
                Text(
                    "No device is waiting with that code yet. Give it a moment, then FIND IT again.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                )
            } else {
                PendingJoinRow(
                    join = match,
                    onYes = {
                        scope.launch {
                            runCatching { repository.approve(match) }.fold(
                                onSuccess = { note = "YES spoken. ${match.name} is in." },
                                onFailure = { note = it.message ?: "The YES could not be spoken." },
                            )
                            reload()
                        }
                    },
                    onNo = {
                        scope.launch {
                            runCatching { repository.deny(match.userCode) }.fold(
                                onSuccess = { note = "NO spoken. ${match.name} was not let in." },
                                onFailure = { note = it.message ?: "The NO could not be spoken." },
                            )
                            reload()
                        }
                    },
                )
            }
        }

        Spacer(Modifier.height(20.dp))
        val list = devices
        if (list == null) {
            Text("Your devices are being read…", style = MaterialTheme.typography.bodyMedium, color = VioletPale)
        } else if (list.isEmpty()) {
            Text("No devices stand yet.", style = MaterialTheme.typography.bodyMedium, color = VioletPale)
        } else {
            list.forEach { device ->
                Spacer(Modifier.height(10.dp))
                TabletPanel(modifier = Modifier.fillMaxWidth()) {
                    Text(
                        "${deviceClassSign(device.deviceClass)}  ${device.name}",
                        style = MaterialTheme.typography.titleMedium,
                        color = GoldBright,
                    )
                    Spacer(Modifier.height(4.dp))
                    Text(
                        buildString {
                            if (device.thisDevice) append("THIS DEVICE · ")
                            append(
                                device.lastSeenAtMillis?.let {
                                    "Last seen ${DateFormat.getDateTimeInstance(DateFormat.SHORT, DateFormat.SHORT).format(Date(it))}"
                                } ?: "Last seen time not spoken",
                            )
                            device.addedBy?.let { append(" · Let in by $it") }
                        },
                        style = MaterialTheme.typography.bodySmall,
                        color = VioletPale,
                    )
                    if (device.revoked) {
                        Spacer(Modifier.height(4.dp))
                        Text(
                            "REVOKED — it cannot speak for you.",
                            style = MaterialTheme.typography.bodySmall,
                            color = GoldPale,
                        )
                    }
                    if (!device.thisDevice && !device.revoked) {
                        Spacer(Modifier.height(10.dp))
                        val asking = revokeAsk?.deviceId == device.deviceId
                        if (!asking) {
                            MacksieButton(onClick = { revokeAsk = device }) { Text("REVOKE") }
                        } else {
                            Text(
                                "This device will be signed out and cannot speak for you until it joins again.",
                                style = MaterialTheme.typography.bodyMedium,
                                color = GoldPale,
                            )
                            Spacer(Modifier.height(8.dp))
                            Row {
                                MacksieButton(
                                    onClick = {
                                        revokeAsk = null
                                        scope.launch {
                                            runCatching { repository.revoke(device.deviceId) }.fold(
                                                onSuccess = { note = "${device.name} is signed out." },
                                                onFailure = { note = it.message ?: "The revoke could not be spoken." },
                                            )
                                            reload()
                                        }
                                    },
                                ) { Text("YES") }
                                Spacer(Modifier.width(12.dp))
                                MacksieButton(onClick = { revokeAsk = null }) { Text("NO") }
                            }
                        }
                    }
                }
            }
        }
        Spacer(Modifier.height(24.dp))
    }
}

@Composable
private fun PendingJoinRow(join: PendingJoin, onYes: () -> Unit, onNo: () -> Unit) {
    TabletPanel(modifier = Modifier.fillMaxWidth()) {
        Text(
            "${deviceClassSign(join.deviceClass)}  ${join.name} · code ${join.userCode}",
            style = MaterialTheme.typography.titleMedium,
            color = GoldBright,
        )
        Spacer(Modifier.height(4.dp))
        Text(
            "This device asks to speak for you. Say YES only if the code is the one it shows.",
            style = MaterialTheme.typography.bodySmall,
            color = VioletPale,
        )
        Spacer(Modifier.height(10.dp))
        Row {
            MacksieButton(onClick = onYes) { Text("YES") }
            Spacer(Modifier.width(12.dp))
            MacksieButton(onClick = onNo) { Text("NO") }
        }
    }
}
