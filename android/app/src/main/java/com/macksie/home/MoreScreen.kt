package com.macksie.home

import android.content.Context
import android.content.Intent
import android.provider.Settings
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
 * Settings — Core source (embedded vs remote), launcher mode, and the
 * capability screen that says exactly what this host can do, per
 * `docs/MACKSIE_ONE_APP_OS_V1.md` Proof 1.
 */
@Composable
fun MoreScreen(
    repository: MacksieRepository,
    reportStatus: (String) -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()

    var urlInput by remember { mutableStateOf(repository.coreUrl) }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(20.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Spacer(modifier = Modifier.height(12.dp))

        SectionHeader("CORE SOURCE")

        MacksieCard(title = "WHICH CORE THIS PHONE TALKS TO") {
            Text(
                text = if (repository.usingEmbeddedCore) {
                    "This phone runs its own embedded Core (127.0.0.1:7331) " +
                        "and works fully offline."
                } else {
                    "This phone is a client of a remote node — Kin management " +
                        "is local-only."
                },
                color = if (repository.usingEmbeddedCore) MacksieGood else MacksieWarn,
                fontWeight = FontWeight.Bold,
            )

            Spacer(modifier = Modifier.height(12.dp))

            OutlinedTextField(
                value = urlInput,
                onValueChange = { urlInput = it },
                modifier = Modifier.fillMaxWidth(),
                label = { Text("Core URL") },
                singleLine = true,
            )

            Spacer(modifier = Modifier.height(12.dp))

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Button(
                    enabled = !repository.busy && urlInput.isNotBlank(),
                    modifier = Modifier.weight(1f),
                    onClick = {
                        repository.updateCoreUrl(urlInput)
                        repository.busyRun(scope, {
                            repository.connect()
                        }, reportStatus)
                    },
                    colors = ButtonDefaults.buttonColors(
                        containerColor = MacksieYellow,
                        contentColor = Color.Black,
                    ),
                ) {
                    Text("CONNECT", fontWeight = FontWeight.Black)
                }

                Button(
                    enabled = !repository.busy && !repository.usingEmbeddedCore,
                    modifier = Modifier.weight(1f),
                    onClick = {
                        urlInput = EMBEDDED_CORE_URL
                        repository.resetToEmbeddedCore()
                        reportStatus("Switched to this phone's embedded Core")
                    },
                    colors = ButtonDefaults.buttonColors(
                        containerColor = MacksieYellow,
                        contentColor = Color.Black,
                    ),
                ) {
                    Text("USE EMBEDDED", fontWeight = FontWeight.Black)
                }
            }
        }

        SectionHeader("IPTV")

        MacksieCard(title = "SHARED IPTV") {
            Text(
                text = "The shared IPTV module served by this Core.",
                color = MacksieMuted,
            )

            Spacer(modifier = Modifier.height(12.dp))

            Button(
                modifier = Modifier.fillMaxWidth(),
                onClick = {
                    context.startActivity(
                        Intent(context, IptvActivity::class.java)
                            .putExtra(
                                IptvActivity.EXTRA_CORE_URL,
                                repository.coreUrl,
                            ),
                    )
                },
                colors = ButtonDefaults.buttonColors(
                    containerColor = MacksieYellow,
                    contentColor = Color.Black,
                ),
            ) {
                Text("OPEN IPTV", fontWeight = FontWeight.Black)
            }
        }

        SectionHeader("LAUNCHER MODE")

        LauncherCard(context)

        SectionHeader("WHAT THIS HOST CAN DO")

        CapabilityCard(repository)

        SectionHeader("ABOUT")

        AboutCard(repository)
    }
}

@Composable
private fun LauncherCard(context: Context) {
    MacksieCard(title = "HOME APP") {
        Text(
            text = "Macksie is registered as a selectable Home app. Choosing " +
                "it here does not flash your phone or lock it down — it only " +
                "makes this dashboard your launcher, and you can switch back " +
                "any time.",
            color = MacksieMuted,
        )

        Spacer(modifier = Modifier.height(12.dp))

        Button(
            modifier = Modifier.fillMaxWidth(),
            onClick = {
                runCatching {
                    context.startActivity(
                        Intent(Settings.ACTION_HOME_SETTINGS)
                            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
                    )
                }
            },
            colors = ButtonDefaults.buttonColors(
                containerColor = MacksieYellow,
                contentColor = Color.Black,
            ),
        ) {
            Text("CHOOSE HOME APP", fontWeight = FontWeight.Black)
        }
    }
}

@Composable
private fun CapabilityCard(repository: MacksieRepository) {
    MacksieCard(title = "CAPABILITIES") {
        Text(
            text = "This phone is a Macksie Companion. It runs the same Core " +
                "as every Macksie surface, but the host sets honest limits:",
            color = MacksieMuted,
        )

        Spacer(modifier = Modifier.height(10.dp))

        CapabilityRow("Own embedded Core", if (repository.isEmbeddedCoreRunning) "RUNNING" else "STARTING", MacksieGood)
        CapabilityRow("Works fully offline", "YES", MacksieGood)
        CapabilityRow("Pair with nearby nodes", "YES", MacksieGood)
        CapabilityRow("Kin relationships & grants", "YES", MacksieGood)
        CapabilityRow("Encrypted messages (Com)", "YES", MacksieGood)
        CapabilityRow("Kin-gated albums (Pic)", "YES", MacksieGood)
        CapabilityRow("Vault file backup", "YES", MacksieGood)
        CapabilityRow("LAN hosting (default)", "NO", MacksieWarn)
        CapabilityRow("Background sync guarantee", "NO", MacksieWarn)

        Spacer(modifier = Modifier.height(10.dp))

        Text(
            text = "Android suspends background apps; syncing happens when " +
                "the app is open. That is why the phone pairs with a node " +
                "for continuous service.",
            color = MacksieMuted,
        )
    }
}

@Composable
private fun CapabilityRow(label: String, value: String, color: Color) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(vertical = 4.dp),
    ) {
        Text(
            text = label,
            color = Color.White,
            modifier = Modifier.weight(1f),
        )

        Text(
            text = value,
            color = color,
            fontWeight = FontWeight.Bold,
        )
    }
}

@Composable
private fun AboutCard(repository: MacksieRepository) {
    MacksieCard(title = "ABOUT") {
        Detail("App", "Macksie Android Companion 0.0.1")
        Detail("Embedded Core", if (repository.isEmbeddedCoreRunning) "running" else "not running")
        Detail("Paired identity", repository.pairedIdentity ?: "none")
        Detail(
            "Repo",
            "https://git.macksie.com/maxwell/macksie",
        )

        Spacer(modifier = Modifier.height(12.dp))

        Text(
            text = "No overlords. Small Crowns. Free people. Open code.",
            color = MacksieYellow,
            fontWeight = FontWeight.Bold,
        )
    }
}
