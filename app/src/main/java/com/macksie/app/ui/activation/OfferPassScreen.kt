package com.macksie.app.ui.activation

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.macksie.app.auth.ActivationTicket
import com.macksie.app.auth.AuthRepository
import com.macksie.app.auth.Pass
import com.macksie.app.ui.theme.GardenPrimaryButton
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.MacksieTextButton
import com.macksie.app.ui.theme.TabletPanel
import com.macksie.app.ui.theme.TextPrimary
import com.macksie.app.ui.theme.VioletPale
import kotlinx.coroutines.launch

/**
 * "Open a pass for bramble?" — one screen. Opening spends the pass
 * (the Core burns it and issues a 15-minute ticket), so it asks
 * first; the next screens choose a password and a backup email, the
 * same as the desktop. What the troll made stays with the troll on
 * this phone and does not move to the account: said in plain words.
 */
@Composable
fun OfferPassScreen(
    pass: Pass,
    auth: AuthRepository,
    onOpened: (ActivationTicket) -> Unit,
    onCancel: () -> Unit,
) {
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()

    Box(
        modifier = Modifier.fillMaxSize().padding(horizontal = 16.dp),
        contentAlignment = Alignment.Center,
    ) {
        TabletPanel(modifier = Modifier.fillMaxWidth()) {
            Text(
                "Open a pass for ${pass.seat}?",
                style = MaterialTheme.typography.titleLarge,
                color = GoldPale,
            )
            Spacer(Modifier.height(8.dp))
            Text(
                "Next you choose a password and a backup email. A pass works once.",
                style = MaterialTheme.typography.bodyMedium,
                color = TextPrimary,
            )
            Spacer(Modifier.height(8.dp))
            Text(
                "What you made as a troll stays with the troll on this phone. It does not move to this account.",
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
            error?.let {
                Spacer(Modifier.height(8.dp))
                Text(it, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.error)
            }
            Spacer(Modifier.height(16.dp))
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                GardenPrimaryButton(
                    onClick = {
                        busy = true
                        error = null
                        scope.launch {
                            when (val result = auth.activate(pass.seat, pass.secret)) {
                                is AuthRepository.ActivateResult.Accepted -> onOpened(result.ticket)
                                is AuthRepository.ActivateResult.Rejected -> {
                                    busy = false
                                    error = result.message
                                }
                            }
                        }
                    },
                    enabled = !busy,
                    modifier = Modifier.weight(1f),
                ) { Text("Open") }
                MacksieTextButton(onClick = onCancel, enabled = !busy) {
                    Text("Cancel", color = VioletPale)
                }
            }
        }
    }
}
