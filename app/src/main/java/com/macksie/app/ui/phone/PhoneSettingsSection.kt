package com.macksie.app.ui.phone
import com.macksie.app.ui.theme.MacksieButton

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.ui.unit.dp
import com.macksie.app.phone.PhoneRepository
import com.macksie.app.phone.PhoneResult
import com.macksie.app.phone.PhoneState
import com.macksie.app.ui.theme.MacksieSecondaryButton
import com.macksie.app.ui.theme.MacksieTextField
import com.macksie.app.ui.theme.TextPrimary
import com.macksie.app.ui.theme.TextSecondary
import kotlinx.coroutines.launch

/** The Phone section's words (run #14): every field labelled
 *  in plain words, every state honest. */
object PhoneWords {
    const val TITLE = "Phone"
    const val INTRO =
        "Your phone number, if you want one on your account. " +
            "Adding it sends you a text with a code; type the code here to confirm the number is yours."
    const val NOT_SWITCHED_ON =
        "Phone numbers are not switched on yet. When they are, you will be able to add yours here."
    const val NUMBER_LABEL = "Phone number"
    const val NUMBER_HINT = "Type your phone number, with the country code first (for example +1)."
    const val ADD = "Add this number"
    const val CHANGE = "Change to this number"
    const val CODE_LABEL = "Confirmation code"
    const val CODE_HINT = "Type the code from the text message."
    const val CONFIRM = "Confirm the code"
    const val REMOVE = "Remove my phone number"
    const val REMOVED = "Your phone number has been removed."
    const val LOAD_FAILED = "Your phone settings could not be read just now."
    const val TRY_AGAIN = "Try again"
    const val EMPTY_NUMBER = "Type your phone number first."
    const val EMPTY_CODE = "Type the code from the text message first."
}

/**
 * The Phone section of Settings (run #14): shows the member's
 * own phone state from the Core's phone roads — none, waiting
 * for its code, or confirmed, with the last four digits — and
 * carries the add/change, code-confirm and remove actions.
 * While the road says no live provider stands behind it, the
 * section says phone numbers are not switched on yet (the
 * road's answer drives that, never a hardcoded pretence).
 * A refusal from the road — a troll account's, say — is
 * shown in the road's own words; the section never hides.
 */
@Composable
fun PhoneSettingsSection(repository: PhoneRepository, modifier: Modifier = Modifier) {
    val scope = rememberCoroutineScope()
    var attempt by remember { mutableStateOf(0) }
    var state by remember { mutableStateOf<PhoneState?>(null) }
    var loadFailed by remember { mutableStateOf<String?>(null) }
    var notice by remember { mutableStateOf<String?>(null) }
    var number by remember { mutableStateOf("") }
    var code by remember { mutableStateOf("") }
    var numberError by remember { mutableStateOf<String?>(null) }
    var codeError by remember { mutableStateOf<String?>(null) }

    LaunchedEffect(attempt) {
        loadFailed = null
        runCatching { repository.phoneState() }.fold(
            onSuccess = { state = it },
            onFailure = { loadFailed = it.message ?: PhoneWords.LOAD_FAILED },
        )
    }

    fun act(doneNotice: String? = null, call: suspend () -> PhoneResult) {
        scope.launch {
            when (val result = call()) {
                is PhoneResult.Done -> {
                    state = result.state
                    notice = doneNotice
                    code = ""
                }
                is PhoneResult.Refused -> notice = result.words
            }
        }
    }

    Column(modifier = modifier.fillMaxWidth()) {
        Text(PhoneWords.TITLE, style = MaterialTheme.typography.titleMedium, color = TextPrimary)
        Spacer(Modifier.height(4.dp))
        Text(PhoneWords.INTRO, style = MaterialTheme.typography.bodyMedium, color = TextSecondary)
        Spacer(Modifier.height(8.dp))

        val current = state
        when {
            loadFailed != null -> {
                // The road refused the read itself (a troll
                // account meets this): its words stand whole.
                Text(loadFailed!!, style = MaterialTheme.typography.bodyMedium, color = TextPrimary)
                Spacer(Modifier.height(8.dp))
                MacksieSecondaryButton(onClick = { attempt++ }) { Text(PhoneWords.TRY_AGAIN) }
            }
            current == null -> Text(
                "Reading your phone settings…",
                style = MaterialTheme.typography.bodyMedium,
                color = TextSecondary,
            )
            !current.providerLive -> {
                Text(PhoneWords.NOT_SWITCHED_ON, style = MaterialTheme.typography.bodyMedium, color = TextPrimary)
            }
            else -> {
                Text(current.plainWords(), style = MaterialTheme.typography.bodyMedium, color = TextPrimary)
                Spacer(Modifier.height(12.dp))
                MacksieTextField(
                    value = number,
                    onValueChange = { number = it; numberError = null },
                    label = PhoneWords.NUMBER_LABEL,
                    supportingText = PhoneWords.NUMBER_HINT,
                    errorText = numberError,
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Phone),
                )
                Spacer(Modifier.height(8.dp))
                MacksieButton(onClick = {
                    if (number.isBlank()) {
                        numberError = PhoneWords.EMPTY_NUMBER
                    } else {
                        act { repository.addPhone(number) }
                    }
                }) { Text(if (current.isVerified) PhoneWords.CHANGE else PhoneWords.ADD) }
                if (current.isPending) {
                    Spacer(Modifier.height(16.dp))
                    MacksieTextField(
                        value = code,
                        onValueChange = { code = it; codeError = null },
                        label = PhoneWords.CODE_LABEL,
                        supportingText = PhoneWords.CODE_HINT,
                        errorText = codeError,
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                    )
                    Spacer(Modifier.height(8.dp))
                    MacksieButton(onClick = {
                        if (code.isBlank()) {
                            codeError = PhoneWords.EMPTY_CODE
                        } else {
                            act { repository.verifyPhone(code) }
                        }
                    }) { Text(PhoneWords.CONFIRM) }
                }
                if (current.isVerified || current.isPending) {
                    Spacer(Modifier.height(8.dp))
                    MacksieSecondaryButton(onClick = {
                        act(doneNotice = PhoneWords.REMOVED) { repository.removePhone() }
                    }) { Text(PhoneWords.REMOVE) }
                }
            }
        }
        notice?.let {
            Spacer(Modifier.height(8.dp))
            Text(it, style = MaterialTheme.typography.bodyMedium, color = TextPrimary)
        }
    }
}
