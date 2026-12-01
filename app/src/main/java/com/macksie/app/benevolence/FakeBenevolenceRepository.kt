package com.macksie.app.benevolence

import kotlinx.coroutines.delay
import java.util.UUID

/**
 * The sandbox Benevolence: the whole B1 road walked locally,
 * in the Core's own shapes — helper and receiver derived
 * from the card's kind, the two-key close minting nothing
 * on the first key, the Day band's third key labelled by
 * its form, and Standing read back from the lines the
 * closes minted. The two-person test world: I am [me], and
 * one card from the other member already stands.
 */
class FakeBenevolenceRepository(
    private val me: String = "knight",
    private val members: Set<String> = setOf("knight", "dame"),
    private val family: Boolean = false,
    private val inviters: Map<String, String> = mapOf("knight" to "maxwell", "dame" to "maxwell"),
    private val roundTable: Set<String> = emptySet(),
) : BenevolenceRepository {

    private val other: String = members.firstOrNull { it != me } ?: "dame"
    private var clock = 1_796_000_000L
    private val cards = mutableListOf<BenCard>()
    private val acts = mutableListOf<BenAct>()
    private val lines = mutableListOf<BenStandingLine>()
    private val patterns = mutableListOf<BenPattern>()
    private val hearths = mutableListOf<BenHearth>()
    private val boardNames = mutableListOf("Crestview")

    /** A family account is refused on every road, in the
     *  Core's family sentence, whole (§5.5). */
    private fun refuseFamily() {
        if (family) throw IllegalStateException(BenevolenceWords.FAMILY_SENTENCE)
    }

    /** My door answers, in gift order (§1.3). */
    private val giftAnswers: List<Pair<String, String>> = listOf(
        "time" to "Saturday mornings, a truck, a strong back.",
        "talent" to "Brakes, batteries, alternators. I can look before a shop does.",
        "treasure" to "A ladder and a mower, lent with the hands attached.",
    )

    /** Gift word -> the standing card's id, while lit. */
    private val litGifts = mutableMapOf<String, String>()
    /** Gift word -> when it was lit. */
    private val litGiftAt = mutableMapOf<String, Long>()

    init {
        cards += BenCard(
            id = "fake-card-brakes",
            author = other,
            board = "Crestview",
            kind = "ask",
            family = "WHEELS",
            gift = "talent",
            title = "Brakes are grinding",
            words = "Can anyone look before I pay a shop to look?",
            band = "task",
            risky = false,
            riskNote = null,
            state = "open",
            acceptedAct = null,
            createdAt = clock,
            closedAt = null,
            expiresAt = clock + 33L * 86_400L,
        )
        cards += BenCard(
            id = "fake-card-composted",
            author = other,
            board = "Crestview",
            kind = "ask",
            family = "YARD & LAND",
            gift = "time",
            title = "A fallen branch needs clearing",
            words = "It still lies by the fence.",
            band = "errand",
            risky = false,
            riskNote = null,
            state = "composted",
            acceptedAct = null,
            createdAt = clock - 40L * 86_400L,
            closedAt = null,
            expiresAt = clock - 7L * 86_400L,
        )
        // Two hearths stand on Crestview (§6): the pantry,
        // kept by the other member and still UNPROVEN — my
        // visit can prove it — and the garage, kept by me
        // and already proven by the other member's visit.
        hearths += BenHearth(
            id = "fake-hearth-pantry",
            place = "Crestview",
            name = "Crestview Food Pantry",
            neighborhood = "Downtown",
            about = "Food for neighbours, no questions asked.",
            steward = other,
            state = "unproven",
            raisedAt = clock,
            provenBy = null,
            provenAt = null,
            fallenBy = null,
            fallenAt = null,
            fallenReason = null,
        )
        hearths += BenHearth(
            id = "fake-hearth-garage",
            place = "Crestview",
            name = "The Fix-It Garage",
            neighborhood = "North side",
            about = "Tools and hands for car work.",
            steward = me,
            state = "proven",
            raisedAt = clock,
            provenBy = other,
            provenAt = clock,
            fallenBy = null,
            fallenAt = null,
            fallenReason = null,
        )
    }

    private fun bandAmount(band: String): Long = when (band) {
        "errand" -> 3L
        "task" -> 9L
        "day" -> 33L
        else -> 0L
    }

    override suspend fun boards(): List<BenPlace> {
        delay(30)
        refuseFamily()
        return boardNames.map { name ->
            val standing = cards.filter { it.board == name && it.state != "composted" }
            BenPlace(
                place = name,
                open = standing.count { it.state == "open" },
                cards = standing.size,
                unmetNeeds = cards.count { it.board == name && it.state == "composted" },
            )
        }
    }

    override suspend fun board(place: String): BenBoard {
        delay(30)
        refuseFamily()
        val canonical = boardNames.firstOrNull { it.equals(place, ignoreCase = true) }
            ?: throw IllegalStateException("No such board.")
        // Board order (§4.3): unmet first, then soonest
        // expiry, then newest. Composted cards stand in
        // the compost list, newest first, never here.
        val rank = mapOf("open" to 0, "answered" to 1, "accepted" to 2, "closed" to 3, "withdrawn" to 4)
        val ordered = cards.filter { it.board == canonical && it.state != "composted" }.sortedWith(
            compareBy<BenCard> { rank[it.state] ?: 5 }
                .thenBy { it.expiresAt ?: Long.MAX_VALUE }
                .thenByDescending { it.createdAt },
        )
        val compost = cards.filter { it.board == canonical && it.state == "composted" }
            .sortedByDescending { it.createdAt }
        return BenBoard(
            place = canonical,
            words = "Benevolence records and witnesses help between people. It does not employ, " +
                "insure, certify, or guarantee anyone. Neighbors are neighbors; the kingdom just remembers.",
            emergency = BenevolenceWords.EMERGENCY_WORDS,
            cards = ordered,
            unmetNeeds = compost.size,
            composted = compost,
        )
    }

    override suspend fun createCard(
        kind: String,
        family: String,
        gift: String,
        title: String,
        words: String,
        band: String,
        board: String?,
        expiresInDays: Int?,
        hearthId: String?,
    ): BenCard {
        delay(30)
        refuseFamily()
        val clean = title.trim()
        require(clean.isNotEmpty() && clean.length <= 80) { "A card's title is 1 to 80 letters." }
        val days = expiresInDays ?: 33
        require(days in 1..365) { "A card stands for 1 to 365 days." }
        // A card for a hearth (§6): only its steward posts
        // for it, a fallen hearth's cards have stopped, and
        // its cards stand on its own place board — each
        // refusal in the Core's own words, whole.
        val hearth = hearthId?.let { id ->
            hearths.firstOrNull { it.id == id }
                ?: throw IllegalStateException("No such hearth.")
        }
        if (hearth != null) {
            check(hearth.steward == me) { "Only the hearth's steward posts for the hearth." }
            check(hearth.state != "fallen") { "This hearth has fallen. Its cards have stopped." }
        }
        val wanted = board?.trim()?.takeIf { it.isNotBlank() }
        val canonical = wanted?.let { name ->
            boardNames.firstOrNull { it.equals(name, ignoreCase = true) }
        }
        if (hearth != null && wanted != null && !wanted.equals(hearth.place, ignoreCase = true)) {
            throw IllegalStateException("A hearth's cards stand on its own place board.")
        }
        if (hearth == null && wanted != null && canonical == null && kind != "offer") {
            throw IllegalStateException(
                "A board is born giving, not begging: $wanted has no board yet, and a board " +
                    "opens with its first offer. Post an offer and the board stands.",
            )
        }
        val place = hearth?.place ?: canonical ?: wanted ?: "Crestview"
        if (canonical == null && wanted != null && hearth == null) boardNames += place
        if (place !in boardNames) boardNames += place
        val card = BenCard(
            id = UUID.randomUUID().toString(),
            author = me,
            board = place,
            kind = kind,
            family = family,
            gift = gift,
            title = clean,
            words = words.trim(),
            band = band,
            risky = false,
            riskNote = null,
            state = "open",
            acceptedAct = null,
            createdAt = ++clock,
            closedAt = null,
            expiresAt = clock + days.toLong() * 86_400L,
            hearth = hearth?.let { BenHearthRef(it.id, it.name, it.state) },
        )
        cards += card
        return card
    }

    override suspend fun hearths(place: String?): List<BenHearth> {
        delay(30)
        refuseFamily()
        // Standing first, then fallen — the Core's order.
        val standing = hearths.filter { it.state != "fallen" }
        val fallen = hearths.filter { it.state == "fallen" }
        val all = standing + fallen
        val wanted = place?.trim()?.takeIf { it.isNotBlank() } ?: return all
        return all.filter { it.place.equals(wanted, ignoreCase = true) }
    }

    override suspend fun raiseHearth(
        place: String?,
        name: String,
        neighborhood: String,
        about: String,
    ): BenHearth {
        delay(30)
        refuseFamily()
        val wanted = place?.trim()?.takeIf { it.isNotBlank() }
        val canonical = wanted?.let { name2 ->
            boardNames.firstOrNull { it.equals(name2, ignoreCase = true) }
        }
        val boardPlace = canonical ?: wanted ?: "Crestview"
        if (boardPlace !in boardNames) boardNames += boardPlace
        val hearth = BenHearth(
            id = UUID.randomUUID().toString(),
            place = boardPlace,
            name = name.trim(),
            neighborhood = neighborhood.trim(),
            about = about.trim(),
            steward = me,
            state = "unproven",
            raisedAt = ++clock,
            provenBy = null,
            provenAt = null,
            fallenBy = null,
            fallenAt = null,
            fallenReason = null,
        )
        hearths += hearth
        return hearth
    }

    override suspend fun witnessHearth(id: String): BenHearth {
        delay(30)
        refuseFamily()
        val hearth = hearths.firstOrNull { it.id == id }
            ?: throw IllegalStateException("No such hearth.")
        check(hearth.state != "fallen") { "This hearth has fallen; it cannot be proven now." }
        check(hearth.state != "proven") { "This hearth already stands proven." }
        check(hearth.steward != me) {
            "A hearth is proven by another member's visit — its own steward cannot prove it."
        }
        check(inviters[hearth.steward] != me) {
            "The visit that proves a hearth comes from a member who is neither its steward " +
                "nor the steward's inviter."
        }
        val proven = hearth.copy(state = "proven", provenBy = me, provenAt = ++clock)
        replaceHearth(proven)
        return proven
    }

    override suspend fun fallHearth(id: String, reason: String): BenHearth {
        delay(30)
        refuseFamily()
        val hearth = hearths.firstOrNull { it.id == id }
            ?: throw IllegalStateException("No such hearth.")
        check(hearth.state != "fallen") { "This hearth has already fallen." }
        check(me in roundTable) {
            "Only a seated member of the Round Table can mark a hearth fallen."
        }
        val clean = reason.trim()
        require(clean.isNotEmpty()) { "A hearth falls for a stated reason." }
        val fallen = hearth.copy(
            state = "fallen",
            fallenBy = me,
            fallenAt = ++clock,
            fallenReason = clean,
        )
        replaceHearth(fallen)
        // Its cards stop: the ones still standing are
        // withdrawn, and every card's hearth name now reads
        // fallen. Its history stays readable.
        cards.filter { it.hearth?.id == id }.forEach { card ->
            replaceCard(
                card.copy(
                    state = if (card.state == "open" || card.state == "answered") {
                        "withdrawn"
                    } else {
                        card.state
                    },
                    hearth = card.hearth?.copy(state = "fallen"),
                ),
            )
        }
        return fallen
    }

    private fun replaceHearth(hearth: BenHearth) {
        val index = hearths.indexOfFirst { it.id == hearth.id }
        if (index >= 0) hearths[index] = hearth
    }

    override suspend fun markPattern(actId: String, note: String): BenPattern {
        delay(30)
        refuseFamily()
        val act = acts.firstOrNull { it.id == actId }
            ?: throw IllegalStateException("No such act.")
        check(act.state == "closed") {
            "A pattern is marked on a finished act — this one has not closed."
        }
        check(me == act.helper || me == act.receiver) {
            "A pattern is marked on your own record — this act is not yours to mark."
        }
        val clean = note.trim()
        require(clean.isNotEmpty() && clean.length <= 2000) {
            "A pattern carries a short note — how you did it — of 1 to 2000 letters."
        }
        check(patterns.none { it.actId == actId }) { "This act already stands as a pattern." }
        val pattern = BenPattern(
            id = UUID.randomUUID().toString(),
            actId = act.id,
            author = me,
            title = act.title,
            family = act.family,
            band = act.band,
            note = clean,
            createdAt = ++clock,
            hearth = act.hearth,
        )
        patterns += pattern
        return pattern
    }

    override suspend fun patterns(): List<BenPattern> {
        delay(30)
        refuseFamily()
        return patterns.reversed()
    }

    override suspend fun answer(cardId: String): BenAct {
        delay(30)
        refuseFamily()
        val card = cards.firstOrNull { it.id == cardId }
            ?: throw IllegalStateException("No such card.")
        check(card.state != "composted") {
            "This card has composted — its time ran out unfilled. It can be posted again, narrower."
        }
        check(card.author != me) { "You cannot answer your own card." }
        check(card.state == "open" || card.state == "answered") {
            "This card cannot be answered now."
        }
        val (helper, receiver) = if (card.kind == "ask") {
            me to card.author
        } else {
            card.author to me
        }
        val act = BenAct(
            id = UUID.randomUUID().toString(),
            cardId = card.id,
            title = card.title,
            family = card.family,
            band = card.band,
            answerer = me,
            helper = helper,
            receiver = receiver,
            state = "open",
            closePendingBy = null,
            closeKeys = emptyList(),
            witness = null,
            thirdKeyForm = null,
            talkThreadId = null,
            createdAt = ++clock,
            closedAt = null,
            mintNotes = emptyList(),
            witnessClusterClosed = null,
            hearth = card.hearth?.let { BenHearthRef(it.id, it.name) },
        )
        acts += act
        replaceCard(card.copy(state = "answered"))
        return act
    }

    override suspend fun accept(cardId: String, actId: String?): BenAcceptAnswer {
        delay(30)
        refuseFamily()
        val card = cards.firstOrNull { it.id == cardId }
            ?: throw IllegalStateException("No such card.")
        check(card.author == me) { "Only the person who posted this card can accept an answer." }
        val act = acts.filter { it.cardId == cardId && it.state != "closed" }
            .firstOrNull { actId == null || it.id == actId }
            ?: throw IllegalStateException("No such act.")
        val thread = listOf(act.helper, act.receiver).sorted().joinToString(":")
        val opened = act.talkThreadId == null
        val updated = act.copy(talkThreadId = thread)
        replaceAct(updated)
        replaceCard(card.copy(state = "accepted", acceptedAct = act.id))
        return BenAcceptAnswer(updated, thread, opened)
    }

    override suspend fun withdraw(cardId: String): BenCard {
        delay(30)
        refuseFamily()
        val card = cards.firstOrNull { it.id == cardId }
            ?: throw IllegalStateException("No such card.")
        check(card.state != "composted") {
            "This card has composted — its time ran out unfilled. It can be posted again, narrower."
        }
        check(card.author == me) { "Only the person who posted this card can withdraw it." }
        val updated = card.copy(state = "withdrawn")
        replaceCard(updated)
        return updated
    }

    override suspend fun close(actId: String, witness: String?): BenCloseAnswer {
        delay(30)
        refuseFamily()
        val act = acts.firstOrNull { it.id == actId }
            ?: throw IllegalStateException("No such act.")
        check(me == act.helper || me == act.receiver) {
            "Only the two people in this act can close it."
        }
        if (act.state == "close_pending") {
            check(act.closePendingBy != me) {
                "Your key has already turned. The other person's key is the one that finishes it."
            }
            return completeClose(act, witness)
        }
        check(act.state == "open") { "This act is already closed." }
        val pending = act.copy(
            state = "close_pending",
            closePendingBy = me,
            closeKeys = act.closeKeys + me,
            witness = witness?.trim()?.ifBlank { null } ?: act.witness,
        )
        replaceAct(pending)
        return BenCloseAnswer(pending, emptyList(), closePending = true)
    }

    private fun completeClose(act: BenAct, witness: String?): BenCloseAnswer {
        val named = witness?.trim()?.ifBlank { null } ?: act.witness
        val form = when {
            named != null -> "named_witness"
            act.band == "day" -> "pair"
            else -> null
        }
        val closed = act.copy(
            state = "closed",
            closePendingBy = null,
            closeKeys = act.closeKeys + me,
            witness = named,
            thirdKeyForm = form,
            closedAt = ++clock,
        )
        replaceAct(closed)
        cards.firstOrNull { it.id == act.cardId }?.let { card ->
            replaceCard(card.copy(state = "closed", closedAt = closed.closedAt))
        }
        val witnesses = listOf(act.helper, act.receiver)
        val minted = mutableListOf<BenStandingLine>()
        minted += mint(closed, act.helper, bandAmount(act.band), "helper", witnesses)
        minted += mint(closed, act.receiver, 3L, "receiver", witnesses)
        if (form == "named_witness" && named != null &&
            named in members && named != act.helper && named != act.receiver
        ) {
            minted += mint(closed, named, 3L, "witness", witnesses + named)
        }
        return BenCloseAnswer(closed, minted, closePending = false)
    }

    private fun mint(
        act: BenAct,
        member: String,
        amount: Long,
        role: String,
        witnesses: List<String>,
    ): BenStandingLine {
        val line = BenStandingLine(
            id = UUID.randomUUID().toString(),
            actId = act.id,
            member = member,
            amount = amount,
            band = act.band,
            role = role,
            witnesses = witnesses,
            closedAt = act.closedAt ?: clock,
        )
        lines += line
        return line
    }

    override suspend fun book(member: String): BenBook {
        delay(30)
        refuseFamily()
        val mine = acts.filter {
            it.state == "closed" && (it.helper == member || it.receiver == member)
        }.reversed()
        return BenBook(
            member = member,
            acts = mine,
            standing = if (member == me) lines.filter { it.member == me }.sumOf { it.amount } else null,
            patterns = patterns.filter { it.author == member }.reversed(),
        )
    }

    override suspend fun standing(member: String): BenStanding {
        delay(30)
        refuseFamily()
        val mine = lines.filter { it.member == member }.reversed()
        return BenStanding(
            member = member,
            total = mine.sumOf { it.amount },
            lines = mine,
            mintSuspended = false,
            suspension = null,
        )
    }

    override suspend fun mine(): BenMine {
        delay(30)
        refuseFamily()
        // The Core's shape: my open acts only (a withdrawn
        // card's act never stands), newest first, each with
        // my role, the other party, and the card's kind.
        val withdrawnCards = cards.filter { it.state == "withdrawn" }.map { it.id }.toSet()
        val open = acts.filter {
            it.state != "closed" && it.cardId !in withdrawnCards &&
                (it.helper == me || it.receiver == me)
        }.reversed()
        return BenMine(
            member = me,
            acts = open.map { act ->
                val role = if (act.helper == me) "helper" else "receiver"
                BenMineAct(
                    id = act.id,
                    cardId = act.cardId,
                    title = act.title,
                    family = act.family,
                    kind = cards.firstOrNull { it.id == act.cardId }?.kind ?: "",
                    band = act.band,
                    other = if (role == "helper") act.receiver else act.helper,
                    role = role,
                    state = act.state,
                    closePendingBy = act.closePendingBy,
                    thirdKeyForm = act.thirdKeyForm,
                    witness = act.witness,
                    createdAt = act.createdAt,
                )
            },
        )
    }

    private fun giftEntry(gift: String): BenGift {
        val answer = giftAnswers.firstOrNull { it.first == gift }?.second
        val label = gift.uppercase()
        val cardId = litGifts[gift]
        val card = cardId?.let { id -> cards.firstOrNull { it.id == id } }
        val lit = card != null && card.state in listOf("open", "answered", "accepted")
        return if (lit && card != null) {
            BenGift(gift = gift, label = label, answer = answer, state = "lit", card = card, litAt = litGiftAt[gift])
        } else {
            BenGift(gift = gift, label = label, answer = answer, state = "rested", card = null, litAt = null)
        }
    }

    override suspend fun gifts(): List<BenGift> {
        delay(30)
        refuseFamily()
        return giftAnswers.map { (gift, _) -> giftEntry(gift) }
    }

    override suspend fun lightGift(gift: String, board: String?, band: String): BenGift {
        delay(30)
        refuseFamily()
        val answer = giftAnswers.firstOrNull { it.first == gift }?.second
            ?: throw IllegalStateException("The three gifts are time, talent, and treasure.")
        if (giftEntry(gift).state == "lit") {
            throw IllegalStateException("This gift already stands turned outward on the board.")
        }
        // Board canonicalized/born exactly as createCard does for an offer.
        val wanted = board?.trim()?.takeIf { it.isNotBlank() }
        val canonical = wanted?.let { name -> boardNames.firstOrNull { it.equals(name, ignoreCase = true) } }
        val place = canonical ?: wanted ?: "Crestview"
        if (canonical == null && wanted != null) boardNames += place
        val title = answer.lineSequence().firstOrNull()?.take(80) ?: ""
        val card = BenCard(
            id = UUID.randomUUID().toString(),
            author = me,
            board = place,
            kind = "offer",
            family = "OTHER",
            gift = gift,
            title = title,
            words = answer,
            band = band,
            risky = false,
            riskNote = null,
            state = "open",
            acceptedAct = null,
            createdAt = ++clock,
            closedAt = null,
            expiresAt = null,
        )
        cards += card
        litGifts[gift] = card.id
        litGiftAt[gift] = card.createdAt
        return giftEntry(gift)
    }

    override suspend fun restGift(gift: String): BenGift {
        delay(30)
        refuseFamily()
        val cardId = litGifts[gift]
            ?: throw IllegalStateException("This gift is not turned outward. It is resting.")
        // Also validate unknown gifts have no record (same refusal).
        cards.firstOrNull { it.id == cardId }?.let { card ->
            if (card.state == "open") replaceCard(card.copy(state = "withdrawn"))
        }
        litGifts.remove(gift)
        litGiftAt.remove(gift)
        // Return the rested entry; for an unknown gift the entry builder needs an answer,
        // so construct directly if needed.
        return if (giftAnswers.any { it.first == gift }) giftEntry(gift)
        else BenGift(gift = gift, label = gift.uppercase(), answer = null, state = "rested", card = null, litAt = null)
    }

    private fun replaceCard(card: BenCard) {
        val index = cards.indexOfFirst { it.id == card.id }
        if (index >= 0) cards[index] = card
    }

    private fun replaceAct(act: BenAct) {
        val index = acts.indexOfFirst { it.id == act.id }
        if (index >= 0) acts[index] = act
    }
}
