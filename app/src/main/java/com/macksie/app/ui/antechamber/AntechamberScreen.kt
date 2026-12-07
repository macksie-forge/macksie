package com.macksie.app.ui.antechamber
import com.macksie.app.ui.theme.MacksieTextField
import com.macksie.app.ui.theme.MacksieButton

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import com.macksie.app.MacksieApp
import com.macksie.app.auth.Tongue
import com.macksie.app.seeds.Gift
import com.macksie.app.ui.theme.GoldBright
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.TabletPanel
import com.macksie.app.ui.theme.VioletPale
import kotlinx.coroutines.delay

/**
 * The antechamber screen. Spare on purpose. It opens with the
 * ritual's first question — "How do you speak?" — the seven tongues
 * on glass, one tap to answer; only then the seeds: a numeral, a
 * gift declared, one question, one answer field. Three marks at the
 * top fill as the answers land. When the third is given: one line —
 * "The door opens." — and the root passes the member to the
 * butterfly. Everything here is read from a sheet of glass on the
 * field, like everything else in the app.
 */
@Composable
fun AntechamberScreen(onEntered: () -> Unit) {
    val app = LocalContext.current.applicationContext as MacksieApp
    val vm: AntechamberViewModel = viewModel(
        key = "antechamber",
        factory = viewModelFactory {
            initializer { AntechamberViewModel(app.seedsRepository, app.authRepository) }
        },
    )
    val state by vm.state.collectAsState()

    LaunchedEffect(state.entered) {
        if (state.entered) {
            delay(1200)
            onEntered()
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 24.dp, vertical = 48.dp),
    ) {
        Text("The antechamber", style = MaterialTheme.typography.headlineMedium, color = GoldPale)
        Spacer(Modifier.height(8.dp))
        Text(
            "Answer these three questions to finish joining. Your answers become your first boards. For now, write your answers in words.",
            style = MaterialTheme.typography.bodyLarge,
            color = VioletPale,
        )
        Spacer(Modifier.height(28.dp))

        if (state.tongueStepDone) {
            state.tongue?.let { tongue ->
                Text(
                    "Tongue · ${tongue.ownName}",
                    style = MaterialTheme.typography.titleMedium,
                    color = GoldPale,
                )
                Spacer(Modifier.height(24.dp))
            }
            GiftMarks(answered = state.waiting.count { it.answer != null }, total = state.waiting.size)
            Spacer(Modifier.height(32.dp))
        }

        when {
            state.loading -> Text("…", color = VioletPale)
            state.entered -> Column {
                Text(
                    "The door opens.",
                    style = MaterialTheme.typography.headlineSmall,
                    color = GoldBright,
                )
                state.placement?.let { placement ->
                    Spacer(Modifier.height(12.dp))
                    Text(
                        placement.sentence,
                        style = MaterialTheme.typography.bodyLarge,
                        color = GoldPale,
                    )
                }
            }
            else -> {
                val seed = state.waiting.getOrNull(state.index)
                if (seed == null) {
                    Text("No seeds wait. The door stands open.", color = VioletPale)
                } else {
                    TabletPanel(modifier = Modifier.fillMaxWidth()) {
                        SeedStep(
                            numeral = seed.gift.numeral,
                            giftLabel = seed.gift.label,
                            tongueWord = seed.gift.tongueWord,
                            declaration = seed.declaration,
                            question = seed.question,
                            busy = state.busy,
                            onAnswer = vm::answerCurrent,
                        )
                    }
                }
            }
        }

        state.error?.let {
            Spacer(Modifier.height(16.dp))
            Text(it, color = MaterialTheme.colorScheme.error)
        }
    }
}

/**
 * The first question. Seven tongues, each under its own name for
 * itself; Selwa stands last, marked as what it is. One tap answers,
 * and the seeds follow.
 */
@Composable
private fun TongueStep(busy: Boolean, onChoose: (Tongue) -> Unit) {
    Column {
        Text(
            "How do you speak?",
            style = MaterialTheme.typography.titleMedium,
            color = GoldBright,
        )
        Spacer(Modifier.height(8.dp))
        Tongue.entries.forEach { tongue ->
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clickable(enabled = !busy) { onChoose(tongue) }
                    .padding(vertical = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    tongue.ownName,
                    style = MaterialTheme.typography.titleLarge,
                )
                if (tongue.invented) {
                    Spacer(Modifier.width(12.dp))
                    Text(
                        "the invented one",
                        style = MaterialTheme.typography.bodySmall,
                        color = VioletPale,
                    )
                }
            }
        }
    }
}

/** Three marks — I · II · III — gold as each answer lands. */
@Composable
private fun GiftMarks(answered: Int, total: Int) {
    Row(horizontalArrangement = Arrangement.spacedBy(24.dp)) {
        Gift.entries.take(if (total > 0) total else 3).forEachIndexed { index, gift ->
            Text(
                gift.numeral,
                style = MaterialTheme.typography.titleLarge,
                color = if (index < answered) GoldBright else VioletPale.copy(alpha = 0.4f),
            )
        }
    }
}

@Composable
private fun SeedStep(
    numeral: String,
    giftLabel: String,
    tongueWord: String,
    declaration: String,
    question: String,
    busy: Boolean,
    onAnswer: (String) -> Unit,
) {
    var answer by remember(numeral) { mutableStateOf("") }
    Column {
        Text(
            "$numeral · $giftLabel · $tongueWord",
            style = MaterialTheme.typography.titleMedium,
            color = GoldBright,
        )
        Spacer(Modifier.height(16.dp))
        Text(declaration, style = MaterialTheme.typography.bodyLarge)
        Spacer(Modifier.height(16.dp))
        Text(
            question,
            style = MaterialTheme.typography.titleMedium,
        )
        Spacer(Modifier.height(24.dp))
        MacksieTextField(singleLine = false,
            value = answer,
            onValueChange = { answer = it },
            label = "Answer",
            minLines = 3,
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(8.dp))
        // STUB: voice and image answers are in the data model already;
        // capture arrives with the Talk build. No dead buttons — a
        // plain line says so.
        Text(
            "Voice and picture answers are coming later. For now, write your answer.",
            style = MaterialTheme.typography.bodySmall,
            color = VioletPale,
        )
        Spacer(Modifier.height(16.dp))
        MacksieButton(
            onClick = { onAnswer(answer) },
            enabled = !busy,
            modifier = Modifier.fillMaxWidth(),
        ) {
            Text("Save this answer")
        }
    }
}
