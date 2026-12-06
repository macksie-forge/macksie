package com.macksie.app.ui.ledger
import com.macksie.app.ui.theme.MacksieTextField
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
import com.macksie.app.houses.House
import com.macksie.app.houses.HousesRepository
import com.macksie.app.ledger.Invoice
import com.macksie.app.ledger.LedgerFace
import com.macksie.app.ledger.LedgerRepository
import com.macksie.app.ledger.LedgerWords
import com.macksie.app.ui.theme.GoldBright
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.TabletPanel
import com.macksie.app.ui.theme.VioletPale
import com.macksie.app.work.WorkPost
import com.macksie.app.work.WorkRepository
import kotlinx.coroutines.launch

private enum class LedgerTab { FACE, RAISE }

/**
 * THE LEDGER (space 19, MEETINGS-AND-WORK.md §4.3, slice
 * W3): the member's money face. Four piles in plain words —
 * money owed to me and money I owe, each split paid and not
 * yet paid — with the lists under them, the raising of an
 * invoice, and the two marks.
 *
 * No money moves in this app. Marking an invoice paid says
 * the money went in the world; the app moves none, and the
 * face says so at the top, in plain words. The kingdom's
 * pot is not on this face, and no Standing number stands
 * here — Standing is Benevolence's, not the Ledger's.
 *
 * One honest limit stands in the open: a member who owes a
 * house finds no list of those invoices here — this face
 * holds own-name invoices only. A house's invoices stand on
 * the house's own Ledger face, in the Houses room.
 *
 * Family accounts have no Ledger at all (§5): the grid
 * hides this room's door wherever /me names the family
 * standing, and where it does not, the Core's family
 * sentence stands as this room's whole face, verbatim.
 */
@Composable
fun LedgerScreen(
    ledgerRepository: LedgerRepository,
    housesRepository: HousesRepository,
    workRepository: WorkRepository,
    myName: String,
    onBack: () -> Unit,
) {
    val scope = rememberCoroutineScope()
    var tab by remember { mutableStateOf(LedgerTab.FACE) }
    var face by remember { mutableStateOf<LedgerFace?>(null) }
    var houses by remember { mutableStateOf<List<House>>(emptyList()) }
    var myPosts by remember { mutableStateOf<List<WorkPost>>(emptyList()) }
    var loaded by remember { mutableStateOf(false) }
    var note by remember { mutableStateOf<String?>(null) }
    var familyRefusal by remember { mutableStateOf<String?>(null) }

    fun spokenFailure(error: Throwable) {
        val message = error.message ?: "The road is closed just now."
        if (message == LedgerWords.FAMILY_SENTENCE) {
            familyRefusal = message
        } else if (note == null) {
            note = message
        }
    }

    fun loadAll() {
        scope.launch {
            runCatching { ledgerRepository.face() }
                .onSuccess { face = it }
                .onFailure { spokenFailure(it) }
            runCatching { housesRepository.houses() }
                .onSuccess { houses = it }
                .onFailure { spokenFailure(it) }
            runCatching { workRepository.mine() }
                .onSuccess { myPosts = it.posts }
                .onFailure { spokenFailure(it) }
            loaded = true
        }
    }
    LaunchedEffect(Unit) { loadAll() }

    fun act(block: suspend () -> Unit, after: () -> Unit = {}) {
        scope.launch {
            runCatching { block() }.fold(
                onSuccess = { after() },
                onFailure = { error ->
                    if (error.message == LedgerWords.FAMILY_SENTENCE) {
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
            Text(
                refusal,
                style = MaterialTheme.typography.bodyLarge,
                color = GoldPale,
            )
            return@Column
        }

        Text(
            "THE LEDGER",
            style = MaterialTheme.typography.titleLarge,
            color = GoldPale,
        )
        Spacer(Modifier.height(8.dp))
        Text(
            "Your money face: what is owed to you, and what you owe, in piles and in lists.",
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        Spacer(Modifier.height(4.dp))
        Text(
            LedgerWords.NO_MONEY_MOVES,
            style = MaterialTheme.typography.bodySmall,
            color = GoldBright,
        )
        Spacer(Modifier.height(16.dp))

        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            MacksieButton(onClick = { tab = LedgerTab.FACE }) { Text("THE FACE") }
            MacksieButton(onClick = { tab = LedgerTab.RAISE }) { Text("RAISE AN INVOICE") }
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
                LedgerTab.FACE -> ledgerFaceItems(
                    face = face,
                    loaded = loaded,
                    myName = myName,
                    onPaid = { invoice, receipt ->
                        act({ ledgerRepository.markPaid(invoice.id, receipt) }) {
                            note = "The invoice is marked paid. The money went in the world, not in this app."
                            loadAll()
                        }
                    },
                    onUnpaid = { invoice ->
                        act({ ledgerRepository.markUnpaid(invoice.id) }) {
                            note = "The invoice is marked unpaid again. The disagreement stands in the open."
                            loadAll()
                        }
                    },
                )
                LedgerTab.RAISE -> item {
                    RaiseInvoiceForm(
                        houses = houses,
                        myPosts = myPosts,
                        onRaise = { payer, memo, amount, houseId, postId ->
                            act({
                                ledgerRepository.createInvoice(payer, memo, amount, houseId, postId)
                            }) {
                                note = "The invoice stands. $payer owes it until they say the money went."
                                tab = LedgerTab.FACE
                                loadAll()
                            }
                        },
                    )
                }
            }
        }
    }
}

/** The face itself: the four piles, each with its list
 *  under it, then my shop. Shared in shape with the house's
 *  Ledger face — the piles are named the same way in both
 *  places; only the seat changes. */
internal fun androidx.compose.foundation.lazy.LazyListScope.ledgerFaceItems(
    face: LedgerFace?,
    loaded: Boolean,
    myName: String,
    onPaid: (Invoice, String) -> Unit,
    onUnpaid: (Invoice) -> Unit,
    showShop: Boolean = true,
) {
    if (face == null) {
        item {
            Text(
                if (loaded) "The face could not be read." else "The face is being read…",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
        }
        return
    }
    val lists = mapOf(
        "issued_unpaid" to face.issuedUnpaid,
        "issued_paid" to face.issuedPaid,
        "owed_unpaid" to face.owedUnpaid,
        "owed_paid" to face.owedPaid,
    )
    for ((key, words) in LedgerWords.PILES) {
        item {
            Text(
                "${words.uppercase()} — ${face.pile(key)}",
                style = MaterialTheme.typography.titleMedium,
                color = GoldPale,
            )
        }
        val invoices = lists[key].orEmpty()
        if (invoices.isEmpty()) {
            item {
                Text(
                    "Nothing stands in this pile.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                )
            }
        }
        items(invoices, key = { "$key-" + it.id }) { invoice ->
            InvoiceRow(
                invoice = invoice,
                myName = myName,
                onPaid = onPaid,
                onUnpaid = onUnpaid,
            )
        }
    }
    if (!showShop) return
    item {
        Spacer(Modifier.height(8.dp))
        Text(
            "MY SHOP",
            style = MaterialTheme.typography.titleMedium,
            color = GoldPale,
        )
        Spacer(Modifier.height(4.dp))
        Text(
            "Your shop's face stands here: its listings, and the orders that come to it.",
            style = MaterialTheme.typography.bodySmall,
            color = VioletPale,
        )
        Spacer(Modifier.height(4.dp))
        Text(
            if (face.shop.listings == 1) {
                "1 listing stands on your shelf."
            } else {
                "${face.shop.listings} listings stand on your shelf."
            },
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
    }
    if (face.shop.orders.isEmpty()) {
        item {
            Text(
                "No orders have come to your shop yet.",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
        }
    }
    items(face.shop.orders, key = { "order-" + it.id }) { order ->
        TabletPanel(modifier = Modifier.fillMaxWidth()) {
            Column(modifier = Modifier.padding(12.dp)) {
                Text(
                    order.title,
                    style = MaterialTheme.typography.titleMedium,
                    color = GoldPale,
                )
                Spacer(Modifier.height(2.dp))
                Text(
                    "Bought by ${order.buyer}. The order stands: ${order.state}.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                )
            }
        }
    }
}

/** One invoice: what it is for, the amount in the issuer's
 *  own words, who raised it and who owes it, its standing —
 *  and the marks that stand on it: the payer's paid mark,
 *  the issuer's unpaid mark. Used by the personal face and
 *  by a house's Ledger face alike. */
@Composable
fun InvoiceRow(
    invoice: Invoice,
    myName: String,
    onPaid: (Invoice, String) -> Unit,
    onUnpaid: (Invoice) -> Unit,
) {
    var receipt by remember(invoice.id) { mutableStateOf("") }
    TabletPanel(modifier = Modifier.fillMaxWidth()) {
        Column(modifier = Modifier.padding(12.dp)) {
            Text(
                invoice.memo,
                style = MaterialTheme.typography.titleMedium,
                color = GoldPale,
            )
            if (invoice.amount.isNotBlank()) {
                Spacer(Modifier.height(2.dp))
                Text(
                    invoice.amount,
                    style = MaterialTheme.typography.bodyMedium,
                    color = GoldBright,
                )
            }
            Spacer(Modifier.height(2.dp))
            Text(
                "Raised by ${invoice.issuer}. Owed by ${invoice.payer}.",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
            val day = LedgerWords.dateWords(invoice.createdAt)
            if (day.isNotBlank()) {
                Text(
                    "Raised on $day.",
                    style = MaterialTheme.typography.bodySmall,
                    color = VioletPale,
                )
            }
            Spacer(Modifier.height(2.dp))
            Text(
                LedgerWords.stateWords(invoice),
                style = MaterialTheme.typography.bodyMedium,
                color = GoldBright,
            )
            if (invoice.paid) {
                Text(
                    LedgerWords.paidWords(invoice),
                    style = MaterialTheme.typography.bodySmall,
                    color = VioletPale,
                )
                invoice.receiptRef?.let { receiptNote ->
                    Text(
                        "Note about the payment: $receiptNote",
                        style = MaterialTheme.typography.bodySmall,
                        color = VioletPale,
                    )
                }
            } else if (invoice.wasPaidAt != null) {
                Text(
                    LedgerWords.wasPaidWords(invoice),
                    style = MaterialTheme.typography.bodySmall,
                    color = VioletPale,
                )
            }
            if (!invoice.paid && invoice.payer == myName) {
                Spacer(Modifier.height(8.dp))
                MacksieTextField(singleLine = false,
                    value = receipt,
                    onValueChange = { receipt = it },
                    label = "A note about the payment, if you want one",
                    modifier = Modifier.fillMaxWidth(),
                )
                Spacer(Modifier.height(8.dp))
                MacksieButton(onClick = { onPaid(invoice, receipt.trim()) }) {
                    Text("MARK PAID — THE MONEY WENT")
                }
            }
            if (invoice.paid && invoice.issuer == myName) {
                Spacer(Modifier.height(8.dp))
                MacksieSecondaryButton(onClick = { onUnpaid(invoice) }) {
                    Text("MARK UNPAID AGAIN")
                }
            }
        }
    }
}

/** The raising of an invoice: to a member, in words, with
 *  the amount in free words, under my own name or one of my
 *  houses, and — when it came from one — tied to one of my
 *  work posts. */
@Composable
private fun RaiseInvoiceForm(
    houses: List<House>,
    myPosts: List<WorkPost>,
    onRaise: (payer: String, memo: String, amount: String, houseId: String?, postId: String?) -> Unit,
) {
    var payer by remember { mutableStateOf("") }
    var memo by remember { mutableStateOf("") }
    var amount by remember { mutableStateOf("") }
    var houseId by remember { mutableStateOf<String?>(null) }
    var postId by remember { mutableStateOf<String?>(null) }
    Column(modifier = Modifier.fillMaxWidth()) {
        Text(
            "Raise an invoice. Say who owes, what it is for, and the amount in your own words. " +
                "They mark it paid when the money has gone.",
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        Spacer(Modifier.height(12.dp))
        MacksieTextField(
            value = payer,
            onValueChange = { payer = it },
            label = "The member who owes",
            modifier = Modifier.fillMaxWidth(),
            singleLine = true,
        )
        Spacer(Modifier.height(8.dp))
        MacksieTextField(singleLine = false,
            value = memo,
            onValueChange = { if (it.length <= 200) memo = it },
            label = "What it is for (${memo.length} of 200)",
            modifier = Modifier.fillMaxWidth(),
            minLines = 2,
        )
        Spacer(Modifier.height(8.dp))
        MacksieTextField(
            value = amount,
            onValueChange = { if (it.length <= 80) amount = it },
            label = "The amount, in your own words",
            modifier = Modifier.fillMaxWidth(),
            singleLine = true,
        )
        if (houses.isNotEmpty()) {
            Spacer(Modifier.height(12.dp))
            Text(
                "UNDER WHOSE NAME",
                style = MaterialTheme.typography.bodySmall,
                color = GoldBright,
            )
            Spacer(Modifier.height(4.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                if (houseId == null) {
                    MacksieButton(onClick = { houseId = null }) { Text("MY OWN NAME") }
                } else {
                    MacksieSecondaryButton(onClick = { houseId = null }) { Text("MY OWN NAME") }
                }
                houses.forEach { house ->
                    if (houseId == house.id) {
                        MacksieButton(onClick = { houseId = house.id }) { Text(house.name) }
                    } else {
                        MacksieSecondaryButton(onClick = { houseId = house.id }) { Text(house.name) }
                    }
                }
            }
        }
        if (myPosts.isNotEmpty()) {
            Spacer(Modifier.height(12.dp))
            Text(
                "FROM A WORK POST OF MINE, IF IT CAME FROM ONE",
                style = MaterialTheme.typography.bodySmall,
                color = GoldBright,
            )
            Spacer(Modifier.height(4.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                if (postId == null) {
                    MacksieButton(onClick = { postId = null }) { Text("NO POST") }
                } else {
                    MacksieSecondaryButton(onClick = { postId = null }) { Text("NO POST") }
                }
            }
            myPosts.forEach { post ->
                Spacer(Modifier.height(4.dp))
                if (postId == post.id) {
                    MacksieButton(onClick = { postId = post.id }) { Text(post.title) }
                } else {
                    MacksieSecondaryButton(onClick = { postId = post.id }) { Text(post.title) }
                }
            }
        }
        Spacer(Modifier.height(16.dp))
        MacksieButton(
            onClick = { onRaise(payer.trim(), memo.trim(), amount.trim(), houseId, postId) },
            enabled = payer.isNotBlank() && memo.isNotBlank(),
        ) { Text("RAISE THIS INVOICE") }
    }
}
