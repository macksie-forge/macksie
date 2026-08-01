package com.macksie.home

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
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.macksie_core_ffi.enableKeyRecovery

/**
 * Manor — the home/dashboard. First screen answers KIN_APP_V1's five
 * questions: who is here, what they may do, which devices carry it, what is
 * waiting to sync, and what cannot be undone.
 */
@Composable
fun ManorScreen(
    repository: MacksieRepository,
    reportStatus: (String) -> Unit,
) {
    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(20.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Spacer(modifier = Modifier.height(12.dp))

        Text(
            text = "MACKSIE.",
            color = Color.White,
            fontSize = 44.sp,
            fontWeight = FontWeight.Black,
        )

        Text(
            text = "Your own Manor — identity, devices, Wards, and honest " +
                "sync state, on this phone's own Core.",
            color = MacksieMuted,
        )

        repository.coreInfo?.let { info ->
            IdentityCard(repository, info)
        } ?: run {
            MacksieCard(title = null) {
                Text(
                    text = "Not connected yet. Connect to this phone's " +
                        "embedded Core or a remote node from Settings.",
                    color = MacksieWarn,
                    fontWeight = FontWeight.Bold,
                )
            }
        }

        PeopleCard(repository)

        DevicesCard(repository)

        if (repository.usingEmbeddedCore && repository.isEmbeddedCoreRunning) {
            RecoveryCard(reportStatus)
        }

        WardsCard(repository)

        Text(
            text = "Macksie Android 0.0.1",
            color = MacksieMuted,
            modifier = Modifier.padding(bottom = 36.dp),
        )
    }
}

@Composable
private fun RecoveryCard(reportStatus: (String) -> Unit) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var recovery by remember { mutableStateOf("") }
    var confirmation by remember { mutableStateOf("") }
    var working by remember { mutableStateOf(false) }

    MacksieCard(title = "KEY RECOVERY") {
        Text(
            text = "Add an independent recovery passphrase before exporting a backup. " +
                "It can rebind your identity to a replacement phone without exporting " +
                "this phone's hardware key.",
            color = MacksieMuted,
        )
        Spacer(modifier = Modifier.height(10.dp))
        OutlinedTextField(
            value = recovery,
            onValueChange = { recovery = it },
            label = { Text("Recovery passphrase") },
            visualTransformation = PasswordVisualTransformation(),
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
        OutlinedTextField(
            value = confirmation,
            onValueChange = { confirmation = it },
            label = { Text("Confirm recovery passphrase") },
            visualTransformation = PasswordVisualTransformation(),
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
        Button(
            enabled = !working && recovery.length >= 12 && recovery == confirmation,
            colors = ButtonDefaults.buttonColors(containerColor = MacksieYellow),
            onClick = {
                working = true
                scope.launch {
                    val result = withContext(Dispatchers.IO) {
                        runCatching {
                            val platformSecret =
                                AndroidKeySecretStore(context).secretForExplicitProtection()
                            enableKeyRecovery(platformSecret, recovery)
                            "Recovery slot enabled. Export a fresh backup now."
                        }.getOrElse { error ->
                            "Recovery was not enabled: ${error.message ?: "unknown error"}"
                        }
                    }
                    recovery = ""
                    confirmation = ""
                    working = false
                    reportStatus(result)
                }
            },
        ) {
            Text(if (working) "ENABLING…" else "ENABLE RECOVERY", color = Color.Black)
        }
        Text(
            text = "Macksie cannot recover a forgotten recovery passphrase. Keep it " +
                "separate from the backup file.",
            color = MacksieWarn,
            fontSize = 12.sp,
        )
    }
}

@Composable
private fun IdentityCard(
    repository: MacksieRepository,
    info: CoreInfo,
) {
    MacksieCard(title = "IDENTITY") {
        Detail("Identity", info.identity)
        Detail("Name", info.displayName)

        val coreLabel = if (repository.usingEmbeddedCore) {
            "This phone (embedded Core)"
        } else {
            "Remote node"
        }

        Detail("Core", coreLabel)
        Detail("Device", "${info.deviceName} · ${info.deviceType}")
        Detail("Version", info.version)

        Spacer(modifier = Modifier.height(12.dp))

        Text(
            text = if (repository.usingEmbeddedCore) {
                if (repository.isEmbeddedCoreRunning) {
                    "This phone is running its own Core — works offline."
                } else {
                    "Embedded Core not running yet — refresh or reopen the app."
                }
            } else {
                "Connected to a remote node; Kin management is local-only."
            },
            color = if (repository.usingEmbeddedCore) MacksieGood else MacksieMuted,
            fontWeight = FontWeight.Bold,
        )

        repository.lastRefreshError?.let { error ->
            Spacer(modifier = Modifier.height(8.dp))

            Text(
                text = "Refresh note: $error",
                color = MacksieWarn,
            )
        }
    }
}

@Composable
private fun PeopleCard(repository: MacksieRepository) {
    MacksieCard(title = "YOUR PEOPLE") {
        val relationships = repository.relationships

        if (relationships.isEmpty()) {
            Text(
                text = "No relationships yet. Propose one from the Kin tab " +
                    "— a relationship is mutual recognition, not authority.",
                color = MacksieMuted,
            )
        } else {
            relationships.forEach { relationship ->
                val myIdentity = repository.coreInfo?.identity ?: ""
                val peer = relationship.otherLabel(myIdentity)
                val syncLabel = repository.syncLabelFor(myIdentity, relationship)
                val kind = syncStateKind(syncLabel)

                Text(
                    text = peer,
                    color = Color.White,
                    fontWeight = FontWeight.Bold,
                )

                SyncChip(label = syncLabel, state = kind)

                Spacer(modifier = Modifier.height(10.dp))
            }
        }

        val pendingRequests = repository.notifications
            .count { !it.read && (it.kind == "kin_proposal" || it.kind == "relationship_proposal") }

        if (pendingRequests > 0) {
            Spacer(modifier = Modifier.height(8.dp))

            Text(
                text = "$pendingRequests request(s) awaiting your decision",
                color = MacksieWarn,
                fontWeight = FontWeight.Bold,
            )
        }
    }
}

@Composable
private fun DevicesCard(repository: MacksieRepository) {
    MacksieCard(title = "DEVICES") {
        if (repository.devices.isEmpty()) {
            Text(
                text = "No devices paired to this Core yet. Pair one from " +
                    "the Kin tab.",
                color = MacksieMuted,
            )
        } else {
            repository.devices.forEach { device ->
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(vertical = 5.dp),
                ) {
                    Text(
                        text = device.deviceName,
                        color = Color.White,
                        modifier = Modifier.weight(1f),
                    )

                    Text(
                        text = device.deviceType,
                        color = MacksieMuted,
                    )
                }
            }
        }
    }
}

@Composable
private fun WardsCard(repository: MacksieRepository) {
    MacksieCard(title = "WARDS") {
        Text(
            text = "These are the eighteen Wards in your Macksie. " +
                "Com is also available from the global Messages destination.",
            color = MacksieMuted,
        )

        Spacer(modifier = Modifier.height(12.dp))

        MACKSIE_WARDS.chunked(3).forEach { rowWards ->
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(vertical = 4.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                rowWards.forEach { ward ->
                    WardTile(ward, Modifier.weight(1f))
                }

                repeat(3 - rowWards.size) {
                    Spacer(modifier = Modifier.weight(1f))
                }
            }
        }
    }
}

@Composable
private fun WardTile(ward: Ward, modifier: Modifier) {
    Column(
        modifier = modifier
            .padding(6.dp),
    ) {
        Text(
            text = ward.name,
            color = Color.White,
            fontWeight = FontWeight.Bold,
            fontSize = 14.sp,
        )

        Text(
            text = ward.statusLabel,
            color = when (ward.status) {
                "live" -> MacksieGood
                "progress" -> MacksieWarn
                else -> MacksieMuted
            },
            fontSize = 9.sp,
            fontWeight = FontWeight.Bold,
        )
    }
}
