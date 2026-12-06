package com.macksie.app.ui.fair
import com.macksie.app.ui.theme.MacksieButton
import com.macksie.app.ui.theme.MacksieSecondaryButton

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.macksie.app.fair.ComputeAudio
import com.macksie.app.fair.ComputeJob
import com.macksie.app.fair.ComputeOffer
import com.macksie.app.fair.ComputeWords
import com.macksie.app.ui.theme.GoldBright
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.TabletPanel
import com.macksie.app.ui.theme.VioletPale

/**
 * THE FAIR — COMPUTE (space 21, COMPUTE-AND-STORAGE-
 * MARKET.md §1 + §4, slice C1): the compute section
 * beside the storage sections, in the same screen
 * family. The board of sellers, my compute offer, the
 * send-a-job flow, and my jobs on both sides.
 *
 * THE PRIVACY TRUTH (§1.4) stands whole over the send
 * act, in the Core's own words — rendered, never
 * paraphrased. This face never offers a sealed job.
 *
 * The phone does not run jobs: running and delivering
 * are the seller node's runner's work, and the seller
 * face says so plainly.
 */

/** THE COMPUTE BOARD + MY COMPUTE OFFER + SEND A JOB. */
fun LazyListScope.computeFace(
    computeOffers: List<ComputeOffer>,
    loaded: Boolean,
    myName: String,
    audioChoices: List<ComputeAudio>,
    onPublishCompute: (price: String, startHour: Long, endHour: Long) -> Unit,
    onRemoveCompute: () -> Unit,
    onSendJob: (seller: String, audio: ComputeAudio) -> Unit,
) {
    item {
        Text(
            ComputeWords.HOME_SENTENCE,
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        Spacer(Modifier.height(4.dp))
        Text(
            ComputeWords.BOARD_SENTENCE,
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
    }
    if (!loaded) {
        item { Text("The board is being read…", color = VioletPale) }
    } else if (computeOffers.isEmpty()) {
        item {
            Text(
                "No offers stand yet. When a member offers their computer, it stands here.",
                color = VioletPale,
            )
        }
    } else {
        items(computeOffers, key = { "compute-" + it.member }) { offer ->
            TabletPanel(modifier = Modifier.fillMaxWidth()) {
                Text(offer.member, style = MaterialTheme.typography.titleMedium, color = GoldBright)
                Spacer(Modifier.height(4.dp))
                Text(
                    "Computer: ${offer.hardware.cpu} · ${offer.hardware.cores} cores",
                    color = VioletPale,
                )
                Text("Graphics: ${offer.hardware.gpu}", color = VioletPale)
                Text("The model that listens: ${offer.model}", color = VioletPale)
                Text("Price: ${offer.price}", color = VioletPale)
                Text(offer.windowWords, color = VioletPale)
                Text(ComputeWords.recordWords(offer.record), color = VioletPale)
                if (offer.state != "open") {
                    Text("This node is away just now.", color = GoldPale)
                }
                if (offer.member == myName) {
                    Spacer(Modifier.height(8.dp))
                    Text("This is your offer.", color = GoldPale)
                    Spacer(Modifier.height(8.dp))
                    MacksieButton(onClick = onRemoveCompute) { Text("TAKE IT DOWN") }
                } else {
                    Spacer(Modifier.height(12.dp))
                    SendJobForm(offer = offer, audioChoices = audioChoices, onSendJob = onSendJob)
                }
            }
        }
    }
    item {
        MyComputeOfferForm(
            mine = computeOffers.firstOrNull { it.member == myName },
            onPublishCompute = onPublishCompute,
        )
    }
}

/** MY COMPUTE OFFER: publish or replace my node's offer.
 *  The window is two plain hour fields; equal hours sell
 *  all day. The hardware card is never typed here — the
 *  Core reads the machine itself. */
@Composable
private fun MyComputeOfferForm(
    mine: ComputeOffer?,
    onPublishCompute: (price: String, startHour: Long, endHour: Long) -> Unit,
) {
    var price by remember(mine?.member) { mutableStateOf(mine?.price ?: "") }
    var start by remember(mine?.member) { mutableStateOf(mine?.windowStartHour?.toString() ?: "0") }
    var end by remember(mine?.member) { mutableStateOf(mine?.windowEndHour?.toString() ?: "0") }
    Column {
        Text(
            if (mine == null) "Offer your own computer." else "Write it again to change it.",
            color = GoldPale,
        )
        Spacer(Modifier.height(4.dp))
        Text(
            "Your computer's card is read by the Core from the machine itself. You never type it.",
            style = MaterialTheme.typography.bodySmall,
            color = VioletPale,
        )
        Spacer(Modifier.height(8.dp))
        OutlinedTextField(
            value = price,
            onValueChange = { price = it },
            label = { Text("Price, in your own words") },
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(8.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedTextField(
                value = start,
                onValueChange = { start = it },
                label = { Text("First hour (0-23)") },
                singleLine = true,
                modifier = Modifier.weight(1f),
            )
            OutlinedTextField(
                value = end,
                onValueChange = { end = it },
                label = { Text("Last hour (0-23)") },
                singleLine = true,
                modifier = Modifier.weight(1f),
            )
        }
        Spacer(Modifier.height(4.dp))
        Text(
            "Set both hours the same to sell all day.",
            style = MaterialTheme.typography.bodySmall,
            color = VioletPale,
        )
        Spacer(Modifier.height(8.dp))
        val startHour = start.toLongOrNull()
        val endHour = end.toLongOrNull()
        MacksieButton(
            enabled = price.isNotBlank() &&
                startHour != null && startHour in 0..23 &&
                endHour != null && endHour in 0..23,
            onClick = {
                onPublishCompute(price, startHour ?: return@MacksieButton, endHour ?: return@MacksieButton)
            },
        ) { Text(if (mine == null) "PUT MY OFFER UP" else "PUT MY NEW OFFER UP") }
    }
}

/** SEND A JOB: pick a seller's offer (this form stands on
 *  it), pick one of my own pieces of sound, read the
 *  privacy truth whole, and send. The app hashes the
 *  whole tape, proposes the job, and sends the tape in
 *  chunks — in that order, at the press. */
@Composable
private fun SendJobForm(
    offer: ComputeOffer,
    audioChoices: List<ComputeAudio>,
    onSendJob: (seller: String, audio: ComputeAudio) -> Unit,
) {
    var picked by remember(offer.member) { mutableStateOf<ComputeAudio?>(null) }
    Column {
        Text("Send this member a job: sound in, words back.", color = GoldPale)
        Spacer(Modifier.height(8.dp))
        Text(
            "Pick one of your Talk voice notes, or a sound file from your Files shelf.",
            style = MaterialTheme.typography.bodySmall,
            color = VioletPale,
        )
        Spacer(Modifier.height(8.dp))
        if (audioChoices.isEmpty()) {
            Text(
                "No sound stands ready. Record a voice note in Talk, " +
                    "or put a sound file on your Files shelf.",
                color = VioletPale,
            )
        } else {
            audioChoices.forEach { audio ->
                if (picked == audio) {
                    MacksieButton(onClick = { picked = audio }) {
                        Text("${audio.name} · ${audio.source}")
                    }
                } else {
                    MacksieSecondaryButton(onClick = { picked = audio }) {
                        Text("${audio.name} · ${audio.source}")
                    }
                }
                Spacer(Modifier.height(6.dp))
            }
        }
        Spacer(Modifier.height(8.dp))
        // THE PRIVACY TRUTH, whole, over the send act.
        Text(
            ComputeWords.PRIVACY_WORDS,
            style = MaterialTheme.typography.bodyMedium,
            color = GoldPale,
        )
        Spacer(Modifier.height(8.dp))
        MacksieButton(
            enabled = picked != null,
            onClick = { picked?.let { onSendJob(offer.member, it) } },
        ) { Text("SEND THE JOB") }
    }
}

/** MY JOBS: both sides — the jobs I sent, and the jobs
 *  sent to me — each with its state in plain words, its
 *  meter in plain numbers, and the acts that fit. */
fun LazyListScope.computeJobsFace(
    jobs: List<ComputeJob>,
    loaded: Boolean,
    myName: String,
    onAccept: (String) -> Unit,
    onDecline: (String) -> Unit,
    onConfirm: (id: String, amount: String, hash: String) -> Unit,
    onDispute: (id: String, reason: String) -> Unit,
    onReadResult: (id: String, show: (ComputeJob) -> Unit) -> Unit,
) {
    item {
        Text(
            "These are your jobs: sound you sent to be written, and sound sent to you.",
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        Spacer(Modifier.height(4.dp))
        Text(
            ComputeWords.RUNNER_SENTENCE,
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
    }
    if (!loaded) {
        item { Text("Your jobs are being read…", color = VioletPale) }
        return
    }
    if (jobs.isEmpty()) {
        item {
            Text(
                "No jobs stand yet. Send one from the compute board.",
                color = VioletPale,
            )
        }
        return
    }
    items(jobs, key = { "job-" + it.id }) { job ->
        TabletPanel(modifier = Modifier.fillMaxWidth()) {
            val iBuy = job.buyer == myName
            Text(
                if (iBuy) "You sent this to ${job.seller}" else "${job.buyer} sent this to you",
                style = MaterialTheme.typography.titleMedium,
                color = GoldBright,
            )
            Spacer(Modifier.height(4.dp))
            Text(ComputeWords.stateWords(job), color = GoldPale)
            Spacer(Modifier.height(4.dp))
            Text(
                "Price: ${job.price} · the model: ${job.model}",
                color = VioletPale,
            )
            Text(
                "Sound sent: ${ComputeWords.secondsWords(job.inputSecondsDeclared)}",
                color = VioletPale,
            )
            job.metering?.let { meter ->
                Text(ComputeWords.meterWords(meter), color = VioletPale)
            }
            job.settlement?.let { settled ->
                Text(
                    "Recorded: ${settled.amount} · receipt ${settled.paymentHash}",
                    color = VioletPale,
                )
            }
            job.dispute?.let { dispute ->
                Text(
                    "Dispute by ${dispute.by}: ${dispute.reason}",
                    color = VioletPale,
                )
            }
            if (job.state == "proposed" && !iBuy) {
                Spacer(Modifier.height(12.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    MacksieButton(onClick = { onAccept(job.id) }) { Text("ACCEPT") }
                    MacksieSecondaryButton(onClick = { onDecline(job.id) }) { Text("DECLINE") }
                }
            }
            if (iBuy && (job.state == "done" || job.state == "confirmed" ||
                    job.state == "disputed")
            ) {
                Spacer(Modifier.height(12.dp))
                ResultReader(job = job, onReadResult = onReadResult)
            }
            if (iBuy && job.state == "done") {
                Spacer(Modifier.height(12.dp))
                ConfirmJobForm(job = job, onConfirm = onConfirm)
            }
            if ((job.state == "done" || job.state == "confirmed")) {
                Spacer(Modifier.height(12.dp))
                DisputeJobForm(job = job, onDispute = onDispute)
            }
        }
    }
}

/** The result reading: the words, readable at a glance —
 *  that reading IS the witnessing. The hash stands under
 *  them. */
@Composable
private fun ResultReader(
    job: ComputeJob,
    onReadResult: (id: String, show: (ComputeJob) -> Unit) -> Unit,
) {
    var shown by remember(job.id) { mutableStateOf<ComputeJob?>(null) }
    Column {
        val read = shown
        if (read?.resultText == null) {
            MacksieButton(onClick = { onReadResult(job.id) { shown = it } }) {
                Text("READ THE WORDS")
            }
        } else {
            Text("The words:", color = GoldPale)
            Spacer(Modifier.height(4.dp))
            Text(read.resultText, style = MaterialTheme.typography.bodyLarge, color = GoldBright)
            read.resultHash?.let { hash ->
                Spacer(Modifier.height(4.dp))
                Text("Result hash: $hash", style = MaterialTheme.typography.bodySmall, color = VioletPale)
            }
        }
    }
}

/** The confirm act: record the payment — the amount from
 *  the agreed price, and the payment hash. The
 *  record-not-money sentence stands at the act. */
@Composable
private fun ConfirmJobForm(
    job: ComputeJob,
    onConfirm: (id: String, amount: String, hash: String) -> Unit,
) {
    var amount by remember(job.id) { mutableStateOf(job.price) }
    var hash by remember(job.id) { mutableStateOf("") }
    Column {
        Text("Confirm this job and record what you paid.", color = GoldPale)
        Spacer(Modifier.height(4.dp))
        Text(
            ComputeWords.SETTLE_SENTENCE,
            style = MaterialTheme.typography.bodyMedium,
            color = GoldPale,
        )
        Spacer(Modifier.height(8.dp))
        OutlinedTextField(
            value = amount,
            onValueChange = { amount = it },
            label = { Text("Amount, as you paid it") },
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(8.dp))
        OutlinedTextField(
            value = hash,
            onValueChange = { hash = it },
            label = { Text("Payment hash — the receipt") },
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(8.dp))
        MacksieButton(
            enabled = amount.isNotBlank() && hash.isNotBlank(),
            onClick = { onConfirm(job.id, amount, hash) },
        ) { Text("CONFIRM") }
    }
}

/** The dispute act: plain words for what was wrong. The
 *  evidence is hashes and meter — the face says the
 *  words themselves are not sent to the Table. */
@Composable
private fun DisputeJobForm(
    job: ComputeJob,
    onDispute: (id: String, reason: String) -> Unit,
) {
    var reason by remember(job.id) { mutableStateOf("") }
    Column {
        Text("Say what was wrong, in plain words.", color = GoldPale)
        Spacer(Modifier.height(4.dp))
        Text(
            ComputeWords.DISPUTE_EVIDENCE_SENTENCE,
            style = MaterialTheme.typography.bodyMedium,
            color = GoldPale,
        )
        Spacer(Modifier.height(8.dp))
        OutlinedTextField(
            value = reason,
            onValueChange = { reason = it },
            label = { Text("What was wrong") },
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(8.dp))
        MacksieButton(
            enabled = reason.isNotBlank(),
            onClick = { onDispute(job.id, reason) },
        ) { Text("OPEN THE DISPUTE") }
    }
}
