package com.macksie.app.ui.invite
import com.macksie.app.ui.theme.MacksieTextField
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
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.unit.dp
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import com.macksie.app.MacksieApp
import com.macksie.app.auth.AuthRepository
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.Starlight
import com.macksie.app.ui.theme.TabletPanel
import com.macksie.app.ui.theme.VioletPale
import kotlinx.coroutines.launch

class InviteViewModel(private val auth: AuthRepository) : ViewModel() {

    /** The member's giving, as the Core counts it (null while unread). */
    var standing by mutableStateOf<AuthRepository.InviteStanding?>(null)
        private set

    /** The count could not be read — the door may be asleep. */
    var countUnread by mutableStateOf(false)
        private set

    var busy by mutableStateOf(false)
        private set

    /** The invite just given; its code is shown once, here, then never. */
    var given by mutableStateOf<AuthRepository.InviteResult.Given?>(null)
        private set

    /** The Core's refusal, spoken where the invite was attempted. */
    var refusal by mutableStateOf<String?>(null)
        private set

    fun load() {
        if (standing != null || busy) return
        busy = true
        viewModelScope.launch {
            runCatching { auth.inviteStanding() }
                .onSuccess {
                    standing = it
                    countUnread = false
                }
                .onFailure { countUnread = true }
            busy = false
        }
    }

    fun invite(name: String) {
        if (busy) return
        busy = true
        refusal = null
        viewModelScope.launch {
            val result = runCatching { auth.invite(name) }.getOrElse { error ->
                AuthRepository.InviteResult.Rejected(
                    error.message ?: "The invite was not given."
                )
            }
            when (result) {
                is AuthRepository.InviteResult.Given -> {
                    given = result
                    // The giving has moved; read the count fresh.
                    runCatching { auth.inviteStanding() }.getOrNull()?.let { standing = it }
                }
                is AuthRepository.InviteResult.Rejected -> refusal = result.message
            }
            busy = false
        }
    }

    /** Leave the given code behind — it is not shown again. */
    fun done() {
        given = null
        refusal = null
    }
}

/**
 * The invite: how the tree grows. A member holds three invites
 * and gives them by name from here; a founding member's invites
 * have no number. The count is spoken
 * plainly before anything is attempted; the Core enforces the
 * rest. When an invite is given, its single-use code is shown
 * once, large, to be carried by hand to the named person — the
 * phone keeps no copy, because the phone's records are not where
 * codes live.
 */
@Composable
fun InviteScreen(onBack: () -> Unit) {
    val app = LocalContext.current.applicationContext as MacksieApp
    val vm: InviteViewModel = viewModel(
        factory = viewModelFactory {
            initializer { InviteViewModel(app.authRepository) }
        },
    )
    LaunchedEffect(Unit) { vm.load() }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(horizontal = 24.dp, vertical = 16.dp),
    ) {
        Row(modifier = Modifier.fillMaxWidth()) {
            MacksieTextButton(onClick = onBack) {
                Text("The Butterfly", color = VioletPale)
            }
        }
        Spacer(Modifier.height(8.dp))
        Text("INVITE", style = MaterialTheme.typography.titleLarge, color = GoldPale)
        Spacer(Modifier.height(8.dp))

        val standing = vm.standing
        when {
            standing != null -> Text(
                when (standing.left) {
                    null -> "Your invites have no number."
                    0 -> "Your invites are given."
                    1 -> "One invite remains."
                    2 -> "Two invites remain."
                    else -> "Three invites remain."
                },
                style = MaterialTheme.typography.bodyLarge,
                color = Starlight,
            )
            vm.countUnread -> {
                Text(
                    "Your invites could not be counted. Macksie could not be reached just now.",
                    style = MaterialTheme.typography.bodyLarge,
                    color = VioletPale,
                )
                Spacer(Modifier.height(8.dp))
                MacksieSecondaryButton(onClick = { vm.load() }) { Text("Count again") }
            }
            else -> Text(
                "Your invites are being counted…",
                style = MaterialTheme.typography.bodyLarge,
                color = VioletPale,
            )
        }
        Spacer(Modifier.height(24.dp))

        val given = vm.given
        if (given != null) {
            GivenPanel(given = given, onDone = { vm.done() })
        } else if (standing != null && standing.left != 0) {
            InviteForm(vm = vm)
        }
    }
}

@Composable
private fun InviteForm(vm: InviteViewModel) {
    var name by remember { mutableStateOf("") }
    Column(modifier = Modifier.fillMaxWidth()) {
        MacksieTextField(
            value = name,
            onValueChange = { name = it },
            label = "A name",
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
        val refusal = vm.refusal
        if (refusal != null) {
            Spacer(Modifier.height(8.dp))
            Text(
                refusal,
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.error,
            )
        }
        Spacer(Modifier.height(16.dp))
        MacksieButton(
            onClick = { vm.invite(name) },
            enabled = name.isNotBlank() && !vm.busy,
            modifier = Modifier.fillMaxWidth(),
        ) { Text("INVITE") }
        Spacer(Modifier.height(8.dp))
        Text(
            "Choose well: an invite opens a door for someone else.",
            style = MaterialTheme.typography.bodySmall,
            color = VioletPale,
        )
    }
}

/** The code, shown once: large, copyable, and then gone. */
@Composable
private fun GivenPanel(given: AuthRepository.InviteResult.Given, onDone: () -> Unit) {
    val clipboard = LocalClipboardManager.current
    var copied by remember { mutableStateOf(false) }
    TabletPanel(modifier = Modifier.fillMaxWidth()) {
        Text(
            "Given to ${given.invitee}.",
            style = MaterialTheme.typography.titleMedium,
            color = GoldPale,
        )
        Spacer(Modifier.height(12.dp))
        SelectionContainer {
            Text(
                given.code,
                style = MaterialTheme.typography.headlineSmall,
                color = Starlight,
            )
        }
        Spacer(Modifier.height(12.dp))
        MacksieSecondaryButton(
            onClick = {
                clipboard.setText(AnnotatedString(given.code))
                copied = true
            },
        ) { Text(if (copied) "Copied" else "Copy") }
        Spacer(Modifier.height(12.dp))
        Text(
            "Give this code to ${given.invitee} yourself. It opens their door, " +
                "once — and it will not be shown again.",
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        Spacer(Modifier.height(16.dp))
        MacksieButton(onClick = onDone, modifier = Modifier.fillMaxWidth()) { Text("Done") }
    }
}
