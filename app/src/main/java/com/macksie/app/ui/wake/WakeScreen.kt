package com.macksie.app.ui.wake
import com.macksie.app.ui.theme.MacksieButton
import com.macksie.app.ui.theme.MacksieTextButton
import com.macksie.app.ui.theme.MacksieSecondaryButton

import android.Manifest
import android.content.pm.PackageManager
import android.os.Build
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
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
import androidx.core.content.ContextCompat
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import com.macksie.app.MacksieApp
import com.macksie.app.wake.WakeEar
import com.macksie.app.wake.WakeRuntime
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.Starlight
import com.macksie.app.ui.theme.TabletPanel
import com.macksie.app.ui.theme.VioletPale
import kotlinx.coroutines.delay

class WakeViewModel(private val runtime: WakeRuntime) : ViewModel() {
    val enabled = runtime.enabled
    val ear = runtime.ear
    val lastWakeAtMillis = runtime.lastWakeAtMillis

    fun setEnabled(on: Boolean) = runtime.setEnabled(on)
}

/**
 * The wake: Talk's ear. While Talk is closed, nothing arrives —
 * the phone only learns of a word when it next looks. The wake
 * closes that gap without FCM: the house Core knocks on a
 * self-hosted ntfy, this phone holds the subscription itself in
 * a foreground service, and a knock raises "A word waits." and
 * sends Talk to fetch the words from home.
 *
 * The knock carries nothing — no words, no names — and the
 * panel says the rest plainly, including the limit no wake can
 * honestly promise past.
 */
@Composable
fun WakeScreen(onBack: () -> Unit) {
    val context = LocalContext.current
    val app = context.applicationContext as MacksieApp
    val vm: WakeViewModel = viewModel(
        factory = viewModelFactory {
            initializer { WakeViewModel(app.wakeRuntime) }
        },
    )
    val enabled by vm.enabled.collectAsState()
    val ear by vm.ear.collectAsState()
    val lastWakeAt by vm.lastWakeAtMillis.collectAsState()

    // Whether this house publishes wakes at all, read once from
    // the member's own /me: a null base with a secret undrawn is
    // a house with no wake, and the panel should say so rather
    // than let the ear reach forever in silence about why.
    var houseWakes by remember { mutableStateOf<Boolean?>(null) }
    LaunchedEffect(Unit) {
        houseWakes = runCatching { app.authRepository.wakeStanding() }
            .getOrNull()
            ?.let { standing -> standing.secret != null }
    }

    // A slow heartbeat so "last knock" ages honestly while watched.
    var tick by remember { mutableStateOf(0) }
    LaunchedEffect(Unit) {
        while (true) {
            delay(15_000)
            tick++
        }
    }
    @Suppress("UNUSED_EXPRESSION") tick

    // Notifications are asked for in context, at the moment the
    // member opens the ear — never at first launch.
    var notificationsGranted by remember {
        mutableStateOf(
            Build.VERSION.SDK_INT < 33 ||
                ContextCompat.checkSelfPermission(
                    context,
                    Manifest.permission.POST_NOTIFICATIONS,
                ) == PackageManager.PERMISSION_GRANTED,
        )
    }
    val permissionLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.RequestPermission(),
    ) { granted ->
        notificationsGranted = granted
        vm.setEnabled(true)
    }
    fun openTheEar() {
        if (Build.VERSION.SDK_INT >= 33 && !notificationsGranted) {
            permissionLauncher.launch(Manifest.permission.POST_NOTIFICATIONS)
        } else {
            vm.setEnabled(true)
        }
    }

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
        Text("THE WAKE", style = MaterialTheme.typography.titleLarge, color = GoldPale)
        Spacer(Modifier.height(8.dp))
        Text(
            "Words land at home whether or not Talk is open. The wake is how " +
                "they knock: the house calls out on a small bell-server of our " +
                "own — no Google in it — and this phone, if its ear is open, " +
                "hears the knock and goes to fetch the words itself. The knock " +
                "carries nothing: no words, no names, only that a word waits.",
            style = MaterialTheme.typography.bodyMedium,
            color = Starlight,
        )
        Spacer(Modifier.height(24.dp))

        TabletPanel(modifier = Modifier.fillMaxWidth()) {
            if (enabled) {
                Text(
                    when (ear) {
                        WakeEar.LISTENING -> "The ear is open."
                        WakeEar.OPENING -> "The ear is opening…"
                        WakeEar.REACHING -> "The ear is reaching."
                        WakeEar.CLOSED -> "The ear is open."
                    },
                    style = MaterialTheme.typography.titleMedium,
                    color = GoldPale,
                )
                Spacer(Modifier.height(4.dp))
                Text(
                    when (ear) {
                        WakeEar.LISTENING ->
                            "A word that lands will knock, and Talk will fetch it."
                        WakeEar.OPENING ->
                            "Raising the listener…"
                        WakeEar.REACHING ->
                            "The wake house is not answering. The ear keeps " +
                                "reaching, quietly, and the words wait at home " +
                                "either way."
                        WakeEar.CLOSED ->
                            "A word that lands will knock, and Talk will fetch it."
                    },
                    style = MaterialTheme.typography.bodyMedium,
                    color = Starlight,
                )
                if (lastWakeAt > 0) {
                    Spacer(Modifier.height(4.dp))
                    Text(
                        "Last knock: ${ageWords(lastWakeAt)}.",
                        style = MaterialTheme.typography.bodyMedium,
                        color = Starlight,
                    )
                }
                Spacer(Modifier.height(16.dp))
                MacksieSecondaryButton(
                    onClick = { vm.setEnabled(false) },
                    modifier = Modifier.fillMaxWidth(),
                ) { Text("CLOSE THE EAR") }
            } else {
                Text(
                    "The ear is closed.",
                    style = MaterialTheme.typography.titleMedium,
                    color = GoldPale,
                )
                Spacer(Modifier.height(4.dp))
                Text(
                    "Words still land at home — you will find them when you " +
                        "next open Talk. Nothing knocks.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = Starlight,
                )
                Spacer(Modifier.height(16.dp))
                MacksieButton(
                    onClick = { openTheEar() },
                    modifier = Modifier.fillMaxWidth(),
                ) { Text("OPEN THE EAR") }
                if (houseWakes == false) {
                    Spacer(Modifier.height(8.dp))
                    Text(
                        "This house has drawn no wake for you yet — the ear " +
                            "will reach, and find its bell when there is one.",
                        style = MaterialTheme.typography.bodySmall,
                        color = VioletPale,
                    )
                }
            }
        }
        Spacer(Modifier.height(24.dp))
        Text(
            "Honesty, carved plainly: the ear listens only while it is open, " +
                "and only while the phone lets the listener live. Some phone " +
                "makers put background listeners to sleep without asking; if " +
                "yours does, words wait quietly at home until you next open " +
                "the house. No wake can promise more than that — FCM exists " +
                "because Google's own listener is never put to sleep — and " +
                "this one does not pretend otherwise.",
            style = MaterialTheme.typography.bodySmall,
            color = VioletPale,
        )
    }
}

/** Plain age words, in the beacon panel's spirit. */
private fun ageWords(atMillis: Long): String {
    val seconds = (System.currentTimeMillis() - atMillis) / 1000
    return when {
        seconds < 45 -> "a moment ago"
        seconds < 90 -> "a minute ago"
        seconds < 3_600 -> "${seconds / 60} minutes ago"
        seconds < 5_400 -> "an hour ago"
        seconds < 86_400 -> "${seconds / 3_600} hours ago"
        else -> "${seconds / 86_400} days ago"
    }
}
