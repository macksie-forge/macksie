package com.macksie.app.ui.shop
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
import com.macksie.app.data.MemberRepository
import com.macksie.app.shop.ShopAnnouncement
import com.macksie.app.shop.ShopKeeping
import com.macksie.app.shop.ShopListing
import com.macksie.app.shop.ShopOrder
import com.macksie.app.shop.ShopOrders
import com.macksie.app.shop.ShopRepository
import com.macksie.app.shop.ShopView
import com.macksie.app.shop.ShopWords
import com.macksie.app.shop.ShopWire
import com.macksie.app.shop.TrollShopRepository
import com.macksie.app.troll.TrollRepository
import com.macksie.app.ui.theme.GoldBright
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.Starlight
import com.macksie.app.ui.theme.TabletPanel
import com.macksie.app.ui.theme.VioletPale
import kotlinx.coroutines.launch

private enum class ShopsFace { SHOPS, MINE, PULSE }

/**
 * THE SHOPS (space 31, sign ⤒) — PULSE.md §3: three faces
 * behind three big buttons, born under the design pass.
 * THE SHOPS: every open shop — the members' from the Core, the
 * trolls' from the entrance (masks marked ᚦ) — browsed together,
 * each listing priced in plain words with an ORDER button, and
 * FOLLOW / LET GO standing on every shop's face. MY SHOP: the
 * keeper's own face — the door, the sign, the listings, the
 * announcement composer, and the orders in both directions.
 * THE PULSE: the river — announcements from followed shops
 * only, newest first.
 *
 * A troll-key holder (no member session) reads the troll shops
 * and the public river, and keeps their OWN shop from MY SHOP:
 * every account holds a shop (PULSE.md §1). A troll's new or
 * changed wares are born held — they stand nowhere until the
 * Round Table places them, and the keeper's face shows the
 * Table's marks. Following and ordering stay a member's acts,
 * and asks on a troll's listings go by mail in v1.
 */
@Composable
fun ShopsScreen(
    shopRepository: ShopRepository,
    trollShopRepository: TrollShopRepository,
    memberRepository: MemberRepository?,
    isMember: Boolean,
    trollKeyName: String?,
    onBack: () -> Unit,
    trollRepository: TrollRepository? = null,
) {
    val scope = rememberCoroutineScope()
    var face by remember { mutableStateOf(ShopsFace.SHOPS) }

    var memberShops by remember { mutableStateOf<List<ShopView>>(emptyList()) }
    var trollShops by remember { mutableStateOf<List<ShopView>>(emptyList()) }
    var follows by remember { mutableStateOf<Set<String>>(emptySet()) }
    var keeping by remember { mutableStateOf<ShopKeeping?>(null) }
    var trollKeeping by remember { mutableStateOf<ShopKeeping?>(null) }
    var orders by remember { mutableStateOf<ShopOrders?>(null) }
    var pulse by remember { mutableStateOf<List<ShopAnnouncement>>(emptyList()) }
    var loaded by remember { mutableStateOf(false) }
    var note by remember { mutableStateOf<String?>(null) }

    fun loadAll() {
        scope.launch {
            if (isMember) {
                runCatching { shopRepository.shops() }
                    .onSuccess { memberShops = it }
                    .onFailure { note = it.message }
                runCatching {
                    memberRepository?.meFacts()
                }.getOrNull()?.let { facts ->
                    follows = facts.pulseFollows.toSet()
                    keeping = facts.shop
                }
                runCatching { shopRepository.mine() }
                    .onSuccess { orders = it }
                val corePulse = runCatching { shopRepository.pulse() }
                    .getOrDefault(emptyList())
                val entrancePulse = runCatching { trollShopRepository.pulse() }
                    .getOrDefault(emptyList())
                pulse = ShopWire.mergePulse(corePulse, entrancePulse, follows)
            }
            runCatching { trollShopRepository.shops() }
                .onSuccess { trollShops = it }
                .onFailure { if (note == null) note = it.message }
            if (!isMember) {
                pulse = runCatching { trollShopRepository.pulse() }
                    .getOrDefault(emptyList())
                    .sortedByDescending { it.atSort }
                if (trollRepository != null && trollKeyName != null) {
                    runCatching { trollRepository.me() }
                        .onSuccess { trollKeeping = it.shop }
                        .onFailure { if (note == null) note = it.message }
                }
            }
            loaded = true
        }
    }
    LaunchedEffect(Unit) { loadAll() }

    fun toggleFollow(view: ShopView) {
        val name = ShopWords.followName(view.owner, view.troll)
        val next = if (name in follows) follows - name else follows + name
        follows = next
        scope.launch {
            runCatching { shopRepository.saveFollows(next.toList()) }.fold(
                onSuccess = {
                    note = if (name in next) {
                        "You follow ${view.sign.ifBlank { view.owner }}. Their announcements will stand in your Pulse."
                    } else {
                        "You let go of ${view.sign.ifBlank { view.owner }}."
                    }
                    loadAll()
                },
                onFailure = {
                    follows = if (name in next) next - name else next + name
                    note = it.message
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
        Text("⤒ THE SHOPS", style = MaterialTheme.typography.titleLarge, color = GoldPale)
        Spacer(Modifier.height(8.dp))
        Text(
            if (isMember) {
                "Every open shop in the kingdom, the keeper's own face, and the Pulse — " +
                    "the river of announcements from the shops you follow."
            } else {
                "You hold the troll key${trollKeyName?.let { ", as $it" } ?: ""}, not a member's session. " +
                    "The troll shops and the public river stand open to read, and your own shop " +
                    "stands at MY SHOP — the Table places a troll's new wares before they show. " +
                    "Following and ordering are a member's acts."
            },
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        Spacer(Modifier.height(16.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            MacksieButton(onClick = { face = ShopsFace.SHOPS }) { Text("THE SHOPS") }
            MacksieButton(onClick = { face = ShopsFace.PULSE }) { Text("THE PULSE") }
            if (isMember || trollKeyName != null) {
                MacksieButton(onClick = { face = ShopsFace.MINE }) { Text("MY SHOP") }
            }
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
            when (face) {
                ShopsFace.SHOPS -> shopsFace(
                    memberShops = memberShops,
                    trollShops = trollShops,
                    follows = follows,
                    isMember = isMember,
                    loaded = loaded,
                    onToggleFollow = { toggleFollow(it) },
                    onOrder = { view, listing, words ->
                        scope.launch {
                            runCatching { shopRepository.order(view.owner, listing.id, words) }.fold(
                                onSuccess = {
                                    note = "Your ask stands with ${view.sign.ifBlank { view.owner }}. " +
                                        "Payment is between you and the keeper, directly — the kingdom never touches the money."
                                    loadAll()
                                },
                                onFailure = { note = it.message },
                            )
                        }
                    },
                )
                ShopsFace.PULSE -> pulseFace(pulse = pulse, isMember = isMember, loaded = loaded)
                ShopsFace.MINE -> if (!isMember && trollKeyName != null && trollRepository != null) {
                    trollMineFace(
                        keeping = trollKeeping,
                        onSaveKeeping = { next ->
                            scope.launch {
                                runCatching { trollRepository.setShop(next) }.fold(
                                    onSuccess = {
                                        note = "Your shop is set down. New and changed wares wait " +
                                            "for the Table's placement before they stand on the shelf."
                                        loadAll()
                                    },
                                    onFailure = { note = it.message },
                                )
                            }
                        },
                        onAnnounce = { title, words, listingId ->
                            scope.launch {
                                runCatching { trollRepository.announceToPulse(title, words, listingId) }.fold(
                                    onSuccess = {
                                        note = "Spoken — and held. When the Table places your word, " +
                                            "it flows in the public river."
                                    },
                                    onFailure = { note = it.message },
                                )
                            }
                        },
                    )
                } else if (isMember) {
                    mineFace(
                        keeping = keeping,
                        orders = orders,
                        onSaveKeeping = { next ->
                            scope.launch {
                                runCatching { shopRepository.saveShop(next) }.fold(
                                    onSuccess = { keeping = next; note = "Your shop stands as you set it." },
                                    onFailure = { note = it.message },
                                )
                            }
                        },
                        onAnnounce = { title, words, listingId ->
                            scope.launch {
                                runCatching { shopRepository.announce(title, words, listingId) }.fold(
                                    onSuccess = {
                                        note = "Spoken. It rides the river to your followers."
                                        loadAll()
                                    },
                                    onFailure = { note = it.message },
                                )
                            }
                        },
                        onAnswer = { order, answer ->
                            scope.launch {
                                runCatching { shopRepository.answerOrder(order.id, answer) }.fold(
                                    onSuccess = { answered ->
                                        note = when {
                                            answered?.printful != null ->
                                                "Answered. Your private note for this listing: ${answered.printful}"
                                            answer == "agreed" -> "Agreed. The ask stands in your book."
                                            answer == "declined" -> "Declined."
                                            else -> "Done."
                                        }
                                        loadAll()
                                    },
                                    onFailure = { note = it.message },
                                )
                            }
                        },
                    )
                }
            }
        }
    }
}

/** THE SHOPS face: member shops and troll shops browsed
 *  together, each with its follow switch and its shelf. */
private fun androidx.compose.foundation.lazy.LazyListScope.shopsFace(
    memberShops: List<ShopView>,
    trollShops: List<ShopView>,
    follows: Set<String>,
    isMember: Boolean,
    loaded: Boolean,
    onToggleFollow: (ShopView) -> Unit,
    onOrder: (ShopView, ShopListing, String) -> Unit,
) {
    val all = memberShops + trollShops
    if (all.isEmpty()) {
        item {
            Text(
                if (loaded) {
                    "No shop stands open just now. A keeper opens theirs from MY SHOP."
                } else {
                    "The shops are being read…"
                },
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
        }
        return
    }
    items(all, key = { (if (it.troll) "troll:" else "member:") + it.owner }) { view ->
        ShopCard(
            view = view,
            following = ShopWords.followName(view.owner, view.troll) in follows,
            isMember = isMember,
            onToggleFollow = { onToggleFollow(view) },
            onOrder = onOrder,
        )
    }
}

@Composable
private fun ShopCard(
    view: ShopView,
    following: Boolean,
    isMember: Boolean,
    onToggleFollow: () -> Unit,
    onOrder: (ShopView, ShopListing, String) -> Unit,
) {
    var ordering by remember(view.owner) { mutableStateOf<ShopListing?>(null) }
    var orderWords by remember(view.owner) { mutableStateOf("") }
    TabletPanel(modifier = Modifier.fillMaxWidth()) {
        Text(
            view.sign.ifBlank { "(no sign yet)" },
            style = MaterialTheme.typography.titleMedium,
            color = GoldBright,
        )
        Spacer(Modifier.height(2.dp))
        Text(
            if (view.troll) {
                "ᚦ ${view.owner} — a troll shop, read from the porch"
            } else {
                "Kept by ${view.owner}"
            } + if (view.open) "" else " · the shutter is down",
            style = MaterialTheme.typography.bodySmall,
            color = VioletPale,
        )
        if (isMember) {
            Spacer(Modifier.height(10.dp))
            if (following) {
                MacksieSecondaryButton(onClick = onToggleFollow) { Text("LET GO") }
            } else {
                MacksieButton(onClick = onToggleFollow) { Text("FOLLOW") }
            }
        }
        view.listings.forEach { listing ->
            Spacer(Modifier.height(12.dp))
            Text(listing.title, style = MaterialTheme.typography.bodyLarge, color = Starlight)
            if (listing.words.isNotBlank()) {
                Text(listing.words, style = MaterialTheme.typography.bodyMedium, color = VioletPale)
            }
            Text(
                ShopWords.priceWords(listing.priceCents) + " · " + when (listing.kind) {
                    "making" -> "a making — work the keeper does"
                    "print" -> "a print — fulfilled by the keeper's own print shop"
                    else -> "a thing"
                },
                style = MaterialTheme.typography.bodyMedium,
                color = GoldPale,
            )
            if (isMember && !view.troll && view.open) {
                Spacer(Modifier.height(6.dp))
                MacksieButton(onClick = { ordering = listing; orderWords = "" }) { Text("ORDER") }
            }
            if (isMember && view.troll) {
                Text(
                    "Asks on a troll's listings go by mail in this first season — no order rail stands between the houses yet.",
                    style = MaterialTheme.typography.bodySmall,
                    color = VioletPale,
                )
            }
        }
        val wanted = ordering
        if (wanted != null) {
            Spacer(Modifier.height(12.dp))
            MacksieTextField(singleLine = false,
                value = orderWords,
                onValueChange = { orderWords = it },
                label = "Your words with the ask",
                modifier = Modifier.fillMaxWidth(),
            )
            Spacer(Modifier.height(8.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                MacksieButton(
                    enabled = orderWords.isNotBlank(),
                    onClick = {
                        onOrder(view, wanted, orderWords.trim())
                        ordering = null
                    },
                ) { Text("ASK") }
                MacksieSecondaryButton(onClick = { ordering = null }) { Text("NOT NOW") }
            }
        }
    }
}

/** THE PULSE face: the river, newest first — followed shops
 *  only for a member; the public river, read-only, for a mask. */
private fun androidx.compose.foundation.lazy.LazyListScope.pulseFace(
    pulse: List<ShopAnnouncement>,
    isMember: Boolean,
    loaded: Boolean,
) {
    if (!isMember) {
        item {
            Text(
                "The public river: announcements the Table has placed, from every troll shop. " +
                    "A member's own Pulse runs only with the shops they follow.",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
        }
    }
    if (pulse.isEmpty()) {
        item {
            Text(
                if (loaded) {
                    if (isMember) {
                        "The river is quiet. Follow a shop and its announcements will stand here."
                    } else {
                        "The river is quiet just now."
                    }
                } else {
                    "The river is being read…"
                },
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
        }
        return
    }
    items(pulse, key = { it.shop + ":" + it.id + ":" + it.atSort }) { announcement ->
        TabletPanel(modifier = Modifier.fillMaxWidth()) {
            Text(
                announcement.title,
                style = MaterialTheme.typography.titleMedium,
                color = GoldBright,
            )
            if (announcement.words.isNotBlank()) {
                Spacer(Modifier.height(2.dp))
                Text(
                    announcement.words,
                    style = MaterialTheme.typography.bodyMedium,
                    color = Starlight,
                )
            }
            Spacer(Modifier.height(4.dp))
            Text(
                (if (announcement.troll) "ᚦ " else "") +
                    announcement.shop.removePrefix("troll:") +
                    (announcement.atText?.let { " · $it" } ?: ""),
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
        }
    }
}

/** MY SHOP face: the keeper's door, sign, listings, voice, and
 *  order books. Every change is a button; the whole keeping is
 *  saved whole, the Core's shape. */
private fun androidx.compose.foundation.lazy.LazyListScope.mineFace(
    keeping: ShopKeeping?,
    orders: ShopOrders?,
    onSaveKeeping: (ShopKeeping) -> Unit,
    onAnnounce: (String, String, String?) -> Unit,
    onAnswer: (ShopOrder, String) -> Unit,
) {
    item {
        KeeperPanel(keeping = keeping, onSaveKeeping = onSaveKeeping)
    }
    item {
        AnnouncePanel(keeping = keeping, onAnnounce = onAnnounce)
    }
    item {
        Text(
            "ASKS ON MY SHOP",
            style = MaterialTheme.typography.labelMedium,
            color = GoldPale,
        )
    }
    val inOrders = orders?.ordersIn.orEmpty()
    if (inOrders.isEmpty()) {
        item {
            Text(
                "No asks stand on your shop.",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
        }
    }
    items(inOrders, key = { "in:" + it.id }) { order ->
        OrderInCard(order = order, onAnswer = onAnswer)
    }
    item {
        Spacer(Modifier.height(8.dp))
        Text(
            "MY ASKS",
            style = MaterialTheme.typography.labelMedium,
            color = GoldPale,
        )
    }
    val outOrders = orders?.ordersOut.orEmpty()
    if (outOrders.isEmpty()) {
        item {
            Text(
                "You have asked for nothing yet. The ORDER button stands on every shelf in THE SHOPS.",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
        }
    }
    items(outOrders, key = { "out:" + it.id }) { order ->
        TabletPanel(modifier = Modifier.fillMaxWidth()) {
            Text(order.title, style = MaterialTheme.typography.bodyLarge, color = Starlight)
            Spacer(Modifier.height(2.dp))
            Text(
                "From ${order.shop} · ${ShopWords.priceWords(order.priceCents)}",
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
            if (order.words.isNotBlank()) {
                Text(
                    "Your words: ${order.words}",
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                )
            }
            Text(
                ShopWords.orderStateWords(order.state),
                style = MaterialTheme.typography.bodyMedium,
                color = GoldPale,
            )
        }
    }
}

@Composable
private fun KeeperPanel(
    keeping: ShopKeeping?,
    onSaveKeeping: (ShopKeeping) -> Unit,
) {
    var sign by remember(keeping?.sign) { mutableStateOf(keeping?.sign ?: "") }
    var listings by remember(keeping) {
        mutableStateOf(keeping?.listings ?: emptyList())
    }
    val open = keeping?.open ?: false
    TabletPanel(modifier = Modifier.fillMaxWidth()) {
        Text("MY SHOP", style = MaterialTheme.typography.titleMedium, color = GoldBright)
        Spacer(Modifier.height(8.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            if (open) {
                MacksieSecondaryButton(onClick = {
                    onSaveKeeping(ShopKeeping(sign, false, listings))
                }) { Text("SHUT THE DOOR") }
                Text(
                    "Your door stands open.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                    modifier = Modifier.padding(top = 10.dp),
                )
            } else {
                MacksieButton(onClick = {
                    onSaveKeeping(ShopKeeping(sign, true, listings))
                }) { Text("OPEN THE DOOR") }
                Text(
                    "Your door is shut. Your listings stay in the record, behind an honest shutter.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                    modifier = Modifier.padding(top = 10.dp),
                )
            }
        }
        Spacer(Modifier.height(12.dp))
        MacksieTextField(
            value = sign,
            onValueChange = { sign = it.take(60) },
            label = "The shop's sign",
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(12.dp))
        Text("THE SHELF", style = MaterialTheme.typography.labelMedium, color = GoldPale)
        listings.forEachIndexed { index, listing ->
            Spacer(Modifier.height(10.dp))
            ListingEditor(
                listing = listing,
                onChange = { changed ->
                    listings = listings.toMutableList().also { it[index] = changed }
                },
                onRemove = {
                    listings = listings.toMutableList().also { it.removeAt(index) }
                },
            )
        }
        Spacer(Modifier.height(12.dp))
        var newTitle by remember { mutableStateOf("") }
        var newWords by remember { mutableStateOf("") }
        var newPrice by remember { mutableStateOf("") }
        var newKind by remember { mutableStateOf("thing") }
        var newPrintful by remember { mutableStateOf("") }
        MacksieTextField(
            value = newTitle,
            onValueChange = { newTitle = it.take(80) },
            label = "A new listing's title",
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(6.dp))
        MacksieTextField(singleLine = false,
            value = newWords,
            onValueChange = { newWords = it.take(600) },
            label = "Its words",
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(6.dp))
        PriceField(value = newPrice, onValueChange = { newPrice = it })
        Spacer(Modifier.height(6.dp))
        KindButtons(kind = newKind, onKind = { newKind = it })
        if (newKind == "print") {
            Spacer(Modifier.height(6.dp))
            MacksieTextField(singleLine = false,
                value = newPrintful,
                onValueChange = { newPrintful = it.take(120) },
                label = "Only you see this — your print fulfillment note",
                modifier = Modifier.fillMaxWidth(),
            )
        }
        Spacer(Modifier.height(8.dp))
        MacksieButton(
            enabled = newTitle.isNotBlank() && listings.size < 33,
            onClick = {
                val made = ShopListing(
                    id = "l-" + System.currentTimeMillis().toString(36),
                    title = newTitle.trim(),
                    words = newWords.trim(),
                    priceCents = newPrice.filter { it.isDigit() }.toLongOrNull() ?: 0L,
                    kind = newKind,
                    printful = if (newKind == "print") newPrintful.trim().ifBlank { null } else null,
                )
                listings = listings + made
                newTitle = ""
                newWords = ""
                newPrice = ""
                newPrintful = ""
            },
        ) { Text("STAND IT ON THE SHELF") }
        Spacer(Modifier.height(12.dp))
        MacksieButton(
            onClick = { onSaveKeeping(ShopKeeping(sign.trim(), open, listings)) },
            modifier = Modifier.fillMaxWidth(),
        ) { Text("SAVE MY SHOP") }
        Text(
            "Saving sets the whole shop down at once — the Core keeps it whole or refuses it whole, in its own words.",
            style = MaterialTheme.typography.bodySmall,
            color = VioletPale,
        )
    }
}

@Composable
private fun ListingEditor(
    listing: ShopListing,
    onChange: (ShopListing) -> Unit,
    onRemove: () -> Unit,
) {
    Column(modifier = Modifier.fillMaxWidth()) {
        MacksieTextField(
            value = listing.title,
            onValueChange = { onChange(listing.copy(title = it.take(80))) },
            label = "Title",
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(6.dp))
        MacksieTextField(singleLine = false,
            value = listing.words,
            onValueChange = { onChange(listing.copy(words = it.take(600))) },
            label = "Words",
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(6.dp))
        PriceField(
            value = if (listing.priceCents == 0L) "" else listing.priceCents.toString(),
            onValueChange = { text ->
                onChange(listing.copy(priceCents = text.filter { it.isDigit() }.toLongOrNull() ?: 0L))
            },
        )
        Spacer(Modifier.height(6.dp))
        KindButtons(kind = listing.kind, onKind = { onChange(listing.copy(kind = it)) })
        if (listing.kind == "print") {
            Spacer(Modifier.height(6.dp))
            MacksieTextField(singleLine = false,
                value = listing.printful ?: "",
                onValueChange = { onChange(listing.copy(printful = it.take(120).ifBlank { null })) },
                label = "Only you see this — your print fulfillment note",
                modifier = Modifier.fillMaxWidth(),
            )
        }
        Spacer(Modifier.height(6.dp))
        MacksieSecondaryButton(onClick = onRemove) { Text("TAKE IT OFF THE SHELF") }
    }
}

/** A price as a cents field with its plain words beside it:
 *  empty (or 0) is a gift, and says so. */
@Composable
private fun PriceField(value: String, onValueChange: (String) -> Unit) {
    Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        MacksieTextField(
            value = value,
            onValueChange = { text -> onValueChange(text.filter { it.isDigit() }.take(12)) },
            label = "Price, in cents",
            singleLine = true,
            modifier = Modifier.weight(1f),
        )
        Text(
            ShopWords.priceWords(value.toLongOrNull() ?: 0L),
            style = MaterialTheme.typography.bodyLarge,
            color = GoldPale,
            modifier = Modifier.padding(top = 18.dp),
        )
    }
}

/** A listing's kind as three buttons — choices are buttons. */
@Composable
private fun KindButtons(kind: String, onKind: (String) -> Unit) {
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        listOf("thing" to "THING", "making" to "MAKING", "print" to "PRINT").forEach { (value, label) ->
            if (kind == value) {
                MacksieButton(onClick = { onKind(value) }) { Text(label) }
            } else {
                MacksieSecondaryButton(onClick = { onKind(value) }) { Text(label) }
            }
        }
    }
}

@Composable
private fun AnnouncePanel(
    keeping: ShopKeeping?,
    onAnnounce: (String, String, String?) -> Unit,
) {
    var title by remember { mutableStateOf("") }
    var words by remember { mutableStateOf("") }
    TabletPanel(modifier = Modifier.fillMaxWidth()) {
        Text(
            "SPEAK TO MY FOLLOWERS",
            style = MaterialTheme.typography.titleMedium,
            color = GoldBright,
        )
        Spacer(Modifier.height(4.dp))
        Text(
            "An announcement rides the river to exactly the members who follow your shop. Nobody else.",
            style = MaterialTheme.typography.bodySmall,
            color = VioletPale,
        )
        Spacer(Modifier.height(10.dp))
        MacksieTextField(
            value = title,
            onValueChange = { title = it.take(80) },
            label = "The announcement's title",
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(6.dp))
        MacksieTextField(singleLine = false,
            value = words,
            onValueChange = { words = it.take(600) },
            label = "Its words",
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(10.dp))
        MacksieButton(
            enabled = title.isNotBlank() && (keeping?.open == true),
            onClick = {
                onAnnounce(title.trim(), words.trim(), null)
                title = ""
                words = ""
            },
        ) { Text("SEND TO MY FOLLOWERS") }
        if (keeping?.open != true) {
            Spacer(Modifier.height(6.dp))
            Text(
                "Your door is shut — an announcement needs an open shop.",
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
        }
    }
}

/** MY SHOP for a mask: the troll keeper's face. The same shelf
 *  and sign as a member's, under the court's law — new or
 *  changed wares are born held, the Table's marks stand beside
 *  each ware, and there is no private print note (a troll's
 *  print kind is fulfilled by the keeper's own hands and mail).
 *  Asks arrive by mail in v1; the face says so. */
private fun androidx.compose.foundation.lazy.LazyListScope.trollMineFace(
    keeping: ShopKeeping?,
    onSaveKeeping: (ShopKeeping) -> Unit,
    onAnnounce: (String, String, String?) -> Unit,
) {
    item {
        TrollKeeperPanel(keeping = keeping, onSaveKeeping = onSaveKeeping)
    }
    item {
        TrollAnnouncePanel(onAnnounce = onAnnounce)
    }
    item {
        TabletPanel(modifier = Modifier.fillMaxWidth()) {
            Text("ASKS ON MY SHOP", style = MaterialTheme.typography.titleMedium, color = GoldBright)
            Spacer(Modifier.height(4.dp))
            Text(
                "Asks on a troll's listings go by mail in this first season — a buyer's letter " +
                    "lands in your box under the bridge. No order rail stands between the houses yet, " +
                    "and payment is always between the two of you, directly.",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
        }
    }
}

/** A troll listing's standing, in plain words with the Table's
 *  attribution where the court has ruled. */
private fun trollListingStateWords(listing: ShopListing): String = when (listing.state) {
    "placed" -> "Standing on the shelf" +
        (listing.placedBy?.let { " — placed by the $it" } ?: "")
    "refused" -> "Refused by the Table" +
        (listing.refusedBy?.let { " — refused by the $it" } ?: "") +
        ". It stands nowhere; mend it and set the shop down again."
    else -> "Waiting for the Table — a new or changed ware stands nowhere until it is placed."
}

@Composable
private fun TrollKeeperPanel(
    keeping: ShopKeeping?,
    onSaveKeeping: (ShopKeeping) -> Unit,
) {
    var sign by remember(keeping?.sign) { mutableStateOf(keeping?.sign ?: "") }
    var listings by remember(keeping) {
        mutableStateOf(keeping?.listings ?: emptyList())
    }
    val open = keeping?.open ?: false
    TabletPanel(modifier = Modifier.fillMaxWidth()) {
        Text("MY SHOP", style = MaterialTheme.typography.titleMedium, color = GoldBright)
        Spacer(Modifier.height(4.dp))
        Text(
            "Every account holds a shop — yours too. Set your sign and your shelf down whole; " +
                "the entrance keeps the Table's marks, so a ware you did not touch keeps its standing, " +
                "and a new or changed one waits for the Table before it shows.",
            style = MaterialTheme.typography.bodySmall,
            color = VioletPale,
        )
        Spacer(Modifier.height(8.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            if (open) {
                MacksieSecondaryButton(onClick = {
                    onSaveKeeping(ShopKeeping(sign, false, listings))
                }) { Text("SHUT THE DOOR") }
                Text(
                    "Your door stands open.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                    modifier = Modifier.padding(top = 10.dp),
                )
            } else {
                MacksieButton(onClick = {
                    onSaveKeeping(ShopKeeping(sign, true, listings))
                }) { Text("OPEN THE DOOR") }
                Text(
                    "Your door is shut. Your listings stay in the record, behind an honest shutter.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                    modifier = Modifier.padding(top = 10.dp),
                )
            }
        }
        Spacer(Modifier.height(12.dp))
        MacksieTextField(
            value = sign,
            onValueChange = { sign = it.take(40) },
            label = "The shop's sign",
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(12.dp))
        Text("THE SHELF", style = MaterialTheme.typography.labelMedium, color = GoldPale)
        listings.forEachIndexed { index, listing ->
            Spacer(Modifier.height(10.dp))
            TrollListingEditor(
                listing = listing,
                onChange = { changed ->
                    listings = listings.toMutableList().also { it[index] = changed }
                },
                onRemove = {
                    listings = listings.toMutableList().also { it.removeAt(index) }
                },
            )
        }
        Spacer(Modifier.height(12.dp))
        var newTitle by remember { mutableStateOf("") }
        var newWords by remember { mutableStateOf("") }
        var newPrice by remember { mutableStateOf("") }
        var newKind by remember { mutableStateOf("thing") }
        MacksieTextField(
            value = newTitle,
            onValueChange = { newTitle = it.take(80) },
            label = "A new listing's title",
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(6.dp))
        MacksieTextField(singleLine = false,
            value = newWords,
            onValueChange = { newWords = it.take(600) },
            label = "Its words",
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(6.dp))
        PriceField(value = newPrice, onValueChange = { newPrice = it })
        Spacer(Modifier.height(6.dp))
        KindButtons(kind = newKind, onKind = { newKind = it })
        Spacer(Modifier.height(8.dp))
        MacksieButton(
            enabled = newTitle.isNotBlank() && listings.size < 33,
            onClick = {
                val made = ShopListing(
                    id = "l-" + System.currentTimeMillis().toString(36),
                    title = newTitle.trim(),
                    words = newWords.trim(),
                    priceCents = newPrice.filter { it.isDigit() }.toLongOrNull() ?: 0L,
                    kind = newKind,
                )
                listings = listings + made
                newTitle = ""
                newWords = ""
                newPrice = ""
            },
        ) { Text("STAND IT ON THE SHELF") }
        Spacer(Modifier.height(12.dp))
        MacksieButton(
            onClick = { onSaveKeeping(ShopKeeping(sign.trim(), open, listings)) },
            modifier = Modifier.fillMaxWidth(),
        ) { Text("SAVE MY SHOP") }
        Text(
            "Saving sets the whole shop down at once — the entrance keeps it whole or refuses it whole, in its own words.",
            style = MaterialTheme.typography.bodySmall,
            color = VioletPale,
        )
    }
}

@Composable
private fun TrollListingEditor(
    listing: ShopListing,
    onChange: (ShopListing) -> Unit,
    onRemove: () -> Unit,
) {
    Column(modifier = Modifier.fillMaxWidth()) {
        MacksieTextField(
            value = listing.title,
            onValueChange = { onChange(listing.copy(title = it.take(80))) },
            label = "Title",
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(6.dp))
        MacksieTextField(singleLine = false,
            value = listing.words,
            onValueChange = { onChange(listing.copy(words = it.take(600))) },
            label = "Words",
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(6.dp))
        PriceField(
            value = if (listing.priceCents == 0L) "" else listing.priceCents.toString(),
            onValueChange = { text ->
                onChange(listing.copy(priceCents = text.filter { it.isDigit() }.toLongOrNull() ?: 0L))
            },
        )
        Spacer(Modifier.height(6.dp))
        KindButtons(kind = listing.kind, onKind = { onChange(listing.copy(kind = it)) })
        Spacer(Modifier.height(6.dp))
        Text(
            trollListingStateWords(listing),
            style = MaterialTheme.typography.bodySmall,
            color = GoldPale,
        )
        Spacer(Modifier.height(6.dp))
        MacksieSecondaryButton(onClick = onRemove) { Text("TAKE IT OFF THE SHELF") }
    }
}

@Composable
private fun TrollAnnouncePanel(
    onAnnounce: (String, String, String?) -> Unit,
) {
    var title by remember { mutableStateOf("") }
    var words by remember { mutableStateOf("") }
    TabletPanel(modifier = Modifier.fillMaxWidth()) {
        Text(
            "SPEAK ON THE PULSE",
            style = MaterialTheme.typography.titleMedium,
            color = GoldBright,
        )
        Spacer(Modifier.height(4.dp))
        Text(
            "Your word is born held. When the Table places it, it flows in the public river " +
                "and in the Pulse of the members who follow your shop.",
            style = MaterialTheme.typography.bodySmall,
            color = VioletPale,
        )
        Spacer(Modifier.height(10.dp))
        MacksieTextField(
            value = title,
            onValueChange = { title = it.take(80) },
            label = "The announcement's title",
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(6.dp))
        MacksieTextField(singleLine = false,
            value = words,
            onValueChange = { words = it.take(600) },
            label = "Its words",
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(10.dp))
        MacksieButton(
            enabled = title.isNotBlank(),
            onClick = {
                onAnnounce(title.trim(), words.trim(), null)
                title = ""
                words = ""
            },
        ) { Text("SPEAK") }
    }
}

@Composable
private fun OrderInCard(order: ShopOrder, onAnswer: (ShopOrder, String) -> Unit) {
    TabletPanel(modifier = Modifier.fillMaxWidth()) {
        Text(order.title, style = MaterialTheme.typography.bodyLarge, color = Starlight)
        Spacer(Modifier.height(2.dp))
        Text(
            "Asked by ${order.buyer} · ${ShopWords.priceWords(order.priceCents)}",
            style = MaterialTheme.typography.bodySmall,
            color = VioletPale,
        )
        if (order.words.isNotBlank()) {
            Text(
                "Their words: ${order.words}",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
        }
        Spacer(Modifier.height(6.dp))
        when (order.state) {
            "asked" -> Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                MacksieButton(onClick = { onAnswer(order, "agreed") }) { Text("AGREE") }
                MacksieSecondaryButton(onClick = { onAnswer(order, "declined") }) { Text("DECLINE") }
            }
            "agreed" -> {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    MacksieButton(onClick = { onAnswer(order, "done") }) { Text("DONE") }
                }
                Text(
                    "Agreed. Payment is between you and the buyer, directly — the kingdom never touches the money.",
                    style = MaterialTheme.typography.bodySmall,
                    color = VioletPale,
                )
            }
            else -> Text(
                ShopWords.orderStateWords(order.state),
                style = MaterialTheme.typography.bodyMedium,
                color = GoldPale,
            )
        }
    }
}
