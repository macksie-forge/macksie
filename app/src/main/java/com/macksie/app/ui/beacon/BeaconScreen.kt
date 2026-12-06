package com.macksie.app.ui.beacon
import com.macksie.app.ui.theme.MacksieButton
import com.macksie.app.ui.theme.MacksieTextButton
import com.macksie.app.ui.theme.MacksieSecondaryButton

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import com.macksie.app.MacksieApp
import com.macksie.app.beacon.BeaconRuntime
import com.macksie.app.beacon.HeardPeer
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.Starlight
import com.macksie.app.ui.theme.TabletPanel
import com.macksie.app.ui.theme.VioletPale
import kotlinx.coroutines.delay

class BeaconViewModel(private val runtime: BeaconRuntime) : ViewModel() {
    val peers = runtime.peers
    val sending = runtime.sending

    fun setSending(on: Boolean) = runtime.setSending(on)
}

/**
 * The beacon: presence with no internet. Cores and phones call out on
 * the local network alone — signed announcements, verified the same
 * way the Core verifies them — and this panel is where the member
 * hears who is near and chooses whether to call back.
 *
 * v1 carries presence only, and only while Macksie is open: no
 * messages ride the beacon yet, and nothing calls out in the
 * background. Both limits are spoken on the panel itself.
 */
@Composable
fun BeaconScreen(accountName: String, onBack: () -> Unit) {
    val app = LocalContext.current.applicationContext as MacksieApp
    val vm: BeaconViewModel = viewModel(
        factory = viewModelFactory {
            initializer { BeaconViewModel(app.beaconRuntime) }
        },
    )
    val peers by vm.peers.collectAsState()
    val sending by vm.sending.collectAsState()

    // A slow heartbeat so "heard just now" ages honestly while watched.
    var tick by remember { mutableStateOf(0) }
    LaunchedEffect(Unit) {
        while (true) {
            delay(15_000)
            tick++
        }
    }
    @Suppress("UNUSED_EXPRESSION") tick

    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(horizontal = 24.dp, vertical = 16.dp),
    ) {
        Row(modifier = Modifier.fillMaxWidth()) {
            MacksieTextButton(onClick = onBack) {
                Text("‹ THE BUTTERFLY", color = VioletPale)
            }
        }
        Spacer(Modifier.height(8.dp))
        Text("THE BEACON", style = MaterialTheme.typography.titleLarge, color = GoldPale)
        Spacer(Modifier.height(8.dp))
        Text(
            "The beacon is for the days with no internet. It calls out on the air " +
                "of this place alone — the local network — and hears whoever " +
                "answers. In this first form it carries presence: who is near.",
            style = MaterialTheme.typography.bodyMedium,
            color = Starlight,
        )
        Spacer(Modifier.height(24.dp))

        TabletPanel(modifier = Modifier.fillMaxWidth()) {
            if (sending) {
                Text(
                    "Your beacon is lit.",
                    style = MaterialTheme.typography.titleMedium,
                    color = GoldPale,
                )
                Spacer(Modifier.height(4.dp))
                Text(
                    "You call out as $accountName, and nearby folk can hear you.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = Starlight,
                )
                Spacer(Modifier.height(16.dp))
                MacksieSecondaryButton(
                    onClick = { vm.setSending(false) },
                    modifier = Modifier.fillMaxWidth(),
                ) { Text("QUIET MY BEACON") }
            } else {
                Text(
                    "Your beacon is quiet.",
                    style = MaterialTheme.typography.titleMedium,
                    color = GoldPale,
                )
                Spacer(Modifier.height(4.dp))
                Text(
                    "You hear, but you do not call out.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = Starlight,
                )
                Spacer(Modifier.height(16.dp))
                MacksieButton(
                    onClick = { vm.setSending(true) },
                    modifier = Modifier.fillMaxWidth(),
                ) { Text("LIGHT MY BEACON") }
            }
        }
        Spacer(Modifier.height(24.dp))

        Text("HEARD NEARBY", style = MaterialTheme.typography.titleMedium, color = GoldPale)
        Spacer(Modifier.height(8.dp))
        if (peers.isEmpty()) {
            Text(
                "Nothing heard. The air is quiet.",
                style = MaterialTheme.typography.bodyLarge,
                color = VioletPale,
            )
        } else {
            for (peer in peers) {
                HeardRow(peer)
                Spacer(Modifier.height(8.dp))
            }
        }
        Spacer(Modifier.height(24.dp))
        Text(
            "The beacon listens while Macksie is open and sleeps when it closes. " +
                "It never calls out in the background.",
            style = MaterialTheme.typography.bodySmall,
            color = VioletPale,
        )
    }
}

@Composable
private fun HeardRow(peer: HeardPeer) {
    TabletPanel(modifier = Modifier.fillMaxWidth()) {
        Text(
            peer.identity,
            style = MaterialTheme.typography.titleMedium,
            color = GoldPale,
        )
        Spacer(Modifier.height(4.dp))
        Text(
            heardWhen(peer.lastSeenMillis, System.currentTimeMillis()),
            style = MaterialTheme.typography.bodySmall,
            color = VioletPale,
        )
    }
}

/** Plain words for when a voice was last heard. */
private fun heardWhen(lastSeenMillis: Long, nowMillis: Long): String {
    val seconds = ((nowMillis - lastSeenMillis) / 1000).coerceAtLeast(0)
    return when {
        seconds < 20 -> "heard just now"
        seconds < 90 -> "heard a moment ago"
        seconds < 3600 -> "heard ${seconds / 60} minutes ago"
        else -> "heard long ago"
    }
}
