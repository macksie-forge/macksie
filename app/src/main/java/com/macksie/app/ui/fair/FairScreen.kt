package com.macksie.app.ui.fair
import com.macksie.app.ui.theme.MacksieButton
import com.macksie.app.ui.theme.MacksieTextButton
import com.macksie.app.ui.theme.MacksieSecondaryButton

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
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
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.macksie.app.fair.ComputeAudio
import com.macksie.app.fair.ComputeJob
import com.macksie.app.fair.ComputeOffer
import com.macksie.app.fair.ComputeRepository
import com.macksie.app.fair.ComputeWire
import com.macksie.app.fair.ComputeWords
import com.macksie.app.fair.FairContract
import com.macksie.app.fair.FairOffer
import com.macksie.app.fair.FairRepository
import com.macksie.app.fair.FairWords
import com.macksie.app.ui.theme.GoldBright
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.TabletPanel
import com.macksie.app.ui.theme.VioletPale
import kotlinx.coroutines.launch

private enum class FairTab { BOARD, OFFER, CONTRACTS, COMPUTE, JOBS }

/**
 * THE FAIR (space 21, COMPUTE-AND-STORAGE-MARKET.md §2 +
 * §4, slice S1): the storage market's room — the board of
 * standing offers, my own offer, and my contracts on both
 * sides. Every face explains itself in one plain sentence.
 *
 * The honesty lines stand on the faces, not in a corner:
 * the free inviter copy is a gift and is never sold (where
 * offers are made); a settlement records that a payment
 * happened and moves no money (at the settle act); a
 * holder who stops answering proofs stops being paid
 * (where the proof counts stand).
 *
 * Prices are free-form: the price field is the member's
 * own words or number, carried exactly as written — no
 * step is ever snapped to, here or on the wire.
 *
 * Family accounts have no Fair at all: the family grid
 * holds space 21 ABSENT, and where a family account
 * reaches a road anyway, the Core's family sentence
 * stands as this room's whole face, verbatim.
 */
@Composable
fun FairScreen(
    fairRepository: FairRepository,
    myName: String,
    onBack: () -> Unit,
    computeRepository: ComputeRepository? = null,
    loadAudioChoices: suspend () -> List<ComputeAudio> = { emptyList() },
) {
    val scope = rememberCoroutineScope()
    var tab by remember { mutableStateOf(FairTab.BOARD) }
    var offers by remember { mutableStateOf<List<FairOffer>>(emptyList()) }
    var contracts by remember { mutableStateOf<List<FairContract>>(emptyList()) }
    var computeOffers by remember { mutableStateOf<List<ComputeOffer>>(emptyList()) }
    var computeJobs by remember { mutableStateOf<List<ComputeJob>>(emptyList()) }
    var audioChoices by remember { mutableStateOf<List<ComputeAudio>>(emptyList()) }
    var loaded by remember { mutableStateOf(false) }
    var note by remember { mutableStateOf<String?>(null) }
    var familyRefusal by remember { mutableStateOf<String?>(null) }

    fun spokenFailure(error: Throwable) {
        val message = error.message ?: "The road is closed just now."
        if (message == FairWords.FAMILY_SENTENCE || message == ComputeWords.FAMILY_SENTENCE) {
            familyRefusal = message
        } else if (note == null) {
            note = message
        }
    }

    fun loadAll() {
        scope.launch {
            runCatching { fairRepository.board() }
                .onSuccess { offers = it }
                .onFailure { spokenFailure(it) }
            runCatching { fairRepository.contractsMine() }
                .onSuccess { contracts = it }
                .onFailure { spokenFailure(it) }
            val compute = computeRepository
            if (compute != null) {
                runCatching { compute.computeBoard() }
                    .onSuccess { computeOffers = it }
                    .onFailure { spokenFailure(it) }
                runCatching { compute.jobsMine() }
                    .onSuccess { computeJobs = it }
                    .onFailure { spokenFailure(it) }
                runCatching { loadAudioChoices() }
                    .onSuccess { audioChoices = it }
            }
            loaded = true
        }
    }
    LaunchedEffect(Unit) { loadAll() }

    fun act(block: suspend () -> Unit, after: () -> Unit = { loadAll() }) {
        scope.launch {
            runCatching { block() }.fold(
                onSuccess = { after() },
                onFailure = { error ->
                    if (error.message == FairWords.FAMILY_SENTENCE ||
                        error.message == ComputeWords.FAMILY_SENTENCE
                    ) {
                        familyRefusal = error.message
                    } else {
                        note = error.message
                    }
                },
            )
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(horizontal = 24.dp, vertical = 16.dp),
    ) {
        Row(modifier = Modifier.fillMaxWidth()) {
            MacksieTextButton(onClick = onBack) { Text("‹ THE BUTTERFLY", color = VioletPale) }
        }

        val refusal = familyRefusal
        if (refusal != null) {
            Text(refusal, style = MaterialTheme.typography.bodyLarge, color = GoldPale)
            return@Column
        }

        Text(
            "THE FAIR",
            style = MaterialTheme.typography.titleLarge,
            color = GoldPale,
        )
        Spacer(Modifier.height(8.dp))
        Text(
            FairWords.HOME_SENTENCE,
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        Spacer(Modifier.height(16.dp))

        listOf(
            FairTab.BOARD to "THE BOARD",
            FairTab.OFFER to "MY OFFER",
            FairTab.CONTRACTS to "MY CONTRACTS",
            FairTab.COMPUTE to "COMPUTE",
            FairTab.JOBS to "MY JOBS",
        ).chunked(3).forEach { rowTabs ->
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                rowTabs.forEach { (face, label) ->
                    if (tab == face) {
                        MacksieButton(onClick = { tab = face }) { Text(label) }
                    } else {
                        MacksieSecondaryButton(onClick = { tab = face }) { Text(label) }
                    }
                }
            }
            Spacer(Modifier.height(8.dp))
        }
        note?.let { spoken ->
            Spacer(Modifier.height(10.dp))
            Text(spoken, style = MaterialTheme.typography.bodyMedium, color = GoldBright)
        }
        Spacer(Modifier.height(16.dp))

        LazyColumn(
            modifier = Modifier.weight(1f),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            when (tab) {
                FairTab.BOARD -> boardFace(
                    offers = offers,
                    contracts = contracts,
                    loaded = loaded,
                    myName = myName,
                    onPropose = { holder, gib, months, trickle ->
                        act({ fairRepository.propose(holder, gib, months, trickle) }) {
                            note = "Your proposal stands. The holder answers it."
                            tab = FairTab.CONTRACTS
                            loadAll()
                        }
                    },
                )
                FairTab.OFFER -> myOfferFace(
                    offers = offers,
                    loaded = loaded,
                    myName = myName,
                    onPublish = { gib, price, trickle, months ->
                        act({ fairRepository.publishOffer(gib, price, trickle, months) }) {
                            note = "Your offer stands on the board."
                            loadAll()
                        }
                    },
                    onRemove = {
                        act({ fairRepository.removeMyOffer() }) {
                            note = "Your offer is down."
                            loadAll()
                        }
                    },
                )
                FairTab.CONTRACTS -> contractsFace(
                    contracts = contracts,
                    loaded = loaded,
                    myName = myName,
                    onAccept = { id ->
                        act({ fairRepository.accept(id) }) {
                            note = "The contract stands. The copy is held."
                            loadAll()
                        }
                    },
                    onDecline = { id ->
                        act({ fairRepository.decline(id) }) {
                            note = "You said no. The contract is closed."
                            loadAll()
                        }
                    },
                    onSettle = { id, amount, hash ->
                        act({ fairRepository.settle(id, amount, hash) }) {
                            note = "The month is recorded."
                            loadAll()
                        }
                    },
                    onClose = { id ->
                        act({ fairRepository.close(id) }) { loadAll() }
                    },
                )
                FairTab.COMPUTE -> computeFace(
                    computeOffers = computeOffers,
                    loaded = loaded,
                    myName = myName,
                    audioChoices = audioChoices,
                    onPublishCompute = { price, startHour, endHour ->
                        val compute = computeRepository
                        if (compute != null) {
                            act({ compute.publishComputeOffer(price, startHour, endHour) }) {
                                note = "Your offer stands on the board."
                                loadAll()
                            }
                        }
                    },
                    onRemoveCompute = {
                        val compute = computeRepository
                        if (compute != null) {
                            act({ compute.removeMyComputeOffer() }) {
                                note = "Your offer is down."
                                loadAll()
                            }
                        }
                    },
                    onSendJob = { seller, audio ->
                        val compute = computeRepository
                        if (compute != null) {
                            act({
                                val hash = ComputeWire.sha256Hex(audio.bytes)
                                val job = compute.proposeJob(
                                    seller,
                                    hash,
                                    audio.bytes.size.toLong(),
                                    audio.seconds,
                                )
                                compute.uploadJobInput(job.id, audio.bytes)
                            }) {
                                note = "Your job stands. The seller answers it."
                                tab = FairTab.JOBS
                                loadAll()
                            }
                        }
                    },
                )
                FairTab.JOBS -> computeJobsFace(
                    jobs = computeJobs,
                    loaded = loaded,
                    myName = myName,
                    onAccept = { id ->
                        val compute = computeRepository
                        if (compute != null) {
                            act({ compute.acceptJob(id) }) {
                                note = "You took the job. Your computer's runner will run it."
                                loadAll()
                            }
                        }
                    },
                    onDecline = { id ->
                        val compute = computeRepository
                        if (compute != null) {
                            act({ compute.declineJob(id) }) {
                                note = "You said no. The job is closed."
                                loadAll()
                            }
                        }
                    },
                    onConfirm = { id, amount, hash ->
                        val compute = computeRepository
                        if (compute != null) {
                            act({ compute.confirmJob(id, amount, hash) }) {
                                note = "The job is confirmed. The payment is recorded."
                                loadAll()
                            }
                        }
                    },
                    onDispute = { id, reason ->
                        val compute = computeRepository
                        if (compute != null) {
                            act({ compute.disputeJob(id, reason) }) {
                                note = "The dispute stands. The Table has the hashes and the meter."
                                loadAll()
                            }
                        }
                    },
                    onReadResult = { id, show ->
                        val compute = computeRepository
                        if (compute != null) {
                            scope.launch {
                                runCatching { compute.jobResult(id) }
                                    .onSuccess { show(it) }
                                    .onFailure { spokenFailure(it) }
                            }
                        }
                    },
                )
            }
        }
    }
}

/** THE BOARD: standing offers in the Core's order — who,
 *  how much room, the price as written, the trickle, the
 *  minimum term, and the holder's witnessed record as
 *  counts — with the propose act on each offer. */
private fun androidx.compose.foundation.lazy.LazyListScope.boardFace(
    offers: List<FairOffer>,
    contracts: List<FairContract>,
    loaded: Boolean,
    myName: String,
    onPropose: (holder: String, gib: Double, months: Long, trickle: Double) -> Unit,
) {
    item {
        Text(
            FairWords.BOARD_SENTENCE,
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        Spacer(Modifier.height(4.dp))
        Text(
            FairWords.PROOF_SENTENCE,
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
    }
    if (!loaded) {
        item { Text("The board is being read…", color = VioletPale) }
        return
    }
    if (offers.isEmpty()) {
        item {
            Text(
                "No offers stand yet. When a member offers room, it stands here.",
                color = VioletPale,
            )
        }
        return
    }
    items(offers, key = { it.member }) { offer ->
        TabletPanel(modifier = Modifier.fillMaxWidth()) {
            Text(offer.member, style = MaterialTheme.typography.titleMedium, color = GoldBright)
            Spacer(Modifier.height(4.dp))
            Text(
                "Room offered: ${FairWords.gibWords(offer.gibOffered)} · " +
                    "room free: ${FairWords.gibWords(offer.gibFree)}",
                color = VioletPale,
            )
            Text("Price: ${offer.price}", color = VioletPale)
            Text(
                "Trickle: ${FairWords.trickleWords(offer.trickleGibDay)} · " +
                    "shortest term: ${offer.minMonths} months",
                color = VioletPale,
            )
            Text(FairWords.holdingWords(offer.holding), color = VioletPale)
            if (offer.member == myName) {
                Spacer(Modifier.height(8.dp))
                Text("This is your offer.", color = GoldPale)
            } else {
                Spacer(Modifier.height(12.dp))
                ProposeForm(offer = offer, onPropose = onPropose)
            }
        }
    }
    // A lost copy of mine can be made again with a new
    // holder: the propose act above is the road, and the
    // record keeps the line — named here so the shape is
    // not hidden.
    val lost = contracts.filter { it.buyer == myName && it.state == "lost" }
    if (lost.isNotEmpty()) {
        item {
            Text(
                "A copy of yours was lost. Pick a holder above and propose again — " +
                    "the new contract can name the lost one it replaces.",
                color = GoldPale,
            )
        }
    }
}

/** The propose act: plain fields, with the offer's own
 *  numbers as the starting point. */
@Composable
private fun ProposeForm(
    offer: FairOffer,
    onPropose: (holder: String, gib: Double, months: Long, trickle: Double) -> Unit,
) {
    var gib by remember(offer.member) { mutableStateOf(trimNum(offer.gibFree)) }
    var months by remember(offer.member) { mutableStateOf(offer.minMonths.toString()) }
    var trickle by remember(offer.member) { mutableStateOf(trimNum(offer.trickleGibDay)) }
    Column {
        Text("Ask this member to hold a copy for you.", color = GoldPale)
        Spacer(Modifier.height(8.dp))
        OutlinedTextField(
            value = gib,
            onValueChange = { gib = it },
            label = { Text("Room, in GiB") },
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(8.dp))
        OutlinedTextField(
            value = months,
            onValueChange = { months = it },
            label = { Text("Months") },
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(8.dp))
        OutlinedTextField(
            value = trickle,
            onValueChange = { trickle = it },
            label = { Text("Trickle, in GiB a day") },
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(8.dp))
        MacksieButton(
            enabled = gib.toDoubleOrNull() != null &&
                months.toLongOrNull() != null &&
                trickle.toDoubleOrNull() != null,
            onClick = {
                onPropose(
                    offer.member,
                    gib.toDoubleOrNull() ?: return@MacksieButton,
                    months.toLongOrNull() ?: return@MacksieButton,
                    trickle.toDoubleOrNull() ?: return@MacksieButton,
                )
            },
        ) { Text("PROPOSE A CONTRACT") }
    }
}

/** MY OFFER: publish or replace my node's offer, or take
 *  it down. The free-copy honesty sentence stands here,
 *  where offers are made. */
private fun androidx.compose.foundation.lazy.LazyListScope.myOfferFace(
    offers: List<FairOffer>,
    loaded: Boolean,
    myName: String,
    onPublish: (gib: Double, price: String, trickle: Double, months: Long) -> Unit,
    onRemove: () -> Unit,
) {
    item {
        Text(
            "Offer room on your own computer to other members.",
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        Spacer(Modifier.height(4.dp))
        Text(
            FairWords.FREE_COPY_SENTENCE,
            style = MaterialTheme.typography.bodyMedium,
            color = GoldPale,
        )
    }
    val mine = offers.firstOrNull { it.member == myName }
    if (loaded && mine != null) {
        item {
            TabletPanel(modifier = Modifier.fillMaxWidth()) {
                Text("Your offer stands.", style = MaterialTheme.typography.titleMedium, color = GoldBright)
                Spacer(Modifier.height(4.dp))
                Text(
                    "Room offered: ${FairWords.gibWords(mine.gibOffered)} · " +
                        "room free: ${FairWords.gibWords(mine.gibFree)}",
                    color = VioletPale,
                )
                Text("Price: ${mine.price}", color = VioletPale)
                Text(
                    "Trickle: ${FairWords.trickleWords(mine.trickleGibDay)} · " +
                        "shortest term: ${mine.minMonths} months",
                    color = VioletPale,
                )
                Text(FairWords.holdingWords(mine.holding), color = VioletPale)
                Spacer(Modifier.height(12.dp))
                MacksieButton(onClick = onRemove) { Text("TAKE IT DOWN") }
            }
        }
    }
    item {
        var gib by remember(mine?.member) { mutableStateOf(mine?.let { trimNum(it.gibOffered) } ?: "") }
        var price by remember(mine?.member) { mutableStateOf(mine?.price ?: "") }
        var trickle by remember(mine?.member) { mutableStateOf(mine?.let { trimNum(it.trickleGibDay) } ?: "") }
        var months by remember(mine?.member) { mutableStateOf(mine?.minMonths?.toString() ?: "") }
        Column {
            Text(
                if (mine == null) "Put your offer on the board." else "Write it again to change it.",
                color = GoldPale,
            )
            Spacer(Modifier.height(8.dp))
            OutlinedTextField(
                value = gib,
                onValueChange = { gib = it },
                label = { Text("Room you offer, in GiB") },
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
            )
            Spacer(Modifier.height(8.dp))
            OutlinedTextField(
                value = price,
                onValueChange = { price = it },
                label = { Text("Price, in your own words") },
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
            )
            Spacer(Modifier.height(4.dp))
            Text(
                "Write the price as you like. It stands on the board as you wrote it.",
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
            Spacer(Modifier.height(8.dp))
            OutlinedTextField(
                value = trickle,
                onValueChange = { trickle = it },
                label = { Text("Trickle you take, in GiB a day") },
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
            )
            Spacer(Modifier.height(8.dp))
            OutlinedTextField(
                value = months,
                onValueChange = { months = it },
                label = { Text("Shortest term, in months") },
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
            )
            Spacer(Modifier.height(8.dp))
            MacksieButton(
                enabled = gib.toDoubleOrNull() != null &&
                    price.isNotBlank() &&
                    trickle.toDoubleOrNull() != null &&
                    months.toLongOrNull() != null,
                onClick = {
                    onPublish(
                        gib.toDoubleOrNull() ?: return@MacksieButton,
                        price,
                        trickle.toDoubleOrNull() ?: return@MacksieButton,
                        months.toLongOrNull() ?: return@MacksieButton,
                    )
                },
            ) { Text(if (mine == null) "PUT MY OFFER UP" else "PUT MY NEW OFFER UP") }
        }
    }
}

/** MY CONTRACTS: both sides — the copies I hold, and the
 *  copies held for me — each with its state in plain
 *  words, its proof rate as counts, and the acts that fit
 *  its standing. */
private fun androidx.compose.foundation.lazy.LazyListScope.contractsFace(
    contracts: List<FairContract>,
    loaded: Boolean,
    myName: String,
    onAccept: (String) -> Unit,
    onDecline: (String) -> Unit,
    onSettle: (id: String, amount: String, hash: String) -> Unit,
    onClose: (String) -> Unit,
) {
    item {
        Text(
            "These are your contracts: copies you hold for others, and copies others hold for you.",
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        Spacer(Modifier.height(4.dp))
        Text(
            FairWords.PROOF_SENTENCE,
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
    }
    if (!loaded) {
        item { Text("Your contracts are being read…", color = VioletPale) }
        return
    }
    if (contracts.isEmpty()) {
        item {
            Text(
                "No contracts stand yet. Propose one from the board, or put your offer up.",
                color = VioletPale,
            )
        }
        return
    }
    items(contracts, key = { it.id }) { contract ->
        TabletPanel(modifier = Modifier.fillMaxWidth()) {
            val iHold = contract.holder == myName
            Text(
                if (iHold) "You hold for ${contract.buyer}" else "${contract.holder} holds for you",
                style = MaterialTheme.typography.titleMedium,
                color = GoldBright,
            )
            Spacer(Modifier.height(4.dp))
            Text(FairWords.stateWords(contract), color = GoldPale)
            Spacer(Modifier.height(4.dp))
            Text(
                "Room: ${FairWords.gibWords(contract.gib)} · price: ${contract.price} · " +
                    "term: ${contract.months} months · trickle: ${FairWords.trickleWords(contract.trickleGibDay)}",
                color = VioletPale,
            )
            Text(FairWords.proofWords(contract), color = VioletPale)
            contract.envelopeId?.let { envelope ->
                Text(
                    "Envelope: $envelope · ${contract.envelopeChunks} sealed parts",
                    color = VioletPale,
                )
            }
            contract.holderDarkSince?.let { since ->
                Text(
                    "The holder has been dark since ${FairWords.dateWords(since)}.",
                    color = VioletPale,
                )
            }
            contract.replacesId?.let {
                Text("This contract makes a lost copy again.", color = VioletPale)
            }
            if (contract.state == "settling") {
                Spacer(Modifier.height(4.dp))
                Text(FairWords.ceremonyWords(contract), color = GoldPale)
            }
            if (contract.settledMonths.isNotEmpty()) {
                Spacer(Modifier.height(8.dp))
                Text("Months recorded:", color = GoldPale)
                contract.settledMonths.forEach { month ->
                    Text(
                        "${month.amount} · receipt ${month.paymentHash} · " +
                            FairWords.dateWords(month.at),
                        color = VioletPale,
                    )
                }
            }
            // The acts that fit this standing.
            if (contract.state == "proposed" && iHold) {
                Spacer(Modifier.height(12.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    MacksieButton(onClick = { onAccept(contract.id) }) { Text("ACCEPT") }
                    MacksieSecondaryButton(onClick = { onDecline(contract.id) }) { Text("DECLINE") }
                }
            }
            if ((contract.state == "active" || contract.state == "settling") && !iHold) {
                Spacer(Modifier.height(12.dp))
                SettleForm(contract = contract, onSettle = onSettle)
            }
            if (contract.state == "proposed" || contract.state == "active" ||
                contract.state == "settling"
            ) {
                Spacer(Modifier.height(12.dp))
                Text(
                    FairWords.closeWords(contract, System.currentTimeMillis() / 1000),
                    color = VioletPale,
                )
                Spacer(Modifier.height(8.dp))
                MacksieSecondaryButton(onClick = { onClose(contract.id) }) {
                    Text(
                        when (contract.state) {
                            "proposed" -> "END THIS WAIT"
                            "settling" -> "CLOSE"
                            else -> "CLOSE THIS CONTRACT"
                        },
                    )
                }
            }
        }
    }
}

/** The settle act: record a month — the amount as written
 *  and the payment hash, the receipt. The record-not-money
 *  sentence stands at the act. */
@Composable
private fun SettleForm(
    contract: FairContract,
    onSettle: (id: String, amount: String, hash: String) -> Unit,
) {
    var amount by remember(contract.id) { mutableStateOf(contract.price) }
    var hash by remember(contract.id) { mutableStateOf("") }
    Column {
        Text("Record a month you paid for.", color = GoldPale)
        Spacer(Modifier.height(4.dp))
        Text(
            FairWords.SETTLE_SENTENCE,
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
            onClick = { onSettle(contract.id, amount, hash) },
        ) { Text("RECORD THE MONTH") }
    }
}

/** A number for a field: whole numbers stand whole. */
private fun trimNum(value: Double): String =
    if (value == value.toLong().toDouble()) value.toLong().toString()
    else value.toString()
