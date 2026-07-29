package com.macksie.home

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.background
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
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.launch

private val MacksieYellow = Color(0xFFFFD400)
private val MacksieBackground = Color(0xFF090909)
private val MacksiePanel = Color(0xFF171717)
private val MacksieBorder = Color(0xFF303030)
private val MacksieMuted = Color(0xFFA7A7A7)

/**
 * Placeholder port advertised for nearby-device discovery until a Core runs
 * embedded in this app (see plan phase 4) — until then there is nothing
 * real listening on this port, so a discovered peer isn't yet connectable,
 * only visible.
 */
private const val NEARBY_PLACEHOLDER_PORT = 47332

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        val deviceIdentity = DeviceIdentity(applicationContext)

        setContent {
            MacksieTheme {
                MacksieScreen(deviceIdentity)
            }
        }
    }
}

@Composable
private fun MacksieTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = darkColorScheme(
            primary = MacksieYellow,
            onPrimary = Color.Black,
            background = MacksieBackground,
            onBackground = Color.White,
            surface = MacksiePanel,
            onSurface = Color.White,
        ),
        content = content,
    )
}

@Composable
private fun MacksieScreen(device: DeviceIdentity) {
    val context = LocalContext.current

    val preferences = context.getSharedPreferences(
        "macksie_android_settings",
        android.content.Context.MODE_PRIVATE,
    )

    var coreUrl by remember {
        mutableStateOf(
            preferences.getString("core_url", "").orEmpty(),
        )
    }

    var pairingCode by remember {
        mutableStateOf("")
    }

    var message by remember {
        mutableStateOf(
            "Hello from the first native Macksie Android app.",
        )
    }

    var targetIdentity by remember {
        mutableStateOf("")
    }

    var federatedMessage by remember {
        mutableStateOf("")
    }

    var coreInfo by remember {
        mutableStateOf<CoreInfo?>(null)
    }

    var status by remember {
        mutableStateOf(
            device.pairedIdentity?.let {
                "Previously paired with $it"
            } ?: "Enter the phone URL shown by Macksie Core.",
        )
    }

    var busy by remember {
        mutableStateOf(false)
    }

    val scope = rememberCoroutineScope()

    val nearbyPeers = remember {
        mutableStateListOf<NearbyPeer>()
    }

    DisposableEffect(Unit) {
        val discovery = NearbyDiscovery(context)

        discovery.startAdvertising(
            identity = device.deviceName,
            port = NEARBY_PLACEHOLDER_PORT,
        )

        discovery.startDiscovery(
            onPeerFound = { peer ->
                val existingIndex = nearbyPeers.indexOfFirst { found ->
                    found.identity == peer.identity && found.host == peer.host
                }

                if (existingIndex >= 0) {
                    nearbyPeers[existingIndex] = peer
                } else {
                    nearbyPeers.add(peer)
                }
            },
            onPeerLost = { serviceName ->
                nearbyPeers.removeAll { peer -> peer.identity == serviceName }
            },
        )

        onDispose {
            discovery.stopAdvertising()
            discovery.stopDiscovery()
        }
    }

    fun perform(
        workingMessage: String,
        action: suspend () -> String,
    ) {
        scope.launch {
            busy = true
            status = workingMessage

            status = try {
                action()
            } catch (error: Exception) {
                "Error: ${error.message ?: "Unknown error"}"
            } finally {
                busy = false
            }
        }
    }

    Surface(
        modifier = Modifier.fillMaxSize(),
        color = MacksieBackground,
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
                text = "Your personal internet operating system.",
                color = MacksieMuted,
            )

            StatusCard(status = status)

            MacksieCard(title = "NEARBY MACKSIE DEVICES") {
                Text(
                    text = "Found on this Wi-Fi with no internet needed. " +
                        "Tap one to fill in its address below.",
                    color = MacksieMuted,
                )

                Spacer(modifier = Modifier.height(12.dp))

                if (nearbyPeers.isEmpty()) {
                    Text(
                        text = "Searching…",
                        color = MacksieMuted,
                    )
                } else {
                    nearbyPeers.forEach { peer ->
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable {
                                    coreUrl = "http://${peer.host}:${peer.port}"
                                }
                                .padding(vertical = 8.dp),
                        ) {
                            Text(
                                text = peer.identity,
                                color = Color.White,
                                modifier = Modifier.weight(1f),
                            )

                            Text(
                                text = "${peer.host}:${peer.port}",
                                color = MacksieMuted,
                            )
                        }
                    }
                }
            }

            MacksieCard(title = "1 · CONNECT TO CORE") {
                OutlinedTextField(
                    value = coreUrl,
                    onValueChange = { value ->
                        coreUrl = value
                    },
                    modifier = Modifier.fillMaxWidth(),
                    label = {
                        Text("Phone gateway URL")
                    },
                    placeholder = {
                        Text("http://192.168.1.50:7332")
                    },
                    singleLine = true,
                )

                Spacer(modifier = Modifier.height(12.dp))

                Button(
                    enabled = !busy && coreUrl.isNotBlank(),
                    onClick = {
                        preferences.edit()
                            .putString(
                                "core_url",
                                coreUrl.trim().trimEnd('/'),
                            )
                            .apply()

                        perform("Connecting to Macksie Core…") {
                            val info = MacksieClient(
                                coreUrl,
                                device,
                            ).connect()

                            coreInfo = info

                            "Connected to ${info.identity}"
                        }
                    },
                    colors = ButtonDefaults.buttonColors(
                        containerColor = MacksieYellow,
                        contentColor = Color.Black,
                    ),
                ) {
                    Text(
                        text = "CONNECT",
                        fontWeight = FontWeight.Black,
                    )
                }

                coreInfo?.let { info ->
                    Spacer(modifier = Modifier.height(16.dp))

                    Detail("Identity", info.identity)
                    Detail("Name", info.displayName)
                    Detail(
                        "Core device",
                        "${info.deviceName} · ${info.deviceType}",
                    )
                    Detail("Core version", info.version)
                }
            }

            MacksieCard(title = "2 · PAIR THIS PHONE") {
                Text(
                    text = "Start pairing from the private desktop dashboard, then enter its six-digit code here.",
                    color = MacksieMuted,
                )

                Spacer(modifier = Modifier.height(12.dp))

                OutlinedTextField(
                    value = pairingCode,
                    onValueChange = { value ->
                        pairingCode = value
                            .filter(Char::isDigit)
                            .take(6)
                    },
                    modifier = Modifier.fillMaxWidth(),
                    label = {
                        Text("Six-digit pairing code")
                    },
                    keyboardOptions = KeyboardOptions(
                        keyboardType = KeyboardType.Number,
                    ),
                    singleLine = true,
                )

                Spacer(modifier = Modifier.height(12.dp))

                Button(
                    enabled = (
                        !busy &&
                            coreUrl.isNotBlank() &&
                            pairingCode.length == 6
                        ),
                    onClick = {
                        perform("Verifying this phone…") {
                            val trusted = MacksieClient(
                                coreUrl,
                                device,
                            ).pair(pairingCode)

                            pairingCode = ""

                            "${trusted.deviceName} is now trusted by ${trusted.identity}"
                        }
                    },
                    colors = ButtonDefaults.buttonColors(
                        containerColor = MacksieYellow,
                        contentColor = Color.Black,
                    ),
                ) {
                    Text(
                        text = "PAIR PHONE",
                        fontWeight = FontWeight.Black,
                    )
                }
            }

            MacksieCard(title = "3 · SEND A SIGNED MESSAGE") {
                OutlinedTextField(
                    value = message,
                    onValueChange = { value ->
                        message = value
                    },
                    modifier = Modifier.fillMaxWidth(),
                    label = {
                        Text("Message")
                    },
                    minLines = 3,
                )

                Spacer(modifier = Modifier.height(12.dp))

                Button(
                    enabled = (
                        !busy &&
                            coreUrl.isNotBlank() &&
                            message.isNotBlank()
                        ),
                    onClick = {
                        perform("Signing and sending message…") {
                            val stored = MacksieClient(
                                coreUrl,
                                device,
                            ).sendMessage(message)

                            "Signed message accepted: ${stored.messageId.take(8)}"
                        }
                    },
                    colors = ButtonDefaults.buttonColors(
                        containerColor = MacksieYellow,
                        contentColor = Color.Black,
                    ),
                ) {
                    Text(
                        text = "SEND SIGNED MESSAGE",
                        fontWeight = FontWeight.Black,
                    )
                }
            }

            MacksieCard(title = "4 · SEND TO ANOTHER IDENTITY") {
                Text(
                    text = "Ask this phone's Core to relay a message to someone else's Macksie identity, through the directory.",
                    color = MacksieMuted,
                )

                Spacer(modifier = Modifier.height(12.dp))

                OutlinedTextField(
                    value = targetIdentity,
                    onValueChange = { value ->
                        targetIdentity = value
                    },
                    modifier = Modifier.fillMaxWidth(),
                    label = {
                        Text("Their identity")
                    },
                    placeholder = {
                        Text("scarlett.macksie.com")
                    },
                    singleLine = true,
                )

                Spacer(modifier = Modifier.height(12.dp))

                OutlinedTextField(
                    value = federatedMessage,
                    onValueChange = { value ->
                        federatedMessage = value
                    },
                    modifier = Modifier.fillMaxWidth(),
                    label = {
                        Text("Message")
                    },
                    minLines = 3,
                )

                Spacer(modifier = Modifier.height(12.dp))

                Button(
                    enabled = (
                        !busy &&
                            coreUrl.isNotBlank() &&
                            targetIdentity.isNotBlank() &&
                            federatedMessage.isNotBlank()
                        ),
                    onClick = {
                        perform("Relaying message through the directory…") {
                            val sentTo = MacksieClient(
                                coreUrl,
                                device,
                            ).sendFederatedMessage(
                                targetIdentity,
                                federatedMessage,
                            )

                            "Message relayed to $sentTo"
                        }
                    },
                    colors = ButtonDefaults.buttonColors(
                        containerColor = MacksieYellow,
                        contentColor = Color.Black,
                    ),
                ) {
                    Text(
                        text = "SEND ACROSS MACKSIE",
                        fontWeight = FontWeight.Black,
                    )
                }
            }

            MacksieCard(title = "THIS ANDROID DEVICE") {
                Detail("Name", device.deviceName)
                Detail("Type", device.deviceType)
                Detail("Device ID", device.deviceId)
                Detail(
                    "Public key",
                    device.publicKeyBase64(),
                )
            }

            Text(
                text = "Macksie Android 0.0.1",
                color = MacksieMuted,
                modifier = Modifier.padding(
                    top = 8.dp,
                    bottom = 36.dp,
                ),
            )
        }
    }
}

@Composable
private fun StatusCard(status: String) {
    Card(
        modifier = Modifier.fillMaxWidth(),
        shape = RoundedCornerShape(18.dp),
        colors = CardDefaults.cardColors(
            containerColor = Color(0xFF292400),
        ),
    ) {
        Text(
            text = status,
            color = MacksieYellow,
            fontWeight = FontWeight.Bold,
            modifier = Modifier.padding(18.dp),
        )
    }
}

@Composable
private fun MacksieCard(
    title: String,
    content: @Composable () -> Unit,
) {
    Card(
        modifier = Modifier.fillMaxWidth(),
        shape = RoundedCornerShape(18.dp),
        colors = CardDefaults.cardColors(
            containerColor = MacksiePanel,
        ),
        border = androidx.compose.foundation.BorderStroke(
            width = 1.dp,
            color = MacksieBorder,
        ),
    ) {
        Column(
            modifier = Modifier.padding(20.dp),
        ) {
            Text(
                text = title,
                color = MacksieYellow,
                fontWeight = FontWeight.Black,
            )

            Spacer(modifier = Modifier.height(14.dp))

            content()
        }
    }
}

@Composable
private fun Detail(label: String, value: String) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(vertical = 5.dp),
    ) {
        Text(
            text = label,
            color = MacksieMuted,
            modifier = Modifier.weight(0.34f),
        )

        Text(
            text = value,
            color = Color.White,
            modifier = Modifier.weight(0.66f),
        )
    }
}
