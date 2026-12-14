package com.macksie.app.ui.troll

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.KeyboardOptions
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
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import com.macksie.app.troll.LocalTroll
import com.macksie.app.ui.theme.GardenPrimaryButton
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.MacksieTextButton
import com.macksie.app.ui.theme.MacksieTextField
import com.macksie.app.ui.theme.TabletPanel
import com.macksie.app.ui.theme.TextPrimary
import com.macksie.app.ui.theme.VioletPale
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * Keep the troll: a name and a password, nothing else is asked.
 * One screen, no scrolling, on a 360x640dp phone. Everything the
 * troll made stays: it is filed under the device key, and this only
 * adds the name (see [LocalTroll]).
 */
@Composable
fun KeepScreen(
    troll: LocalTroll,
    onKept: (LocalTroll.Standing) -> Unit,
    onBack: () -> Unit,
) {
    var name by remember { mutableStateOf("") }
    var password by remember { mutableStateOf("") }
    var error by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()

    Box(
        modifier = Modifier.fillMaxSize().padding(horizontal = 16.dp),
        contentAlignment = Alignment.Center,
    ) {
        TabletPanel(modifier = Modifier.fillMaxWidth()) {
            Text("Keep your account", style = MaterialTheme.typography.titleLarge, color = GoldPale)
            Spacer(Modifier.height(4.dp))
            Text(
                "You are a troll here: free, private, no sign-in. Pick a name and a password. Everything you made stays.",
                style = MaterialTheme.typography.bodyMedium,
                color = TextPrimary,
            )
            Spacer(Modifier.height(12.dp))
            MacksieTextField(
                value = name,
                onValueChange = { name = it },
                label = "Name",
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
            )
            Spacer(Modifier.height(8.dp))
            MacksieTextField(
                value = password,
                onValueChange = { password = it },
                label = "Password (12 or more characters)",
                singleLine = true,
                visualTransformation = PasswordVisualTransformation(),
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password),
                modifier = Modifier.fillMaxWidth(),
            )
            error?.let {
                Spacer(Modifier.height(4.dp))
                Text(it, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.error)
            }
            Spacer(Modifier.height(12.dp))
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
                            val result = withContext(Dispatchers.Default) { troll.keep(name, password) }
                            busy = false
                            when (result) {
                                is LocalTroll.KeepResult.Kept -> onKept(result.standing)
                                is LocalTroll.KeepResult.Refused -> error = result.message
                            }
                        }
                    },
                    enabled = !busy,
                    modifier = Modifier.weight(1f),
                ) { Text("Keep") }
                MacksieTextButton(onClick = onBack, enabled = !busy) {
                    Text("Not now", color = VioletPale)
                }
            }
        }
    }
}
