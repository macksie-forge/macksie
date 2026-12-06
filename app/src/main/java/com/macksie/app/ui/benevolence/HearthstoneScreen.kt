package com.macksie.app.ui.benevolence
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
import androidx.compose.foundation.lazy.itemsIndexed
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
import com.macksie.app.benevolence.BenAct
import com.macksie.app.benevolence.BenBoard
import com.macksie.app.benevolence.BenBook
import com.macksie.app.benevolence.BenCard
import com.macksie.app.benevolence.BenGift
import com.macksie.app.benevolence.BenHearth
import com.macksie.app.benevolence.BenHearthRef
import com.macksie.app.benevolence.BenMineAct
import com.macksie.app.benevolence.BenPattern
import com.macksie.app.benevolence.BenPlace
import com.macksie.app.benevolence.BenStanding
import com.macksie.app.benevolence.BenevolenceRepository
import com.macksie.app.benevolence.BenevolenceWords
import com.macksie.app.benevolence.NearBoard
import com.macksie.app.benevolence.NearPlace
import com.macksie.app.boards.BoardsRepository
import com.macksie.app.nav.PlaceIndex
import com.macksie.app.ui.theme.GoldBright
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.TabletPanel
import com.macksie.app.ui.theme.VioletPale
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

private enum class HearthTab { HOME, BOARD, POST, HAND, BOOK, PATTERNS, HEARTHS }

/**
 * THE HEARTHSTONE (space 5, BENEVOLENCE.md §4 + §7 slice
 * B1): the Benevolence room's own home — my gifts standing
 * as cards, the place board, the composer, my hand, and the
 * Book. Every face explains itself in one plain sentence.
 *
 * Standing is a record of acts. It is not money and it is
 * not a rating, and no face here shows it as either.
 *
 * Family accounts have no Benevolence matching at all
 * (§5.5): the family version's space-5 face is a different
 * face and never opens this room. Where a family account
 * reaches a road anyway, the Core's family sentence stands
 * as this room's whole face, verbatim.
 */
@Composable
fun HearthstoneScreen(
    benevolenceRepository: BenevolenceRepository,
    boardsRepository: BoardsRepository?,
    myName: String,
    onOpenTalk: (other: String) -> Unit,
    onBack: () -> Unit,
    packStore: com.macksie.app.nav.PackStore? = null,
    gameRepository: com.macksie.app.game.GameRepository? = null,
) {
    val scope = rememberCoroutineScope()
    var tab by remember { mutableStateOf(HearthTab.HOME) }
    var places by remember { mutableStateOf<List<BenPlace>>(emptyList()) }
    var board by remember { mutableStateOf<BenBoard?>(null) }
    var gifts by remember { mutableStateOf<List<BenGift>?>(null) }
    var knownActs by remember { mutableStateOf<List<BenAct>>(emptyList()) }
    var mineActs by remember { mutableStateOf<List<BenMineAct>>(emptyList()) }
    var myBook by remember { mutableStateOf<BenBook?>(null) }
    var myStanding by remember { mutableStateOf<BenStanding?>(null) }
    var otherBook by remember { mutableStateOf<BenBook?>(null) }
    var allPatterns by remember { mutableStateOf<List<BenPattern>>(emptyList()) }
    var hearths by remember { mutableStateOf<List<BenHearth>>(emptyList()) }
    var selectedPlace by remember { mutableStateOf<String?>(null) }
    var loaded by remember { mutableStateOf(false) }
    var note by remember { mutableStateOf<String?>(null) }
    var familyRefusal by remember { mutableStateOf<String?>(null) }

    fun spokenFailure(error: Throwable) {
        val message = error.message ?: "The road is closed just now."
        if (message == BenevolenceWords.FAMILY_SENTENCE) {
            familyRefusal = message
        } else if (note == null) {
            note = message
        }
    }

    fun rememberAct(act: BenAct) {
        knownActs = listOf(act) + knownActs.filter { it.id != act.id }
    }

    fun loadAll() {
        scope.launch {
            runCatching { benevolenceRepository.boards() }
                .onSuccess { found ->
                    places = found
                    val wanted = selectedPlace
                        ?.let { name -> found.firstOrNull { it.place.equals(name, ignoreCase = true) } }
                        ?: found.firstOrNull()
                    wanted?.let { place ->
                        runCatching { benevolenceRepository.board(place.place) }
                            .onSuccess { read ->
                                board = read
                                selectedPlace = read.place
                            }
                            .onFailure { spokenFailure(it) }
                    }
                }
                .onFailure { spokenFailure(it) }
            runCatching { benevolenceRepository.patterns() }
                .onSuccess { allPatterns = it }
                .onFailure { spokenFailure(it) }
            runCatching { benevolenceRepository.hearths() }
                .onSuccess { hearths = it }
                .onFailure { spokenFailure(it) }
            runCatching { benevolenceRepository.gifts() }
                .onSuccess { gifts = it }
                .onFailure { spokenFailure(it) }
            if (myName.isNotBlank()) {
                runCatching { benevolenceRepository.book(myName) }
                    .onSuccess { myBook = it }
                    .onFailure { spokenFailure(it) }
                runCatching { benevolenceRepository.standing(myName) }
                    .onSuccess { myStanding = it }
                    .onFailure { spokenFailure(it) }
                runCatching { benevolenceRepository.mine() }
                    .onSuccess { mineActs = it.acts }
                    .onFailure { spokenFailure(it) }
            }
            loaded = true
        }
    }
    LaunchedEffect(Unit) { loadAll() }

    // THE NEAR BOARD (BENEVOLENCE.md §4.5 + §7-B4): no new
    // Core state at all. The suggestion is computed here, in
    // the app, from the member's own packs — for each standing
    // board place, the first carried pack whose own index
    // resolves it wins it. The Sentry law binds: the geography
    // is the member's own map packs, never any member's
    // location, and when no pack stands the board never speaks.
    var nearPlaces by remember { mutableStateOf<Map<String, NearPlace>>(emptyMap()) }
    LaunchedEffect(packStore, places) {
        val store = packStore ?: return@LaunchedEffect
        if (places.isEmpty()) return@LaunchedEffect
        val resolved = withContext(Dispatchers.IO) {
            val found = LinkedHashMap<String, NearPlace>()
            val indexCache = HashMap<String, PlaceIndex>()
            for (packId in store.installedIds()) {
                if (places.all { it.place in found }) break
                // A road we cannot name cannot be spoken.
                val packName = store.manifest(packId)?.optString("name")?.trim().orEmpty()
                if (packName.isBlank()) continue
                val index = indexCache[packId]
                    ?: runCatching { PlaceIndex.load(store.placesFile(packId)) }.getOrNull()
                        ?.also { indexCache[packId] = it }
                    ?: continue
                for (standing in places) {
                    if (standing.place in found) continue
                    val point = NearBoard.resolvePlace(
                        index.search(standing.place, null, 50),
                        standing.place,
                    ) ?: continue
                    found[standing.place] = NearPlace(packName, point)
                }
            }
            found
        }
        nearPlaces = resolved
    }

    // The Bloom's presence (§4.5): for the open board's place,
    // when a carried pack resolved it, read the Bloom's own
    // aggregate once per place per room visit. A flower IS the
    // k≥3 fact; below it the Bloom answers absence, and any
    // failure, no pack, or no resolution shows NOTHING — no
    // error line, no placeholder.
    var membersAboutByPlace by remember { mutableStateOf<Map<String, Boolean>>(emptyMap()) }
    LaunchedEffect(board?.place, nearPlaces, gameRepository) {
        val place = board?.place ?: return@LaunchedEffect
        if (place in membersAboutByPlace) return@LaunchedEffect
        val near = nearPlaces[place] ?: return@LaunchedEffect
        val repository = gameRepository ?: return@LaunchedEffect
        val about = runCatching {
            repository.bloomFlowers(near.point.lat, near.point.lon, NearBoard.BLOOM_LOOK_M)
        }.map { flowers -> NearBoard.membersAbout(flowers.size) }.getOrDefault(false)
        membersAboutByPlace = membersAboutByPlace + (place to about)
    }

    fun act(block: suspend () -> Unit, after: () -> Unit = {}) {
        scope.launch {
            runCatching { block() }.fold(
                onSuccess = { after() },
                onFailure = { error ->
                    if (error.message == BenevolenceWords.FAMILY_SENTENCE) {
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
            "ᛟ THE HEARTHSTONE",
            style = MaterialTheme.typography.titleLarge,
            color = GoldPale,
        )
        Spacer(Modifier.height(8.dp))
        Text(
            BenevolenceWords.HOME_SENTENCE,
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        Spacer(Modifier.height(16.dp))

        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            listOf(
                HearthTab.HOME to "THE ROOM",
                HearthTab.BOARD to "THE BOARD",
                HearthTab.POST to "POST A CARD",
                HearthTab.HAND to "MY HAND",
                HearthTab.BOOK to "THE BOOK",
                HearthTab.PATTERNS to "PATTERNS",
                HearthTab.HEARTHS to "HEARTHS",
            ).forEach { (face, label) ->
                if (tab == face) {
                    MacksieButton(onClick = { tab = face }) { Text(label) }
                } else {
                    MacksieSecondaryButton(onClick = { tab = face }) { Text(label) }
                }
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
            when (tab) {
                HearthTab.HOME -> homeFace(
                    gifts = gifts,
                    places = places,
                    nearPlaces = nearPlaces,
                    onLightGift = { gift, band ->
                        act({ benevolenceRepository.lightGift(gift.gift, selectedPlace, band) }) {
                            note = "Your gift stands on the board."
                            loadAll()
                        }
                    },
                    onRestGift = { gift ->
                        act({ benevolenceRepository.restGift(gift.gift) }) {
                            note = "Your gift is resting."
                            loadAll()
                        }
                    },
                    onBoard = { tab = HearthTab.BOARD },
                    onPlace = { place ->
                        selectedPlace = place
                        scope.launch {
                            runCatching { benevolenceRepository.board(place) }
                                .onSuccess { read ->
                                    board = read
                                    selectedPlace = read.place
                                }
                                .onFailure { spokenFailure(it) }
                        }
                        tab = HearthTab.BOARD
                    },
                    onPost = { tab = HearthTab.POST },
                    onHand = { tab = HearthTab.HAND },
                    onBook = { tab = HearthTab.BOOK },
                    onPatterns = { tab = HearthTab.PATTERNS },
                    onHearths = { tab = HearthTab.HEARTHS },
                )
                HearthTab.BOARD -> boardFace(
                    board = board,
                    places = places,
                    membersAbout = board?.place?.let { membersAboutByPlace[it] } == true,
                    onPlace = { place ->
                        selectedPlace = place
                        scope.launch {
                            runCatching { benevolenceRepository.board(place) }
                                .onSuccess { read ->
                                    board = read
                                    selectedPlace = read.place
                                }
                                .onFailure { spokenFailure(it) }
                        }
                    },
                    loaded = loaded,
                    myName = myName,
                    knownActs = knownActs,
                    onAnswer = { card ->
                        act({ rememberAct(benevolenceRepository.answer(card.id)) }) {
                            note = "You answered this card. The one who posted it can accept your answer."
                            loadAll()
                        }
                    },
                    onAccept = { card ->
                        scope.launch {
                            runCatching {
                                benevolenceRepository.accept(card.id, card.acceptedAct)
                            }.fold(
                                onSuccess = { answer ->
                                    rememberAct(answer.act)
                                    note = "Accepted. A Talk thread stands open for the two of you."
                                    loadAll()
                                },
                                onFailure = { error ->
                                    if (error.message == BenevolenceWords.FAMILY_SENTENCE) {
                                        familyRefusal = error.message
                                    } else {
                                        note = error.message
                                    }
                                },
                            )
                        }
                    },
                    onWithdraw = { card ->
                        act({ benevolenceRepository.withdraw(card.id) }) {
                            note = "Your card is withdrawn."
                            loadAll()
                        }
                    },
                    onOpenTalk = onOpenTalk,
                )
                HearthTab.POST -> postFace(
                    places = places,
                    myHearths = hearths.filter { it.steward == myName && it.state != "fallen" },
                    onPost = { kind, family, gift, title, words, band, place, days, hearthId, keepWords ->
                        scope.launch {
                            runCatching {
                                benevolenceRepository.createCard(
                                    kind, family, gift, title, words, band, place, days, hearthId,
                                )
                            }.fold(
                                onSuccess = {
                                    keepWords(false)
                                    note = "Your card stands on the board."
                                    tab = HearthTab.BOARD
                                    loadAll()
                                },
                                onFailure = { error ->
                                    // The Core's refusal, whole —
                                    // it is the teaching. Nothing
                                    // was written, and the words
                                    // stay in the form to fix.
                                    keepWords(true)
                                    if (error.message == BenevolenceWords.FAMILY_SENTENCE) {
                                        familyRefusal = error.message
                                    } else {
                                        note = (error.message ?: "The server said no.") +
                                            "\n" + BenevolenceWords.REFUSAL_KEEPS_WORDS
                                    }
                                },
                            )
                        }
                    },
                )
                HearthTab.HAND -> handFace(
                    cards = board?.cards.orEmpty(),
                    knownActs = knownActs,
                    mineActs = mineActs,
                    myName = myName,
                    onClose = { actRow, witness ->
                        scope.launch {
                            runCatching {
                                benevolenceRepository.close(actRow.id, witness)
                            }.fold(
                                onSuccess = { answer ->
                                    rememberAct(answer.act)
                                    note = if (answer.closePending) {
                                        "Your key has turned. " + BenevolenceWords.CLOSE_TRUTH
                                    } else {
                                        val rested = BenevolenceWords.restedMintNotes(answer.act)
                                            .map { it.words }.filter { it.isNotBlank() }
                                        if (rested.isEmpty()) {
                                            "The act is closed and stands in the Book."
                                        } else {
                                            "The act is closed and stands in the Book.\n" +
                                                rested.joinToString("\n")
                                        }
                                    }
                                    loadAll()
                                },
                                onFailure = { error ->
                                    if (error.message == BenevolenceWords.FAMILY_SENTENCE) {
                                        familyRefusal = error.message
                                    } else {
                                        note = error.message
                                    }
                                },
                            )
                        }
                    },
                    onOpenTalk = onOpenTalk,
                )
                HearthTab.BOOK -> bookFace(
                    myName = myName,
                    myBook = myBook,
                    myStanding = myStanding,
                    otherBook = otherBook,
                    onReadOther = { name ->
                        otherBook = null
                        act({ otherBook = benevolenceRepository.book(name) })
                    },
                    onMarkPattern = { actRow, patternNote, done ->
                        scope.launch {
                            runCatching {
                                benevolenceRepository.markPattern(actRow.id, patternNote)
                            }.fold(
                                onSuccess = {
                                    done(true)
                                    note = "Your pattern stands on the commons."
                                    loadAll()
                                },
                                onFailure = { error ->
                                    done(false)
                                    if (error.message == BenevolenceWords.FAMILY_SENTENCE) {
                                        familyRefusal = error.message
                                    } else {
                                        note = error.message
                                    }
                                },
                            )
                        }
                    },
                )
                HearthTab.PATTERNS -> patternsFace(patterns = allPatterns)
                HearthTab.HEARTHS -> hearthsFace(
                    hearths = hearths,
                    places = places,
                    myName = myName,
                    onWitness = { hearth ->
                        act({ benevolenceRepository.witnessHearth(hearth.id) }) {
                            note = "The hearth stands proven. Your visit was witnessed."
                            loadAll()
                        }
                    },
                    onFall = { hearth, reason ->
                        act({ benevolenceRepository.fallHearth(hearth.id, reason) }) {
                            note = "The hearth has fallen. Its cards have stopped; its history stays in the Book."
                            loadAll()
                        }
                    },
                    onRaise = { place, name, neighborhood, about ->
                        act({
                            benevolenceRepository.raiseHearth(place, name, neighborhood, about)
                        }) {
                            note = "Your hearth stands, unproven. Another member's witnessed visit will prove it."
                            loadAll()
                        }
                    },
                )
            }
        }
    }
}

/** THE ROOM'S HOME: my three gifts (§1.3) — each with its
 *  door answer, its rested/lit state, and its turn-outward
 *  and rest acts — then the doors. */
private fun androidx.compose.foundation.lazy.LazyListScope.homeFace(
    gifts: List<BenGift>?,
    places: List<BenPlace>,
    nearPlaces: Map<String, NearPlace> = emptyMap(),
    onLightGift: (BenGift, String) -> Unit = { _, _ -> },
    onRestGift: (BenGift) -> Unit = {},
    onBoard: () -> Unit,
    onPlace: (String) -> Unit,
    onPost: () -> Unit,
    onHand: () -> Unit,
    onBook: () -> Unit,
    onPatterns: () -> Unit,
    onHearths: () -> Unit = {},
) {
    item {
        Text(
            "MY GIFTS",
            style = MaterialTheme.typography.titleMedium,
            color = GoldPale,
        )
        Spacer(Modifier.height(4.dp))
        Text(
            "Your three gifts are the answers you gave at the door. Each one stands here as a card.",
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        Spacer(Modifier.height(4.dp))
        Text(
            BenevolenceWords.GIFTS_SENTENCE,
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        Spacer(Modifier.height(8.dp))
    }
    when {
        gifts == null -> item {
            Text(
                "Your gifts are being read…",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
        }
        gifts.isEmpty() -> item {
            Text(
                "No gifts stand yet. Your answers at the door found these boards.",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
        }
        else -> items(gifts, key = { "gift-" + it.gift }) { gift ->
            GiftCard(gift = gift, onLightGift = onLightGift, onRestGift = onRestGift)
        }
    }
    item {
        Spacer(Modifier.height(8.dp))
        Text(
            "THE DOORS",
            style = MaterialTheme.typography.titleMedium,
            color = GoldPale,
        )
        Spacer(Modifier.height(8.dp))
        Text(
            "THE PLACES",
            style = MaterialTheme.typography.titleMedium,
            color = GoldPale,
        )
        Spacer(Modifier.height(4.dp))
        Text(
            "Every place with a standing board. Tap a place to open its board.",
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        Spacer(Modifier.height(8.dp))
    }
    items(places, key = { "place-" + it.place }) { place ->
        Column(modifier = Modifier.fillMaxWidth()) {
            MacksieSecondaryButton(onClick = { onPlace(place.place) }) {
                Text("${place.place}: ${place.open} cards wait for an answer, ${place.cards} cards in all.")
            }
            // The Near Board's suggestion (§4.5): the Road
            // suggests, the member decides — tapping the row
            // above opens the board, and that IS standing
            // there. An unresolved place shows nothing.
            nearPlaces[place.place]?.let { near ->
                Spacer(Modifier.height(2.dp))
                Text(
                    NearBoard.suggestionWords(near.packName, place.place),
                    style = MaterialTheme.typography.bodySmall,
                    color = VioletPale,
                )
            }
            if (place.unmetNeeds > 0) {
                Spacer(Modifier.height(2.dp))
                Text(
                    BenevolenceWords.unmetWords(place.unmetNeeds),
                    style = MaterialTheme.typography.bodySmall,
                    color = GoldBright,
                )
            }
        }
    }
    item {
        MacksieButton(onClick = onBoard) { Text("THE BOARD") }
        Spacer(Modifier.height(8.dp))
        MacksieButton(onClick = onPost) { Text("POST A CARD") }
        Spacer(Modifier.height(8.dp))
        MacksieButton(onClick = onHand) { Text("MY HAND") }
        Spacer(Modifier.height(8.dp))
        MacksieButton(onClick = onBook) { Text("THE BOOK") }
        Spacer(Modifier.height(8.dp))
        MacksieButton(onClick = onPatterns) { Text("PATTERNS") }
        Spacer(Modifier.height(8.dp))
        MacksieButton(onClick = onHearths) { Text("HEARTHS") }
        Spacer(Modifier.height(16.dp))
        Text(
            BenevolenceWords.EMERGENCY_WORDS,
            style = MaterialTheme.typography.bodySmall,
            color = GoldBright,
        )
    }
}

/** One gift card (§1.3): its label, its plain gloss, my
 *  door answer when one stands, its rested/lit state, and
 *  — when rested with words — the band chips and the
 *  TURN OUTWARD act; when lit, the REST act. */
@Composable
private fun GiftCard(
    gift: BenGift,
    onLightGift: (BenGift, String) -> Unit,
    onRestGift: (BenGift) -> Unit,
) {
    var band by remember(gift.gift) { mutableStateOf("task") }
    val gloss = when (gift.gift) {
        "time" -> "the hours you have"
        "talent" -> "the skill in your hands"
        "treasure" -> "the things you can share"
        else -> ""
    }
    TabletPanel(modifier = Modifier.fillMaxWidth()) {
        Column(modifier = Modifier.fillMaxWidth().padding(12.dp)) {
            Text(
                gift.label,
                style = MaterialTheme.typography.titleMedium,
                color = GoldBright,
            )
            Spacer(Modifier.height(2.dp))
            Text(
                if (gloss.isNotBlank()) {
                    "${BenevolenceWords.giftWords(gift.gift)} — $gloss."
                } else {
                    BenevolenceWords.giftWords(gift.gift)
                },
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
            Spacer(Modifier.height(4.dp))
            val answer = gift.answer?.takeIf { it.isNotBlank() }
            if (answer != null) {
                Text(answer, style = MaterialTheme.typography.bodyMedium, color = VioletPale)
            } else {
                Text(
                    BenevolenceWords.GIFT_NO_WORDS_FACE,
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                )
            }
            Spacer(Modifier.height(4.dp))
            if (gift.state == "lit") {
                Text(
                    BenevolenceWords.giftLitWords(gift.card?.board ?: "the board"),
                    style = MaterialTheme.typography.bodySmall,
                    color = GoldBright,
                )
                Spacer(Modifier.height(8.dp))
                MacksieButton(onClick = { onRestGift(gift) }) { Text("REST THIS GIFT") }
            } else {
                Text(
                    BenevolenceWords.GIFT_RESTED_WORDS,
                    style = MaterialTheme.typography.bodySmall,
                    color = GoldBright,
                )
                if (answer != null) {
                    Spacer(Modifier.height(8.dp))
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        listOf("errand", "task", "day").forEach { option ->
                            if (band == option) {
                                MacksieButton(onClick = { band = option }) {
                                    Text(BenevolenceWords.bandWords(option))
                                }
                            } else {
                                MacksieSecondaryButton(onClick = { band = option }) {
                                    Text(BenevolenceWords.bandWords(option))
                                }
                            }
                        }
                    }
                    Spacer(Modifier.height(8.dp))
                    MacksieButton(onClick = { onLightGift(gift, band) }) { Text("TURN OUTWARD") }
                }
            }
        }
    }
}

/** THE BOARD: the place's cards in the Core's order, under
 *  the board's own printed words and emergency line — both
 *  carried by the board answer itself. */
private fun androidx.compose.foundation.lazy.LazyListScope.boardFace(
    board: BenBoard?,
    places: List<BenPlace> = emptyList(),
    membersAbout: Boolean = false,
    onPlace: (String) -> Unit = {},
    loaded: Boolean,
    myName: String,
    knownActs: List<BenAct>,
    onAnswer: (BenCard) -> Unit,
    onAccept: (BenCard) -> Unit,
    onWithdraw: (BenCard) -> Unit,
    onOpenTalk: (String) -> Unit,
) {
    if (board == null) {
        item {
            Text(
                if (loaded) "The board could not be read just now." else "The board is being read…",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
        }
        return
    }
    if (places.size > 1) {
        item {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                places.forEach { place ->
                    if (place.place == board.place) {
                        MacksieButton(onClick = { onPlace(place.place) }) { Text(place.place) }
                    } else {
                        MacksieSecondaryButton(onClick = { onPlace(place.place) }) { Text(place.place) }
                    }
                }
            }
            Spacer(Modifier.height(8.dp))
        }
    }
    item {
        Text(
            board.place.uppercase(),
            style = MaterialTheme.typography.titleMedium,
            color = GoldPale,
        )
        Spacer(Modifier.height(4.dp))
        if (board.words.isNotBlank()) {
            Text(board.words, style = MaterialTheme.typography.bodyMedium, color = VioletPale)
            Spacer(Modifier.height(4.dp))
        }
        if (board.emergency.isNotBlank()) {
            Text(board.emergency, style = MaterialTheme.typography.bodyMedium, color = GoldBright)
            Spacer(Modifier.height(8.dp))
        }
        // The Bloom's presence (§4.5): the aggregate's own
        // shape, or nothing at all — it never names, and
        // below its grain it does not speak.
        if (membersAbout) {
            Text(
                NearBoard.MEMBERS_ABOUT_WORDS,
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
            Spacer(Modifier.height(8.dp))
        }
    }
    if (board.cards.isEmpty()) {
        item {
            Text(
                "No cards stand on this board just now. Post the first card.",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
        }
    }
    items(board.cards, key = { "card-" + it.id }) { card ->
        CardRow(
            card = card,
            myName = myName,
            acceptedAct = knownActs.firstOrNull { it.cardId == card.id && it.state != "closed" }
                ?: knownActs.firstOrNull { it.cardId == card.id },
            onAnswer = { onAnswer(card) },
            onAccept = { onAccept(card) },
            onWithdraw = { onWithdraw(card) },
            onOpenTalk = onOpenTalk,
        )
    }
    if (board.composted.isNotEmpty()) {
        item {
            Spacer(Modifier.height(8.dp))
            Text(
                BenevolenceWords.unmetWords(board.composted.size),
                style = MaterialTheme.typography.titleMedium,
                color = GoldBright,
            )
            Spacer(Modifier.height(4.dp))
            Text(
                "These cards stood unfilled until their time ran out. The gap stays on the board, so the place can see what it still needs.",
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
        }
        items(board.composted, key = { "compost-" + it.id }) { card ->
            TabletPanel(modifier = Modifier.fillMaxWidth()) {
                Column(modifier = Modifier.fillMaxWidth().padding(12.dp)) {
                    Text(card.title, style = MaterialTheme.typography.titleMedium, color = GoldPale)
                    Spacer(Modifier.height(2.dp))
                    Text(
                        "${BenevolenceWords.kindWords(card.kind)} · ${card.family} · posted by ${card.author}.",
                        style = MaterialTheme.typography.bodySmall,
                        color = VioletPale,
                    )
                    card.hearth?.let { ref -> HearthLine(ref) }
                }
            }
        }
    }
}

/** PATTERNS: every pattern on the commons, newest first —
 *  how neighbours did it, written by the ones who did it. */
private fun androidx.compose.foundation.lazy.LazyListScope.patternsFace(
    patterns: List<BenPattern>,
) {
    item {
        Text(
            BenevolenceWords.PATTERNS_SENTENCE,
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
    }
    if (patterns.isEmpty()) {
        item {
            Text(
                "No patterns stand yet. When a neighbour marks a finished act and writes how they did it, the pattern stands here.",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
        }
    }
    items(patterns, key = { "pattern-" + it.id }) { pattern ->
        TabletPanel(modifier = Modifier.fillMaxWidth()) {
            Column(modifier = Modifier.fillMaxWidth().padding(12.dp)) {
                Text(pattern.title, style = MaterialTheme.typography.titleMedium, color = GoldPale)
                Spacer(Modifier.height(2.dp))
                Text(
                    "${pattern.family} · ${BenevolenceWords.bandWords(pattern.band)} · written by ${pattern.author}.",
                    style = MaterialTheme.typography.bodySmall,
                    color = VioletPale,
                )
                pattern.hearth?.let { ref -> HearthLine(ref) }
                if (pattern.note.isNotBlank()) {
                    Spacer(Modifier.height(2.dp))
                    Text(pattern.note, style = MaterialTheme.typography.bodyMedium, color = VioletPale)
                }
            }
        }
    }
}

/** HEARTHS (§6): the organisations standing on the place
 *  boards — each a named presence kept by a member-steward,
 *  UNPROVEN until another member's witnessed visit proves
 *  it, FALLEN when the Round Table marks it. Then the form
 *  to raise a new hearth. */
private fun androidx.compose.foundation.lazy.LazyListScope.hearthsFace(
    hearths: List<BenHearth>,
    places: List<BenPlace>,
    myName: String,
    onWitness: (BenHearth) -> Unit,
    onFall: (BenHearth, String) -> Unit,
    onRaise: (place: String?, name: String, neighborhood: String, about: String) -> Unit,
) {
    item {
        Text(
            "HEARTHS",
            style = MaterialTheme.typography.titleMedium,
            color = GoldPale,
        )
        Spacer(Modifier.height(4.dp))
        Text(
            BenevolenceWords.HEARTHS_SENTENCE,
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        Spacer(Modifier.height(4.dp))
        Text(
            BenevolenceWords.HEARTH_PROOF_WORDS,
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        Spacer(Modifier.height(8.dp))
    }
    if (hearths.isEmpty()) {
        item {
            Text(
                "No hearths stand yet. Raise the first one below.",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
        }
    }
    items(hearths, key = { "hearth-" + it.id }) { hearth ->
        HearthRow(
            hearth = hearth,
            myName = myName,
            onWitness = { onWitness(hearth) },
            onFall = { reason -> onFall(hearth, reason) },
        )
    }
    item {
        Spacer(Modifier.height(8.dp))
        RaiseHearthForm(places = places, onRaise = onRaise)
    }
}

/** One hearth: its name, its place and neighbourhood, the
 *  member who keeps it, its about words, and its state in
 *  plain words — with the witness act on an unproven hearth
 *  I do not keep, and the fall act, with its reason, on a
 *  hearth I do not keep. The Core's refusals are the
 *  backstop and are shown whole. */
@Composable
private fun HearthRow(
    hearth: BenHearth,
    myName: String,
    onWitness: () -> Unit,
    onFall: (String) -> Unit,
) {
    var showFall by remember(hearth.id) { mutableStateOf(false) }
    var reason by remember(hearth.id) { mutableStateOf("") }
    TabletPanel(modifier = Modifier.fillMaxWidth()) {
        Column(modifier = Modifier.fillMaxWidth().padding(12.dp)) {
            Text(hearth.name, style = MaterialTheme.typography.titleMedium, color = GoldPale)
            Spacer(Modifier.height(2.dp))
            Text(
                "${hearth.place} · ${hearth.neighborhood}",
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
            Text(
                "Kept by ${hearth.steward}.",
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
            if (hearth.about.isNotBlank()) {
                Spacer(Modifier.height(2.dp))
                Text(hearth.about, style = MaterialTheme.typography.bodyMedium, color = VioletPale)
            }
            Spacer(Modifier.height(4.dp))
            Text(
                BenevolenceWords.hearthStateWords(hearth),
                style = MaterialTheme.typography.bodySmall,
                color = GoldBright,
            )
            if (hearth.state == "fallen") {
                val by = hearth.fallenBy?.takeIf { it.isNotBlank() }
                if (by != null) {
                    Text(
                        "Marked fallen by $by, of the Round Table.",
                        style = MaterialTheme.typography.bodySmall,
                        color = VioletPale,
                    )
                }
                Text(
                    "Its cards have stopped. Its history stays readable, and anyone may raise this organisation again under a new steward.",
                    style = MaterialTheme.typography.bodySmall,
                    color = VioletPale,
                )
            }
            val raised = BenevolenceWords.dateWords(hearth.raisedAt)
            if (raised.isNotBlank()) {
                Text(
                    "Raised on $raised.",
                    style = MaterialTheme.typography.bodySmall,
                    color = VioletPale,
                )
            }
            if (hearth.state == "unproven" && hearth.steward != myName) {
                Spacer(Modifier.height(8.dp))
                MacksieButton(onClick = onWitness) { Text("WITNESS THE VISIT") }
            }
            if (hearth.state != "fallen" && hearth.steward != myName) {
                Spacer(Modifier.height(8.dp))
                if (!showFall) {
                    MacksieSecondaryButton(onClick = { showFall = true }) { Text("FALL THIS HEARTH") }
                } else {
                    Text(
                        "Only a seated member of the Round Table can mark a hearth fallen, and a hearth falls for a stated reason.",
                        style = MaterialTheme.typography.bodySmall,
                        color = VioletPale,
                    )
                    Spacer(Modifier.height(4.dp))
                    OutlinedTextField(
                        value = reason,
                        onValueChange = { reason = it },
                        label = { Text("Why this hearth falls") },
                        modifier = Modifier.fillMaxWidth(),
                        minLines = 2,
                    )
                    Spacer(Modifier.height(8.dp))
                    MacksieButton(
                        onClick = { onFall(reason.trim()) },
                        enabled = reason.isNotBlank(),
                    ) { Text("MARK THIS HEARTH FALLEN") }
                }
            }
        }
    }
}

/** RAISE A HEARTH: the place picker (the composer's own),
 *  then the hearth's name, its neighbourhood, and its
 *  about words — every field labelled in plain words. */
@Composable
private fun RaiseHearthForm(
    places: List<BenPlace>,
    onRaise: (place: String?, name: String, neighborhood: String, about: String) -> Unit,
) {
    var place by remember { mutableStateOf("") }
    var newPlace by remember { mutableStateOf("") }
    var name by remember { mutableStateOf("") }
    var neighborhood by remember { mutableStateOf("") }
    var about by remember { mutableStateOf("") }
    Column(modifier = Modifier.fillMaxWidth()) {
        Text(
            "RAISE A HEARTH",
            style = MaterialTheme.typography.titleMedium,
            color = GoldPale,
        )
        Spacer(Modifier.height(4.dp))
        Text(
            BenevolenceWords.RAISE_HEARTH_SENTENCE,
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        Spacer(Modifier.height(12.dp))
        Text("PLACE", style = MaterialTheme.typography.bodySmall, color = GoldBright)
        if (places.isNotEmpty()) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                places.forEach { standing ->
                    if (place == standing.place && newPlace.isBlank()) {
                        MacksieButton(onClick = { place = standing.place }) { Text(standing.place) }
                    } else {
                        MacksieSecondaryButton(onClick = { place = standing.place; newPlace = "" }) {
                            Text(standing.place)
                        }
                    }
                }
            }
            Spacer(Modifier.height(4.dp))
        }
        OutlinedTextField(
            value = newPlace,
            onValueChange = { newPlace = it },
            label = { Text("Or a new place's name") },
            modifier = Modifier.fillMaxWidth(),
            singleLine = true,
        )
        Spacer(Modifier.height(12.dp))
        OutlinedTextField(
            value = name,
            onValueChange = { name = it },
            label = { Text("The organisation's name") },
            modifier = Modifier.fillMaxWidth(),
            singleLine = true,
        )
        Spacer(Modifier.height(8.dp))
        OutlinedTextField(
            value = neighborhood,
            onValueChange = { neighborhood = it },
            label = { Text("Its neighbourhood") },
            modifier = Modifier.fillMaxWidth(),
            singleLine = true,
        )
        Spacer(Modifier.height(8.dp))
        OutlinedTextField(
            value = about,
            onValueChange = { about = it },
            label = { Text("What this organisation does") },
            modifier = Modifier.fillMaxWidth(),
            minLines = 3,
        )
        Spacer(Modifier.height(16.dp))
        MacksieButton(
            onClick = {
                val chosenPlace = newPlace.trim().ifBlank { place.ifBlank { null } }
                onRaise(chosenPlace, name.trim(), neighborhood.trim(), about.trim())
                name = ""
                neighborhood = ""
                about = ""
            },
            enabled = name.isNotBlank(),
        ) { Text("RAISE THIS HEARTH") }
    }
}

/** The hearth line on a card, act, or pattern row (§6):
 *  the card stands for its hearth, and while the hearth is
 *  unproven the word UNPROVEN stands in plain sight. A
 *  fallen hearth's name still reads on history rows. */
@Composable
private fun HearthLine(ref: BenHearthRef) {
    Text(
        "for ${ref.name}",
        style = MaterialTheme.typography.bodySmall,
        color = VioletPale,
    )
    if (ref.state == "unproven") {
        Text(
            "UNPROVEN",
            style = MaterialTheme.typography.bodySmall,
            color = GoldBright,
        )
    }
}

/** One card: its kind, family, gift and band in plain
 *  words, its risky label where the Core sets it (with the
 *  Core's never-certifies note, whole), and the acts that
 *  stand on it — answer, accept, withdraw, talk. */
@Composable
private fun CardRow(
    card: BenCard,
    myName: String,
    acceptedAct: BenAct?,
    onAnswer: () -> Unit,
    onAccept: () -> Unit,
    onWithdraw: () -> Unit,
    onOpenTalk: (String) -> Unit,
) {
    TabletPanel(modifier = Modifier.fillMaxWidth()) {
        Column(modifier = Modifier.fillMaxWidth().padding(12.dp)) {
            Text(
                BenevolenceWords.kindWords(card.kind),
                style = MaterialTheme.typography.bodySmall,
                color = GoldBright,
            )
            Spacer(Modifier.height(2.dp))
            Text(card.title, style = MaterialTheme.typography.titleMedium, color = GoldPale)
            if (card.words.isNotBlank()) {
                Spacer(Modifier.height(2.dp))
                Text(card.words, style = MaterialTheme.typography.bodyMedium, color = VioletPale)
            }
            Spacer(Modifier.height(2.dp))
            Text(
                "${card.family} · ${BenevolenceWords.giftWords(card.gift)} · ${BenevolenceWords.bandWords(card.band)}",
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
            Text(
                "Posted by ${card.author}.",
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
            card.hearth?.let { ref -> HearthLine(ref) }
            val day = BenevolenceWords.dateWords(card.createdAt)
            if (day.isNotBlank()) {
                Text("Posted on $day.", style = MaterialTheme.typography.bodySmall, color = VioletPale)
            }
            val standsUntil = BenevolenceWords.expiryWords(card)
            if (standsUntil.isNotBlank()) {
                Text(standsUntil, style = MaterialTheme.typography.bodySmall, color = VioletPale)
            }
            if (card.risky) {
                Spacer(Modifier.height(4.dp))
                Text(
                    "RISKY WORK",
                    style = MaterialTheme.typography.bodySmall,
                    color = GoldBright,
                )
                card.riskNote?.let { riskNote ->
                    Text(riskNote, style = MaterialTheme.typography.bodySmall, color = GoldBright)
                }
            }
            Spacer(Modifier.height(2.dp))
            Text(
                BenevolenceWords.cardStateWords(card),
                style = MaterialTheme.typography.bodySmall,
                color = GoldBright,
            )
            Spacer(Modifier.height(8.dp))
            when {
                card.author != myName && (card.state == "open" || card.state == "answered") ->
                    MacksieButton(onClick = onAnswer) { Text("ANSWER THIS CARD") }
                card.author == myName && card.state == "answered" ->
                    MacksieButton(onClick = onAccept) { Text("ACCEPT THE ANSWER") }
            }
            if (card.author == myName &&
                (card.state == "open" || card.state == "answered" || card.state == "accepted")
            ) {
                MacksieSecondaryButton(onClick = onWithdraw) { Text("WITHDRAW MY CARD") }
            }
            val partner = BenevolenceWords.talkPartner(acceptedAct?.talkThreadId, myName)
            if (card.state == "accepted" && partner != null) {
                Spacer(Modifier.height(8.dp))
                MacksieButton(onClick = { onOpenTalk(partner) }) { Text("OPEN THE TALK") }
            }
        }
    }
}

/** THE COMPOSER: pickers, not free text, where a choice
 *  exists — kind, family (with its plain gloss), gift, and
 *  band — then the title and the words, each counted. */
private fun androidx.compose.foundation.lazy.LazyListScope.postFace(
    places: List<BenPlace> = emptyList(),
    myHearths: List<BenHearth> = emptyList(),
    onPost: (kind: String, family: String, gift: String, title: String, words: String, band: String, place: String?, days: Int?, hearthId: String?, keepWords: (Boolean) -> Unit) -> Unit,
) {
    item { PostCardForm(places = places, myHearths = myHearths, onPost = onPost) }
}

@Composable
private fun PostCardForm(
    places: List<BenPlace> = emptyList(),
    myHearths: List<BenHearth> = emptyList(),
    onPost: (kind: String, family: String, gift: String, title: String, words: String, band: String, place: String?, days: Int?, hearthId: String?, keepWords: (Boolean) -> Unit) -> Unit,
) {
    var kind by remember { mutableStateOf("offer") }
    var hearthId by remember { mutableStateOf<String?>(null) }
    val chosenHearth = myHearths.firstOrNull { it.id == hearthId }
    var place by remember { mutableStateOf("") }
    var newPlace by remember { mutableStateOf("") }
    var daysText by remember { mutableStateOf("33") }
    var family by remember { mutableStateOf("WHEELS") }
    var gift by remember { mutableStateOf("time") }
    var band by remember { mutableStateOf("errand") }
    var title by remember { mutableStateOf("") }
    var words by remember { mutableStateOf("") }
    Column(modifier = Modifier.fillMaxWidth()) {
        Text(
            "Post a card. Say what you have, or what you need, in plain words. " +
                "No home address and no phone number goes on a card — those move in Talk, after an answer is accepted.",
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        Spacer(Modifier.height(12.dp))
        Text("KIND", style = MaterialTheme.typography.bodySmall, color = GoldBright)
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            listOf("offer", "ask").forEach { option ->
                if (kind == option) {
                    MacksieButton(onClick = { kind = option }) { Text(BenevolenceWords.kindWords(option)) }
                } else {
                    MacksieSecondaryButton(onClick = { kind = option }) {
                        Text(BenevolenceWords.kindWords(option))
                    }
                }
            }
        }
        Spacer(Modifier.height(12.dp))
        Text("FAMILY", style = MaterialTheme.typography.bodySmall, color = GoldBright)
        BenevolenceWords.FAMILIES.chunked(3).forEach { rowFamilies ->
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                rowFamilies.forEach { (name, _) ->
                    if (family == name) {
                        MacksieButton(onClick = { family = name }) { Text(name) }
                    } else {
                        MacksieSecondaryButton(onClick = { family = name }) { Text(name) }
                    }
                }
            }
            Spacer(Modifier.height(4.dp))
        }
        Text(
            BenevolenceWords.FAMILIES.firstOrNull { it.first == family }?.second ?: "",
            style = MaterialTheme.typography.bodySmall,
            color = VioletPale,
        )
        Spacer(Modifier.height(12.dp))
        Text("GIFT", style = MaterialTheme.typography.bodySmall, color = GoldBright)
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            listOf("time", "talent", "treasure").forEach { option ->
                if (gift == option) {
                    MacksieButton(onClick = { gift = option }) { Text(BenevolenceWords.giftWords(option)) }
                } else {
                    MacksieSecondaryButton(onClick = { gift = option }) {
                        Text(BenevolenceWords.giftWords(option))
                    }
                }
            }
        }
        Spacer(Modifier.height(12.dp))
        Text("HOW BIG IS IT", style = MaterialTheme.typography.bodySmall, color = GoldBright)
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            listOf("errand", "task", "day").forEach { option ->
                if (band == option) {
                    MacksieButton(onClick = { band = option }) { Text(BenevolenceWords.bandWords(option)) }
                } else {
                    MacksieSecondaryButton(onClick = { band = option }) {
                        Text(BenevolenceWords.bandWords(option))
                    }
                }
            }
        }
        Text(
            BenevolenceWords.bandCloseWords(band),
            style = MaterialTheme.typography.bodySmall,
            color = VioletPale,
        )
        if (myHearths.isNotEmpty()) {
            Spacer(Modifier.height(12.dp))
            Text("FOR A HEARTH", style = MaterialTheme.typography.bodySmall, color = GoldBright)
            Text(
                "Post this card for yourself, or for a hearth you keep. A hearth's card wears the hearth's name, with you as its contact.",
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
            Spacer(Modifier.height(4.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                if (hearthId == null) {
                    MacksieButton(onClick = { hearthId = null }) { Text("FOR MYSELF") }
                } else {
                    MacksieSecondaryButton(onClick = { hearthId = null }) { Text("FOR MYSELF") }
                }
                myHearths.forEach { hearth ->
                    if (hearthId == hearth.id) {
                        MacksieButton(onClick = { hearthId = hearth.id }) { Text(hearth.name) }
                    } else {
                        MacksieSecondaryButton(onClick = { hearthId = hearth.id }) { Text(hearth.name) }
                    }
                }
            }
            if (chosenHearth != null && chosenHearth.state == "unproven") {
                Spacer(Modifier.height(4.dp))
                Text(
                    "This hearth is UNPROVEN. Its cards say so, in plain sight, until a visit is witnessed.",
                    style = MaterialTheme.typography.bodySmall,
                    color = GoldBright,
                )
            }
        }
        Spacer(Modifier.height(12.dp))
        Text("PLACE", style = MaterialTheme.typography.bodySmall, color = GoldBright)
        if (chosenHearth != null) {
            Text(
                "This card stands on the ${chosenHearth.place} board — a hearth's cards stand on its own place board.",
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
        } else if (places.isNotEmpty()) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                places.forEach { standing ->
                    if (place == standing.place && newPlace.isBlank()) {
                        MacksieButton(onClick = { place = standing.place }) { Text(standing.place) }
                    } else {
                        MacksieSecondaryButton(onClick = { place = standing.place; newPlace = "" }) {
                            Text(standing.place)
                        }
                    }
                }
            }
            Spacer(Modifier.height(4.dp))
        }
        if (chosenHearth == null) {
            OutlinedTextField(
                value = newPlace,
                onValueChange = { newPlace = it },
                label = { Text("Or a new place's name") },
                modifier = Modifier.fillMaxWidth(),
                singleLine = true,
            )
            Spacer(Modifier.height(4.dp))
            Text(
                BenevolenceWords.NEW_PLACE_WORDS,
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
        }
        Spacer(Modifier.height(12.dp))
        Text("DAYS IT STANDS", style = MaterialTheme.typography.bodySmall, color = GoldBright)
        OutlinedTextField(
            value = daysText,
            onValueChange = { daysText = it.filter { ch -> ch.isDigit() }.take(3) },
            label = { Text("How many days this card stands") },
            modifier = Modifier.fillMaxWidth(),
            singleLine = true,
        )
        Text(
            "A card stands for 1 to 365 days. It starts at 33.",
            style = MaterialTheme.typography.bodySmall,
            color = VioletPale,
        )
        Spacer(Modifier.height(12.dp))
        OutlinedTextField(
            value = title,
            onValueChange = { if (it.length <= 80) title = it },
            label = { Text("The card, in a few words (${title.length} of 80)") },
            modifier = Modifier.fillMaxWidth(),
            singleLine = true,
        )
        Spacer(Modifier.height(8.dp))
        OutlinedTextField(
            value = words,
            onValueChange = { if (it.length <= 2000) words = it },
            label = { Text("More words, if it needs them (${words.length} of 2000)") },
            modifier = Modifier.fillMaxWidth(),
            minLines = 3,
        )
        Spacer(Modifier.height(16.dp))
        MacksieButton(
            onClick = {
                val chosenPlace = chosenHearth?.place
                    ?: newPlace.trim().ifBlank { place.ifBlank { null } }
                onPost(
                    kind, family, gift, title.trim(), words.trim(), band,
                    chosenPlace, daysText.toIntOrNull(), chosenHearth?.id,
                ) { refused ->
                    if (!refused) {
                        title = ""
                        words = ""
                    }
                }
            },
            enabled = title.isNotBlank(),
        ) { Text("POST THIS CARD") }
    }
}

/** MY HAND: my acts in flight, as helper and as receiver,
 *  and the close that waits for my key. */
private fun androidx.compose.foundation.lazy.LazyListScope.handFace(
    cards: List<BenCard>,
    knownActs: List<BenAct>,
    mineActs: List<BenMineAct>,
    myName: String,
    onClose: (BenAct, String?) -> Unit,
    onOpenTalk: (String) -> Unit,
) {
    item {
        Text(
            "Your acts in flight: help you are giving, help you are receiving, and closes that wait for you.",
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        Spacer(Modifier.height(4.dp))
        Text(
            BenevolenceWords.CLOSE_TRUTH,
            style = MaterialTheme.typography.bodyMedium,
            color = GoldBright,
        )
    }
    val hand = BenevolenceWords.myHand(cards, knownActs, myName, mineActs)
    if (hand.isEmpty()) {
        item {
            Text(
                "No acts stand in your hand just now. Answer a card, or accept an answer to yours, and the act stands here.",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
        }
    }
    items(hand, key = { "act-" + it.id }) { act ->
        ActRow(
            act = act,
            myName = myName,
            onClose = onClose,
            onOpenTalk = onOpenTalk,
        )
    }
    val myCards = cards.filter { it.author == myName && it.state != "closed" && it.state != "withdrawn" }
    if (myCards.isNotEmpty()) {
        item {
            Spacer(Modifier.height(8.dp))
            Text(
                "MY CARDS",
                style = MaterialTheme.typography.titleMedium,
                color = GoldPale,
            )
            Spacer(Modifier.height(4.dp))
            Text(
                "The cards you posted that still stand. Their state is on the board.",
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
        }
        items(myCards, key = { "hand-card-" + it.id }) { card ->
            TabletPanel(modifier = Modifier.fillMaxWidth()) {
                Column(modifier = Modifier.fillMaxWidth().padding(12.dp)) {
                    Text(card.title, style = MaterialTheme.typography.titleMedium, color = GoldPale)
                    Spacer(Modifier.height(2.dp))
                    card.hearth?.let { ref -> HearthLine(ref) }
                    Text(
                        BenevolenceWords.cardStateWords(card),
                        style = MaterialTheme.typography.bodySmall,
                        color = VioletPale,
                    )
                }
            }
        }
    }
}

/** One act in my hand: who helps whom, its state, the Talk
 *  door where a thread stands, and my close key — with the
 *  witness step, in plain words, on any act — a witness may stand on any close (§3.2). */
@Composable
private fun ActRow(
    act: BenAct,
    myName: String,
    onClose: (BenAct, String?) -> Unit,
    onOpenTalk: (String) -> Unit,
) {
    var witness by remember(act.id) { mutableStateOf("") }
    TabletPanel(modifier = Modifier.fillMaxWidth()) {
        Column(modifier = Modifier.fillMaxWidth().padding(12.dp)) {
            Text(act.title, style = MaterialTheme.typography.titleMedium, color = GoldPale)
            Spacer(Modifier.height(2.dp))
            Text(
                "${act.family} · ${BenevolenceWords.bandWords(act.band)}",
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
            act.hearth?.let { ref -> HearthLine(ref) }
            if (act.helper.isNotBlank() && act.receiver.isNotBlank()) {
                Text(
                    "${act.helper} helps ${act.receiver}.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                )
            }
            Text(
                BenevolenceWords.actStateWords(act, myName),
                style = MaterialTheme.typography.bodySmall,
                color = GoldBright,
            )
            val thirdKey = BenevolenceWords.thirdKeyWords(act)
            if (thirdKey.isNotBlank()) {
                Text(thirdKey, style = MaterialTheme.typography.bodySmall, color = VioletPale)
            }
            val partner = BenevolenceWords.talkPartner(act.talkThreadId, myName)
            if (partner != null) {
                Spacer(Modifier.height(8.dp))
                MacksieButton(onClick = { onOpenTalk(partner) }) { Text("OPEN THE TALK") }
            }
            val iAmParty = myName == act.helper || myName == act.receiver
            if (act.state != "closed" && iAmParty) {
                Spacer(Modifier.height(8.dp))
                if (act.band == "day") {
                    Text(
                        "This is a day's work. It needs a third key. Name a witness who was there, " +
                            "or leave the name empty and close as the pair — the record says which form it took.",
                        style = MaterialTheme.typography.bodySmall,
                        color = VioletPale,
                    )
                } else {
                    Text(
                        BenevolenceWords.WITNESS_ANY_WORDS,
                        style = MaterialTheme.typography.bodySmall,
                        color = VioletPale,
                    )
                }
                Spacer(Modifier.height(4.dp))
                OutlinedTextField(
                    value = witness,
                    onValueChange = { witness = it },
                    label = { Text("The witness who was there, if you name one") },
                    modifier = Modifier.fillMaxWidth(),
                    singleLine = true,
                )
                Spacer(Modifier.height(8.dp))
                MacksieButton(
                    onClick = { onClose(act, witness.trim().ifBlank { null }) },
                ) {
                    Text(
                        if (act.state == "close_pending" && act.closePendingBy != myName) {
                            "CLOSE IT TOO"
                        } else {
                            "SAY THIS HELP IS DONE"
                        },
                    )
                }
            }
        }
    }
}

/** THE BOOK: closed acts — mine, and any member's by name —
 *  as a list of acts, and my Standing as lit stones with
 *  the plain truth beside them. */
private fun androidx.compose.foundation.lazy.LazyListScope.bookFace(
    myName: String,
    myBook: BenBook?,
    myStanding: BenStanding?,
    otherBook: BenBook?,
    onReadOther: (String) -> Unit,
    onMarkPattern: (BenAct, String, (Boolean) -> Unit) -> Unit = { _, _, done -> done(false) },
) {
    item {
        Text(
            "The Book is the record of help that was given and witnessed. It is a list of acts.",
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
    }
    item {
        Spacer(Modifier.height(4.dp))
        Text(
            "MY STANDING",
            style = MaterialTheme.typography.titleMedium,
            color = GoldPale,
        )
        Spacer(Modifier.height(4.dp))
        val standingReading = myStanding
        if (standingReading?.mintSuspended == true) {
            val suspension = standingReading.suspension
            Text(
                if (suspension != null) {
                    BenevolenceWords.suspensionWords(suspension)
                } else {
                    "Your mint is suspended by the Round Table, pending a panel."
                },
                style = MaterialTheme.typography.bodyMedium,
                color = GoldBright,
            )
            Spacer(Modifier.height(4.dp))
        }
        val total = myStanding?.total ?: myBook?.standing
        if (total == null) {
            Text(
                "Your standing is being read…",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
        } else {
            val stones = BenevolenceWords.stones(total)
            if (stones.isNotBlank()) {
                Text(stones, style = MaterialTheme.typography.bodyLarge, color = GoldBright)
                Spacer(Modifier.height(4.dp))
            }
            Text(
                "$total standing, from acts that were closed and witnessed.",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
        }
        Spacer(Modifier.height(4.dp))
        Text(
            BenevolenceWords.STANDING_TRUTH,
            style = MaterialTheme.typography.bodyMedium,
            color = GoldBright,
        )
    }
    val lines = myStanding?.lines.orEmpty()
    if (lines.isNotEmpty()) {
        item {
            Spacer(Modifier.height(4.dp))
            Text(
                "HOW IT WAS EARNED",
                style = MaterialTheme.typography.titleMedium,
                color = GoldPale,
            )
        }
        items(lines, key = { "line-" + it.id }) { line ->
            TabletPanel(modifier = Modifier.fillMaxWidth()) {
                Column(modifier = Modifier.fillMaxWidth().padding(12.dp)) {
                    Text(
                        "${line.amount} for ${line.role}, a ${line.band} act.",
                        style = MaterialTheme.typography.bodyMedium,
                        color = VioletPale,
                    )
                    if (line.witnesses.isNotEmpty()) {
                        Text(
                            "Witnessed by ${line.witnesses.joinToString(" and ")}.",
                            style = MaterialTheme.typography.bodySmall,
                            color = VioletPale,
                        )
                    }
                    val day = BenevolenceWords.dateWords(line.closedAt)
                    if (day.isNotBlank()) {
                        Text(
                            "Closed on $day.",
                            style = MaterialTheme.typography.bodySmall,
                            color = VioletPale,
                        )
                    }
                }
            }
        }
    }
    item {
        Spacer(Modifier.height(8.dp))
        Text(
            "MY ACTS",
            style = MaterialTheme.typography.titleMedium,
            color = GoldPale,
        )
    }
    val acts = myBook?.acts.orEmpty()
    if (acts.isEmpty()) {
        item {
            Text(
                "No closed acts stand in your Book yet. When help is done and both people close it, the act is written here.",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
        }
    }
    items(acts, key = { "book-" + it.id }) { act ->
        val alreadyPattern = myBook?.patterns.orEmpty().any { it.actId == act.id }
        BookActRow(
            act = act,
            onMarkPattern = if (alreadyPattern) null else onMarkPattern,
        )
    }
    val myPatterns = myBook?.patterns.orEmpty()
    item {
        Spacer(Modifier.height(8.dp))
        Text(
            "MY PATTERNS",
            style = MaterialTheme.typography.titleMedium,
            color = GoldPale,
        )
        Spacer(Modifier.height(4.dp))
        Text(
            "The patterns you have published: how you did it, written for the next neighbour.",
            style = MaterialTheme.typography.bodySmall,
            color = VioletPale,
        )
    }
    if (myPatterns.isEmpty()) {
        item {
            Text(
                "No patterns stand under your name yet. Mark a finished act above and write how you did it.",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
        }
    }
    items(myPatterns, key = { "my-pattern-" + it.id }) { pattern ->
        TabletPanel(modifier = Modifier.fillMaxWidth()) {
            Column(modifier = Modifier.fillMaxWidth().padding(12.dp)) {
                Text(pattern.title, style = MaterialTheme.typography.titleMedium, color = GoldPale)
                Spacer(Modifier.height(2.dp))
                pattern.hearth?.let { ref -> HearthLine(ref) }
                Text(pattern.note, style = MaterialTheme.typography.bodyMedium, color = VioletPale)
            }
        }
    }
    item {
        Spacer(Modifier.height(8.dp))
        OtherBookForm(onReadOther = onReadOther)
    }
    val other = otherBook
    if (other != null) {
        item {
            Text(
                "THE ACTS OF ${other.member.uppercase()}",
                style = MaterialTheme.typography.titleMedium,
                color = GoldPale,
            )
            Spacer(Modifier.height(4.dp))
            Text(
                "The help this member has given and received, as a list of acts. " +
                    BenevolenceWords.STANDING_TRUTH,
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
        }
        if (other.acts.isEmpty()) {
            item {
                Text(
                    "No closed acts stand in this Book yet.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                )
            }
        }
        itemsIndexed(other.acts, key = { _, act -> "other-" + act.id }) { _, act ->
            BookActRow(act = act)
        }
    }
}

/** One closed act in a Book: who helped whom, what it was,
 *  its band, when it closed, and how its third key was
 *  given where the record labels one. */
@Composable
private fun BookActRow(
    act: BenAct,
    onMarkPattern: ((BenAct, String, (Boolean) -> Unit) -> Unit)? = null,
) {
    var showNote by remember(act.id) { mutableStateOf(false) }
    var patternNote by remember(act.id) { mutableStateOf("") }
    TabletPanel(modifier = Modifier.fillMaxWidth()) {
        Column(modifier = Modifier.fillMaxWidth().padding(12.dp)) {
            Text(act.title, style = MaterialTheme.typography.titleMedium, color = GoldPale)
            Spacer(Modifier.height(2.dp))
            Text(
                "${act.helper} helped ${act.receiver}.",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
            Text(
                "${act.family} · ${BenevolenceWords.bandWords(act.band)}",
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
            act.hearth?.let { ref -> HearthLine(ref) }
            val day = BenevolenceWords.dateWords(act.closedAt ?: 0L)
            if (day.isNotBlank()) {
                Text("Closed on $day.", style = MaterialTheme.typography.bodySmall, color = VioletPale)
            }
            val thirdKey = BenevolenceWords.thirdKeyWords(act)
            if (thirdKey.isNotBlank()) {
                Text(thirdKey, style = MaterialTheme.typography.bodySmall, color = VioletPale)
            }
            BenevolenceWords.restedMintNotes(act)
                .map { it.words }.filter { it.isNotBlank() }
                .forEach { words ->
                    Text(words, style = MaterialTheme.typography.bodySmall, color = VioletPale)
                }
            if (act.witnessClusterClosed == true) {
                Text(
                    "This close's witnesses were a closed circle.",
                    style = MaterialTheme.typography.bodySmall,
                    color = VioletPale,
                )
            }
            if (onMarkPattern != null) {
                Spacer(Modifier.height(8.dp))
                if (!showNote) {
                    MacksieSecondaryButton(onClick = { showNote = true }) { Text("MARK AS A PATTERN") }
                } else {
                    Text(
                        BenevolenceWords.PATTERN_NOTE_WORDS,
                        style = MaterialTheme.typography.bodySmall,
                        color = VioletPale,
                    )
                    Spacer(Modifier.height(4.dp))
                    OutlinedTextField(
                        value = patternNote,
                        onValueChange = { if (it.length <= 2000) patternNote = it },
                        label = { Text("How you did it (${patternNote.length} of 2000)") },
                        modifier = Modifier.fillMaxWidth(),
                        minLines = 3,
                    )
                    Spacer(Modifier.height(8.dp))
                    MacksieButton(
                        onClick = {
                            onMarkPattern(act, patternNote.trim()) { marked ->
                                if (marked) {
                                    showNote = false
                                    patternNote = ""
                                }
                            }
                        },
                        enabled = patternNote.isNotBlank(),
                    ) { Text("POST THE PATTERN") }
                }
            }
        }
    }
}

/** Read another member's Book, by their name. */
@Composable
private fun OtherBookForm(onReadOther: (String) -> Unit) {
    var name by remember { mutableStateOf("") }
    Column(modifier = Modifier.fillMaxWidth()) {
        Text(
            "READ ANOTHER MEMBER'S BOOK",
            style = MaterialTheme.typography.titleMedium,
            color = GoldPale,
        )
        Spacer(Modifier.height(4.dp))
        Text(
            "Type a member's name to read the acts in their Book.",
            style = MaterialTheme.typography.bodySmall,
            color = VioletPale,
        )
        Spacer(Modifier.height(8.dp))
        OutlinedTextField(
            value = name,
            onValueChange = { name = it },
            label = { Text("A member's name") },
            modifier = Modifier.fillMaxWidth(),
            singleLine = true,
        )
        Spacer(Modifier.height(8.dp))
        MacksieButton(
            onClick = { onReadOther(name.trim()) },
            enabled = name.isNotBlank(),
        ) { Text("READ THEIR BOOK") }
    }
}
