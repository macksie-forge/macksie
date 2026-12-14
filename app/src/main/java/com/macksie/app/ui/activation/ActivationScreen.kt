package com.macksie.app.ui.activation
import com.macksie.app.ui.theme.MacksieTextField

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
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import com.macksie.app.MacksieApp
import com.macksie.app.ui.theme.GardenPrimaryButton
import com.macksie.app.ui.theme.MacksieTextButton
import com.macksie.app.ui.theme.GoldBright
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.TabletPanel
import com.macksie.app.ui.theme.TextPrimary
import com.macksie.app.ui.theme.VioletPale

/**
 * The activation door. Kingdom voice: one-word labels, numbers where they
 * belong, plain and kind errors. Mystery in the art, clarity in the failure.
 * The door itself is a sheet of glass on the field, its three steps marked
 * I · II · III above the threshold — the same numerals the antechamber uses.
 */
@Composable
fun ActivationScreen(openedTicket: com.macksie.app.auth.ActivationTicket? = null) {
    val app = LocalContext.current.applicationContext as MacksieApp
    val vm: ActivationViewModel = viewModel(
        factory = viewModelFactory {
            initializer { ActivationViewModel(app.authRepository, openedTicket) }
        }
    )
    val state by vm.state.collectAsState()

    // THE FIT LAW (Galaxy S6 find): this door stands on one 360x640dp
    // screen with NO scrolling, on every step. Nothing here scrolls;
    // the budget (a 568dp usable height, the panel never over ~400dp)
    // is pinned by DoorFitTest. One title, one plain sentence, the
    // fields the step needs, one button.
    Box(
        modifier = Modifier
            .fillMaxSize()
            .padding(horizontal = 16.dp),
        contentAlignment = Alignment.Center,
    ) {
        TabletPanel(modifier = Modifier.fillMaxWidth()) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    when (state.step) {
                        ActivationViewModel.Step.SECRET -> "Activate this device"
                        ActivationViewModel.Step.PASSWORD -> "Choose your password"
                        ActivationViewModel.Step.EMAIL -> "Add a backup email"
                        ActivationViewModel.Step.DONE -> "You are in"
                    },
                    style = MaterialTheme.typography.titleLarge,
                    color = GoldPale,
                    modifier = Modifier.weight(1f),
                )
                StepMarks(step = state.step)
            }
            Spacer(Modifier.height(4.dp))
            Text(
                when (state.step) {
                    ActivationViewModel.Step.SECRET ->
                        "Type your name and the code you were given. Have a pass file? Open it and skip this."
                    ActivationViewModel.Step.PASSWORD ->
                        "Pick a password of twelve characters or more, and type it twice."
                    ActivationViewModel.Step.EMAIL ->
                        "An email we can use to help you back in if you are ever locked out."
                    ActivationViewModel.Step.DONE ->
                        "This device is activated and signed in as you."
                },
                style = MaterialTheme.typography.bodyMedium,
                color = TextPrimary,
            )
            Spacer(Modifier.height(12.dp))

            when (state.step) {
                ActivationViewModel.Step.SECRET -> SecretStep(
                    busy = state.busy,
                    claim = state.claim,
                    onClaimChange = vm::setClaim,
                    onSubmit = vm::submitSecret,
                )
                ActivationViewModel.Step.PASSWORD -> PasswordStep(
                    busy = state.busy,
                    onSubmit = vm::submitPassword,
                )
                ActivationViewModel.Step.EMAIL -> EmailStep(
                    busy = state.busy,
                    onSubmit = vm::submitEmail,
                )
                ActivationViewModel.Step.DONE -> Text(
                    "Your butterfly is ready.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = TextPrimary,
                )
            }

            state.error?.let {
                Spacer(Modifier.height(8.dp))
                Text(it, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.error)
            }
        }
    }
}

/** Three small marks, lit as each step of the door is passed. */
@Composable
private fun StepMarks(step: ActivationViewModel.Step) {
    val current = when (step) {
        ActivationViewModel.Step.SECRET -> 0
        ActivationViewModel.Step.PASSWORD -> 1
        ActivationViewModel.Step.EMAIL -> 2
        ActivationViewModel.Step.DONE -> 3
    }
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        listOf("I", "II", "III").forEachIndexed { index, numeral ->
            Text(
                numeral,
                style = MaterialTheme.typography.labelMedium,
                color = when {
                    index < current -> GoldBright
                    index == current -> GoldPale
                    else -> VioletPale.copy(alpha = 0.4f)
                },
            )
        }
    }
}

@Composable
private fun SecretStep(
    busy: Boolean,
    claim: String,
    onClaimChange: (String) -> Unit,
    onSubmit: (String, String) -> Unit,
) {
    var name by remember { mutableStateOf("") }
    var word by remember { mutableStateOf("") }
    // The Granted Bridge's sealed note is optional and rare: it
    // stays one quiet link until the person has one (or asks).
    var noteOpen by remember { mutableStateOf(claim.isNotBlank()) }
    Column {
        MacksieTextField(
            value = name,
            onValueChange = { name = it },
            label = "Your name",
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(8.dp))
        MacksieTextField(
            value = word,
            onValueChange = { word = it },
            label = "Code",
            singleLine = true,
            visualTransformation = PasswordVisualTransformation(),
            modifier = Modifier.fillMaxWidth(),
        )
        if (noteOpen) {
            Spacer(Modifier.height(8.dp))
            MacksieTextField(
                value = claim,
                onValueChange = onClaimChange,
                label = "Sealed note",
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
            )
        }
        Spacer(Modifier.height(12.dp))
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            GardenPrimaryButton(
                onClick = { onSubmit(name, word) },
                enabled = !busy,
                modifier = Modifier.weight(1f),
            ) { Text("Continue") }
            if (!noteOpen) {
                MacksieTextButton(onClick = { noteOpen = true }) {
                    Text("Sealed note", color = VioletPale)
                }
            }
        }
    }
}

@Composable
private fun PasswordStep(busy: Boolean, onSubmit: (String, String) -> Unit) {
    var secret by remember { mutableStateOf("") }
    var again by remember { mutableStateOf("") }
    Column {
        MacksieTextField(
            value = secret,
            onValueChange = { secret = it },
            label = "Password",
            singleLine = true,
            visualTransformation = PasswordVisualTransformation(),
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password),
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(8.dp))
        MacksieTextField(
            value = again,
            onValueChange = { again = it },
            label = "Type it again",
            singleLine = true,
            visualTransformation = PasswordVisualTransformation(),
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password),
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(12.dp))
        GardenPrimaryButton(
            onClick = { onSubmit(secret, again) },
            enabled = !busy,
            modifier = Modifier.fillMaxWidth(),
        ) { Text("Save password") }
    }
}

@Composable
private fun EmailStep(busy: Boolean, onSubmit: (String) -> Unit) {
    var email by remember { mutableStateOf("") }
    Column {
        MacksieTextField(
            value = email,
            onValueChange = { email = it },
            label = "Backup email",
            singleLine = true,
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Email),
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(12.dp))
        GardenPrimaryButton(
            onClick = { onSubmit(email) },
            enabled = !busy,
            modifier = Modifier.fillMaxWidth(),
        ) { Text("Finish") }
    }
}
