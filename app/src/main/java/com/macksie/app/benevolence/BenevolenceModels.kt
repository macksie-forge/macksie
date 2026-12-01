package com.macksie.app.benevolence

import org.json.JSONArray
import org.json.JSONObject
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale

/**
 * The Benevolence wire shapes (BENEVOLENCE.md §7, slice B1
 * "TWO HANDS"), parsed null-tolerantly in the house style: a
 * missing field is an empty one, never a crash.
 *
 * Standing is a record of acts. It is not money and it is not
 * a rating. The parsers here read the ledger's own fields —
 * member, amount, band, role, witnesses — and nothing else:
 * a money-shaped or rating-shaped field in an answer is not
 * read, not kept, and not shown (a suite pins this).
 */

/** One place board, as the boards road answers it: its name
 *  and its counts (open cards, and cards in all). */
data class BenPlace(
    val place: String,
    val open: Int,
    val cards: Int,
    val unmetNeeds: Int = 0,
)

/** One card on the place board. Kinds: offer | ask. Gifts:
 *  time | talent | treasure. Bands: errand | task | day.
 *  States: open | answered | accepted | closed | withdrawn.
 *  [riskNote] stands only on a risky card — the Core's own
 *  never-certifies words, carried whole. */
data class BenCard(
    val id: String,
    val author: String,
    val board: String,
    val kind: String,
    val family: String,
    val gift: String,
    val title: String,
    val words: String,
    val band: String,
    val risky: Boolean,
    val riskNote: String?,
    val state: String,
    val acceptedAct: String?,
    val createdAt: Long,
    val closedAt: Long?,
    val expiresAt: Long? = null,
    val hearth: BenHearthRef? = null,
)

/** A hearth named on a card, an act, or a pattern (§6): the
 *  hearth's id and name, and — on a card, where the contract
 *  carries it — its state (unproven | proven | fallen). Act
 *  and pattern references carry no state. */
data class BenHearthRef(
    val id: String,
    val name: String,
    val state: String? = null,
)

/** One hearth (§6): an organisation's named presence on a
 *  place board, kept by a member-steward. An org gets no
 *  account; it gets a hearth. A hearth starts UNPROVEN; a
 *  second member — not the steward, not the steward's
 *  inviter — proves it by a visit-witness. A hearth holds
 *  no score. The Round Table can mark a hearth FALLEN: its
 *  cards stop, its history stays readable, and anyone may
 *  raise the org again under a new steward. */
data class BenHearth(
    val id: String,
    val place: String,
    val name: String,
    val neighborhood: String,
    val about: String,
    val steward: String,
    val state: String,
    val raisedAt: Long,
    val provenBy: String?,
    val provenAt: Long?,
    val fallenBy: String?,
    val fallenAt: Long?,
    val fallenReason: String?,
)

/** One board read whole: the place, the §5.7 printed words,
 *  the §1.2 emergency line, and the cards in board order
 *  (unmet first, then newest — the Core's order, kept). */
data class BenBoard(
    val place: String,
    val words: String,
    val emergency: String,
    val cards: List<BenCard>,
    val unmetNeeds: Int = 0,
    val composted: List<BenCard> = emptyList(),
)

/** One pattern (§6.3): a member's marking of one of their
 *  own closed acts for the knowledge commons, with the
 *  act's title, family and band read off the act, the
 *  writer's name, and their note of how they did it.
 *  A pattern mints nothing. */
/** One of my three gifts (§1.3): its wire word, its
 *  printed label, my door answer in words (null when no
 *  text answer stands), and whether it rests or stands
 *  lit — turned outward as an offer card on a board.
 *  States: rested | lit. [card] stands only when lit;
 *  [litAt] is when it was turned outward. */
data class BenGift(
    val gift: String,
    val label: String,
    val answer: String?,
    val state: String,
    val card: BenCard?,
    val litAt: Long?,
)

data class BenPattern(
    val id: String,
    val actId: String,
    val author: String,
    val title: String,
    val family: String,
    val band: String,
    val note: String,
    val createdAt: Long,
    val hearth: BenHearthRef? = null,
)

/** One act of help: an answer standing between two members.
 *  Helper and receiver are derived by the Core from the
 *  card's kind, never asked. States: open | close_pending |
 *  closed. [thirdKeyForm] names how an act's third key was
 *  given when one stood — "named_witness" on any band,
 *  "pair" on an unwitnessed Day close. */
data class BenAct(
    val id: String,
    val cardId: String,
    val title: String,
    val family: String,
    val band: String,
    val answerer: String,
    val helper: String,
    val receiver: String,
    val state: String,
    val closePendingBy: String?,
    val closeKeys: List<String>,
    val witness: String?,
    val thirdKeyForm: String?,
    val talkThreadId: String?,
    val createdAt: Long,
    val closedAt: Long?,
    val mintNotes: List<BenMintNote> = emptyList(),
    val witnessClusterClosed: Boolean? = null,
    val hearth: BenHearthRef? = null,
)

/** One mint note on a closed act (§3.5): [amount] is the
 *  full band amount, [minted] what actually minted, and
 *  [rest] why the rest rested — "pair" | "week" |
 *  "suspension" | "cluster" — or null when the mint stood
 *  whole. [words] is the Core's plain sentence for the
 *  rest, carried whole and never rewritten; it is empty
 *  when nothing rested. */
data class BenMintNote(
    val member: String,
    val role: String,
    val amount: Long,
    val minted: Long,
    val rest: String?,
    val words: String,
)

/** One Round Table mint-suspension record: who stands
 *  suspended, who laid it and why, when, and — once a
 *  panel lifts it — who lifted it and when. [standing]
 *  is true while the suspension still stands. */
data class BenSuspension(
    val member: String,
    val by: String,
    val reason: String,
    val at: Long,
    val liftedBy: String?,
    val liftedAt: Long?,
    val standing: Boolean,
)

/** The accept road's answer: the act as it now stands, and
 *  the pair's Talk thread it opened (or already had). */
data class BenAcceptAnswer(
    val act: BenAct,
    val talkThreadId: String?,
    val threadOpened: Boolean,
)

/** One line of the Standing ledger: an amount minted to a
 *  member for one act, in one role, with its witnesses. */
data class BenStandingLine(
    val id: String,
    val actId: String,
    val member: String,
    val amount: Long,
    val band: String,
    val role: String,
    val witnesses: List<String>,
    val closedAt: Long,
)

/** The close road's answer: the act as it now stands, the
 *  lines this call minted (empty while the close waits),
 *  and whether the close still waits for the other key. */
data class BenCloseAnswer(
    val act: BenAct,
    val minted: List<BenStandingLine>,
    val closePending: Boolean,
)

/** One member's Book: their closed acts. [standing] stands
 *  only on a member's own reading of their own Book. */
data class BenBook(
    val member: String,
    val acts: List<BenAct>,
    val standing: Long?,
    val patterns: List<BenPattern> = emptyList(),
)

/** One member's Standing reading: the total and the lines. */
data class BenStanding(
    val member: String,
    val total: Long,
    val lines: List<BenStandingLine>,
    val mintSuspended: Boolean = false,
    val suspension: BenSuspension? = null,
)

/** One open act in MY HAND, as the mine road answers it:
 *  the caller's own part ([role]: helper | receiver) and
 *  the other party ([other]) said plainly, the card's
 *  [kind] joined from the card, and the close facts as
 *  they stand — who turned the first key, and a Day act's
 *  witness facts so far. States: open | close_pending.
 *  Closed acts are the Book's and never stand here. */
data class BenMineAct(
    val id: String,
    val cardId: String,
    val title: String,
    val family: String,
    val kind: String,
    val band: String,
    val other: String,
    val role: String,
    val state: String,
    val closePendingBy: String?,
    val thirdKeyForm: String?,
    val witness: String?,
    val createdAt: Long,
)

/** The mine road's answer: the caller, and their open
 *  acts only — the source of truth for MY HAND. */
data class BenMine(
    val member: String,
    val acts: List<BenMineAct>,
)

/** Plain words for the room: every face explains itself in
 *  one plain sentence; kinds, gifts, bands and states are
 *  said in short, plain words; the Core's sentences are
 *  carried whole. Pure, so the suites can hold every
 *  sentence to the design. */
object BenevolenceWords {

    /** The room's home sentence (the brief's own words). */
    const val HOME_SENTENCE =
        "Neighbours helping neighbours. Offers and asks stand on the board. Nothing is sold here."

    /** The board's standing counsel (§1.2), as the Core
     *  prints it — the fallback when a board answer carries
     *  no line of its own. */
    const val EMERGENCY_WORDS =
        "This board is neighbors, not rescue. If someone is in danger, call emergency services first."

    /** The Core's family sentence, verbatim (§5.5). */
    const val FAMILY_SENTENCE =
        "A family member cannot use Benevolence. The family version has no Benevolence matching."

    /** The plain truth beside the Standing reading. */
    const val STANDING_TRUTH =
        "Standing is a record of acts. It is not money and it is not a rating."

    /** The two-key close, said plainly. */
    const val CLOSE_TRUTH =
        "Both people close it. One key alone finishes nothing."

    /** A witness may stand on any close (§3.2), said plainly. */
    const val WITNESS_ANY_WORDS =
        "Any close can be witnessed. Name a third person who was there — not one of the two of you — and the record carries their key. A witness who is a member mints 3, as the receiver does."

    /** A rested gift's state line. */
    const val GIFT_RESTED_WORDS =
        "Resting. This card faces inward — it stands on no board."

    /** A lit gift's state line, naming its board. */
    fun giftLitWords(board: String): String =
        "Lit. This gift stands as an offer on the $board board."

    /** The gift face when no door answer stands in words. */
    const val GIFT_NO_WORDS_FACE =
        "You have not spoken this gift in words yet, so there are no words to turn outward."

    /** The gifts sentence under MY GIFTS (§1.3). */
    const val GIFTS_SENTENCE =
        "Turn a card outward and it stands as an offer on the board. Rest it, and it comes back to you. Resting needs no reason and owes no one a word."

    /** What a composer refusal means: nothing was written,
     *  and the words are still here to fix. */
    const val REFUSAL_KEEPS_WORDS =
        "Nothing was written. Your words are still here — fix them and post again."

    /** The hearths face's explaining sentence (§6). */
    const val HEARTHS_SENTENCE =
        "A hearth is how an organisation stands on a place board: a named presence, kept by one member. A hearth holds no score."

    /** How a hearth is proven, said plainly (§6). */
    const val HEARTH_PROOF_WORDS =
        "A hearth starts unproven. A member who is not its steward, and not the one who invited its steward, proves it by witnessing a visit."

    /** The raise-a-hearth form's explaining sentence (§6). */
    const val RAISE_HEARTH_SENTENCE =
        "Raise a hearth for an organisation you keep: name it, say its neighbourhood, and say what it does. You are its steward — the member answerable for its cards."

    /** A hearth's state in plain words (§6): UNPROVEN until
     *  a visit is witnessed, PROVEN with its witness named,
     *  FALLEN with the Round Table's stated reason. */
    fun hearthStateWords(hearth: BenHearth): String = when (hearth.state) {
        "unproven" -> "UNPROVEN. No member has witnessed a visit to this hearth yet."
        "proven" -> {
            val by = hearth.provenBy?.takeIf { it.isNotBlank() }
            if (by != null) "PROVEN. $by witnessed a visit to this hearth."
            else "PROVEN. A member witnessed a visit to this hearth."
        }
        "fallen" -> {
            val reason = hearth.fallenReason?.takeIf { it.isNotBlank() }
            if (reason != null) "FALLEN. $reason" else "FALLEN."
        }
        else -> hearth.state
    }

    /** The patterns shelf's explaining sentence (§6.3). */
    const val PATTERNS_SENTENCE =
        "How neighbours did it, written by the ones who did it — so the next town does not start from zero."

    /** The pattern note law, in plain words (§6.3). */
    const val PATTERN_NOTE_WORDS =
        "Write how you did it, in 1 to 2000 letters. A pattern is marked on a finished act of your own."

    /** The composer's place helper (§4.1). */
    const val NEW_PLACE_WORDS =
        "A new place's board opens with its first offer — a board is born giving."

    /** How many needs went unmet at a place, said plainly (§4.3). */
    fun unmetWords(count: Int): String = when (count) {
        1 -> "1 need went unmet here."
        else -> "$count needs went unmet here."
    }

    /** A card's standing-until line, when an expiry stands. */
    fun expiryWords(card: BenCard): String {
        val until = card.expiresAt ?: return ""
        val day = dateWords(until)
        return if (day.isBlank()) "" else "This card stands until $day."
    }

    /** A card's kind in plain words. */
    fun kindWords(kind: String): String = when (kind) {
        "offer" -> "OFFER — I have this to give"
        "ask" -> "ASK — I need this help"
        else -> kind
    }

    /** A card's gift in plain words. */
    fun giftWords(gift: String): String = when (gift) {
        "time" -> "Time"
        "talent" -> "Talent"
        "treasure" -> "Treasure"
        else -> gift
    }

    /** A band in plain words (§3.3's honest names). */
    fun bandWords(band: String): String = when (band) {
        "errand" -> "A small job"
        "task" -> "A good piece of work"
        "day" -> "A day's work"
        else -> band
    }

    /** What a band asks of the close, in one plain line. */
    fun bandCloseWords(band: String): String = when (band) {
        "day" -> "A day's work needs a third key: a witness who was there, or the two of you together."
        else -> "Both people close it. One key alone finishes nothing."
    }

    /** The families of §2, as the Core takes them, each with
     *  a plain one-line gloss for the composer's picker. */
    val FAMILIES: List<Pair<String, String>> = listOf(
        "WHEELS" to "Car work: jumps, brakes, repairs.",
        "ROAD" to "Rides: a lift to a place you must reach.",
        "ROOF & WALLS" to "Home repair: doors, leaks, walls.",
        "YARD & LAND" to "Outdoor work: mowing, clearing, hauling.",
        "HEAVY THINGS" to "Moving help: strong backs and a truck.",
        "TABLE" to "Meals and food: a plate, a pot, a full fridge.",
        "SHIFTS" to "Charity work: a shift at a place that helps.",
        "STREET" to "Help for people with no home: meals, blankets, rides to help.",
        "WIRE" to "Tech help: phones, passwords, printers, the internet.",
        "KIN" to "Care: sitting with an older person, or checking on them.",
        "TEACHING" to "Lessons: teaching a skill you know.",
        "OTHER" to "Help that fits no other kind.",
    )

    /** A card's state in plain words. */
    fun cardStateWords(card: BenCard): String = when (card.state) {
        "open" -> "Open. No one has answered yet."
        "answered" -> "Answered. The answer waits to be accepted."
        "accepted" -> "Accepted. The two are talking and the help is being done."
        "closed" -> "Closed. The act stands in the Book."
        "withdrawn" -> "Withdrawn by the one who posted it."
        "composted" -> "Composted. Its time ran out unfilled."
        else -> card.state
    }

    /** An act's state in plain words, for the one reading. */
    fun actStateWords(act: BenAct, me: String): String = when (act.state) {
        "open" -> "Open. The help is being done."
        "close_pending" -> if (act.closePendingBy == me) {
            "You said this help is done. The other person needs to say so too."
        } else {
            "${act.closePendingBy ?: "The other person"} says this help is done. " +
                "If it is done, close it too."
        }
        "closed" -> "Closed. This act stands in the Book."
        else -> act.state
    }

    /** How a closed act's third key was given, said
     *  plainly from the record's own label. */
    fun thirdKeyWords(act: BenAct): String = when (act.thirdKeyForm) {
        "named_witness" -> {
            val name = act.witness?.takeIf { it.isNotBlank() } ?: "a named witness"
            "The third key was a witness who was there: $name."
        }
        "pair" -> "The third key was the two people together — no third person was there."
        else -> ""
    }

    /** The other person in a pair thread id ("a:b", sorted):
     *  the name that is not mine. */
    fun talkPartner(threadId: String?, me: String): String? {
        val id = threadId?.takeIf { it.isNotBlank() } ?: return null
        val parts = id.split(":")
        if (parts.size != 2) return null
        return parts.firstOrNull { it != me } ?: parts.firstOrNull()
    }

    /** The mint notes worth showing for an act: the ones
     *  where a mint rested (§3.5). A rested mint is never
     *  silent — each note's [BenMintNote.words] is the
     *  Core's own plain sentence, carried whole. */
    fun restedMintNotes(act: BenAct): List<BenMintNote> =
        act.mintNotes.filter { it.rest != null }

    /** My own suspension, said plainly for my own reading
     *  of the Standing face. */
    fun suspensionWords(suspension: BenSuspension): String =
        if (suspension.reason.isNotBlank()) {
            "Your mint is suspended by the Round Table, by ${suspension.by}, " +
                "pending a panel: ${suspension.reason}"
        } else {
            "Your mint is suspended by the Round Table, by ${suspension.by}, pending a panel."
        }

    /** Another member's suspension, said plainly for the
     *  Book / standing of that member. */
    fun suspensionWordsFor(suspension: BenSuspension): String =
        "The Round Table has suspended ${suspension.member}'s mint, " +
            "by ${suspension.by}, pending a panel."

    /** My lit stones for a Standing total: one stone per
     *  point, in rows of nine, the Ledger-face way. Zero
     *  lights none. */
    fun stones(total: Long): String {
        if (total <= 0L) return ""
        return (0 until total.toInt())
            .chunked(9) { "● ".repeat(it.size).trim() }
            .joinToString("\n")
    }

    /** A day, in plain words: 29 November 2026. */
    fun dateWords(epochSeconds: Long): String {
        if (epochSeconds <= 0L) return ""
        return runCatching {
            DateTimeFormatter.ofPattern("d MMMM yyyy", Locale.ENGLISH)
                .withZone(ZoneId.systemDefault())
                .format(Instant.ofEpochSecond(epochSeconds))
        }.getOrDefault("")
    }

    /** One mine-road act, read as a whole act for the hand
     *  face: helper and receiver are rebuilt from my role
     *  and the other party; the answerer follows from the
     *  card's kind (an ASK is answered by its helper, an
     *  OFFER by its receiver); the first key's holder rides
     *  as the one close key turned so far. */
    fun mineActAsAct(mine: BenMineAct, me: String): BenAct {
        val helper = if (mine.role == "helper") me else mine.other
        val receiver = if (mine.role == "receiver") me else mine.other
        return BenAct(
            id = mine.id,
            cardId = mine.cardId,
            title = mine.title,
            family = mine.family,
            band = mine.band,
            answerer = if (mine.kind == "offer") receiver else helper,
            helper = helper,
            receiver = receiver,
            state = mine.state,
            closePendingBy = mine.closePendingBy,
            closeKeys = listOfNotNull(mine.closePendingBy),
            witness = mine.witness,
            thirdKeyForm = mine.thirdKeyForm,
            talkThreadId = null,
            createdAt = mine.createdAt,
            closedAt = null,
            mintNotes = emptyList(),
            witnessClusterClosed = null,
        )
    }

    /**
     * MY HAND: the mine road is the source of truth for my
     * open acts — an act I answered on another member's card
     * stands here after a restart, because the Core lists
     * it, not because this visit remembers it. Acts I know
     * whole from this visit (answer, accept and close
     * answers) lay over the mine reading by id, keeping
     * their richer facts (the Talk thread above all); then
     * the accepted acts that stand on my own cards fill any
     * gap the other two left — the card carries the act's
     * id, and the close road reads the act whole when I
     * turn my key. Closed acts rest in the Book and are
     * not listed here.
     */
    fun myHand(
        cards: List<BenCard>,
        knownActs: List<BenAct>,
        me: String,
        mineActs: List<BenMineAct> = emptyList(),
    ): List<BenAct> {
        val byId = LinkedHashMap<String, BenAct>()
        mineActs.filter { it.state != "closed" }
            .forEach { byId[it.id] = mineActAsAct(it, me) }
        knownActs.filter { it.state != "closed" }.forEach { byId[it.id] = it }
        cards.filter { it.author == me && it.state == "accepted" }
            .forEach { card ->
                val actId = card.acceptedAct ?: return@forEach
                if (actId !in byId) {
                    byId[actId] = BenAct(
                        id = actId,
                        cardId = card.id,
                        title = card.title,
                        family = card.family,
                        band = card.band,
                        answerer = "",
                        helper = if (card.kind == "offer") me else "",
                        receiver = if (card.kind == "ask") me else "",
                        state = "open",
                        closePendingBy = null,
                        closeKeys = emptyList(),
                        witness = null,
                        thirdKeyForm = null,
                        talkThreadId = null,
                        createdAt = card.createdAt,
                        closedAt = null,
                        mintNotes = emptyList(),
                        witnessClusterClosed = null,
                    )
                }
            }
        return byId.values.toList()
    }
}

object BenevolenceWire {

    private fun str(json: JSONObject, vararg names: String): String {
        for (name in names) {
            if (!json.isNull(name)) {
                val value = json.optString(name)
                if (value.isNotBlank()) return value
            }
        }
        return ""
    }

    private fun optStr(json: JSONObject, vararg names: String): String? =
        str(json, *names).ifBlank { null }

    private fun at(json: JSONObject, vararg names: String): Long {
        for (name in names) {
            if (json.isNull(name)) continue
            val raw = json.opt(name) ?: continue
            when (raw) {
                is Number -> {
                    val value = raw.toLong()
                    return if (value > 10_000_000_000L) value / 1000 else value
                }
                is String -> raw.toLongOrNull()?.let { return it }
            }
        }
        return 0L
    }

    fun parsePlace(json: JSONObject): BenPlace = BenPlace(
        place = str(json, "place"),
        open = json.optInt("open"),
        cards = json.optInt("cards"),
        unmetNeeds = json.optInt("unmet_needs"),
    )

    /** The boards answer: {places: [{place, open, cards}]}. */
    fun parsePlaces(root: JSONObject): List<BenPlace> =
        placesIn(root.optJSONArray("places"))

    private fun placesIn(array: JSONArray?): List<BenPlace> {
        if (array == null) return emptyList()
        return (0 until array.length()).mapNotNull { index ->
            array.optJSONObject(index)?.let { parsePlace(it) }
        }
    }

    fun parseCard(json: JSONObject): BenCard = BenCard(
        id = str(json, "id"),
        author = str(json, "author"),
        board = str(json, "board"),
        kind = str(json, "kind").ifBlank { "ask" },
        family = str(json, "family"),
        gift = str(json, "gift"),
        title = str(json, "title"),
        words = str(json, "words"),
        band = str(json, "band").ifBlank { "errand" },
        risky = json.optBoolean("risky"),
        riskNote = optStr(json, "risk_note", "riskNote"),
        state = str(json, "state").ifBlank { "open" },
        acceptedAct = optStr(json, "accepted_act", "acceptedAct"),
        createdAt = at(json, "created_at", "createdAt"),
        closedAt = at(json, "closed_at", "closedAt").takeIf { it > 0L },
        expiresAt = if (json.isNull("expires_at")) null
            else at(json, "expires_at", "expiresAt").takeIf { it > 0L },
        hearth = parseHearthRef(json.optJSONObject("hearth")),
    )

    /** A hearth named on a card, act, or pattern:
     *  {id, name, state?} — the state rides only where the
     *  contract carries it (a card); acts and patterns name
     *  the hearth by id and name alone. */
    fun parseHearthRef(json: JSONObject?): BenHearthRef? {
        if (json == null) return null
        val id = str(json, "id")
        if (id.isBlank()) return null
        return BenHearthRef(
            id = id,
            name = str(json, "name"),
            state = optStr(json, "state"),
        )
    }

    /** One hearth, exactly as the Core speaks it (§6):
     *  {id, place, name, neighborhood, about, steward,
     *  state, raised_at, proven_by, proven_at, fallen_by,
     *  fallen_at, fallen_reason}. */
    fun parseHearth(json: JSONObject): BenHearth = BenHearth(
        id = str(json, "id"),
        place = str(json, "place"),
        name = str(json, "name"),
        neighborhood = str(json, "neighborhood"),
        about = str(json, "about"),
        steward = str(json, "steward"),
        state = str(json, "state").ifBlank { "unproven" },
        raisedAt = at(json, "raised_at", "raisedAt"),
        provenBy = optStr(json, "proven_by", "provenBy"),
        provenAt = at(json, "proven_at", "provenAt").takeIf { it > 0L },
        fallenBy = optStr(json, "fallen_by", "fallenBy"),
        fallenAt = at(json, "fallen_at", "fallenAt").takeIf { it > 0L },
        fallenReason = optStr(json, "fallen_reason", "fallenReason"),
    )

    private fun hearthsIn(array: JSONArray?): List<BenHearth> {
        if (array == null) return emptyList()
        return (0 until array.length()).mapNotNull { index ->
            array.optJSONObject(index)?.let { parseHearth(it) }
        }
    }

    /** The hearths answer: {hearths: [...]} — standing
     *  first, then fallen, in the Core's order, kept. */
    fun parseHearths(root: JSONObject): List<BenHearth> =
        hearthsIn(root.optJSONArray("hearths"))

    private fun cardsIn(array: JSONArray?): List<BenCard> {
        if (array == null) return emptyList()
        return (0 until array.length()).mapNotNull { index ->
            array.optJSONObject(index)?.let { parseCard(it) }
        }
    }

    /** The board answer: {place, words, emergency, cards} —
     *  the §5.7 words and the emergency line ride the answer
     *  and are rendered from it, never from a local copy. */
    fun parseBoard(root: JSONObject): BenBoard = BenBoard(
        place = str(root, "place"),
        words = str(root, "words"),
        emergency = str(root, "emergency"),
        cards = cardsIn(root.optJSONArray("cards")),
        unmetNeeds = root.optInt("unmet_needs"),
        composted = cardsIn(root.optJSONArray("composted")),
    )

    /** One pattern, exactly as the Core speaks it:
     *  {id, act_id, author, title, family, band, note,
     *  created_at}. */
    fun parsePattern(json: JSONObject): BenPattern = BenPattern(
        id = str(json, "id"),
        actId = str(json, "act_id", "actId"),
        author = str(json, "author"),
        title = str(json, "title"),
        family = str(json, "family"),
        band = str(json, "band").ifBlank { "errand" },
        note = if (json.isNull("note")) "" else json.optString("note"),
        createdAt = at(json, "created_at", "createdAt"),
        hearth = parseHearthRef(json.optJSONObject("hearth")),
    )

    private fun patternsIn(array: JSONArray?): List<BenPattern> {
        if (array == null) return emptyList()
        return (0 until array.length()).mapNotNull { index ->
            array.optJSONObject(index)?.let { parsePattern(it) }
        }
    }

    /** The patterns answer: {patterns: [pattern_json,
     *  newest first]} — every member's patterns. */
    fun parsePatterns(root: JSONObject): List<BenPattern> =
        patternsIn(root.optJSONArray("patterns"))

    fun parseAct(json: JSONObject): BenAct = BenAct(
        id = str(json, "id"),
        cardId = str(json, "card_id", "cardId"),
        title = str(json, "title"),
        family = str(json, "family"),
        band = str(json, "band").ifBlank { "errand" },
        answerer = str(json, "answerer"),
        helper = str(json, "helper"),
        receiver = str(json, "receiver"),
        state = str(json, "state").ifBlank { "open" },
        closePendingBy = optStr(json, "close_pending_by", "closePendingBy"),
        closeKeys = stringsIn(json.optJSONArray("close_keys")),
        witness = optStr(json, "witness"),
        thirdKeyForm = optStr(json, "third_key_form", "thirdKeyForm"),
        talkThreadId = optStr(json, "talk_thread_id", "talkThreadId"),
        createdAt = at(json, "created_at", "createdAt"),
        closedAt = at(json, "closed_at", "closedAt").takeIf { it > 0L },
        mintNotes = mintNotesIn(json.optJSONArray("mint_notes") ?: json.optJSONArray("mintNotes")),
        witnessClusterClosed = when {
            !json.isNull("witness_cluster_closed") -> json.optBoolean("witness_cluster_closed")
            !json.isNull("witnessClusterClosed") -> json.optBoolean("witnessClusterClosed")
            else -> null
        },
        hearth = parseHearthRef(json.optJSONObject("hearth")),
    )

    /** One mint note (§3.5), exactly as the Core speaks it:
     *  {member, role, amount, minted, rest, words}. */
    fun parseMintNote(json: JSONObject): BenMintNote = BenMintNote(
        member = str(json, "member"),
        role = str(json, "role"),
        amount = at(json, "amount"),
        minted = at(json, "minted"),
        rest = optStr(json, "rest"),
        words = if (json.isNull("words")) "" else json.optString("words"),
    )

    private fun mintNotesIn(array: JSONArray?): List<BenMintNote> {
        if (array == null) return emptyList()
        return (0 until array.length()).mapNotNull { index ->
            array.optJSONObject(index)?.let { parseMintNote(it) }
        }
    }

    /** One suspension record, exactly as the Core speaks
     *  it: {member, by, reason, at, lifted_by, lifted_at,
     *  standing}. */
    fun parseSuspension(json: JSONObject): BenSuspension = BenSuspension(
        member = str(json, "member"),
        by = str(json, "by"),
        reason = if (json.isNull("reason")) "" else json.optString("reason"),
        at = at(json, "at"),
        liftedBy = optStr(json, "lifted_by", "liftedBy"),
        liftedAt = at(json, "lifted_at", "liftedAt").takeIf { it > 0L },
        standing = json.optBoolean("standing"),
    )

    private fun suspensionsIn(array: JSONArray?): List<BenSuspension> {
        if (array == null) return emptyList()
        return (0 until array.length()).mapNotNull { index ->
            array.optJSONObject(index)?.let { parseSuspension(it) }
        }
    }

    /** The suspensions answer: {suspensions: [...]} — the
     *  public record, newest first, in the Core's order. */
    fun parseSuspensions(root: JSONObject): List<BenSuspension> =
        suspensionsIn(root.optJSONArray("suspensions"))

    private fun actsIn(array: JSONArray?): List<BenAct> {
        if (array == null) return emptyList()
        return (0 until array.length()).mapNotNull { index ->
            array.optJSONObject(index)?.let { parseAct(it) }
        }
    }

    private fun stringsIn(array: JSONArray?): List<String> {
        if (array == null) return emptyList()
        return (0 until array.length()).mapNotNull { index ->
            array.optString(index)?.takeIf { it.isNotBlank() }
        }
    }

    /** The accept answer: {act, talk_thread_id, thread_opened}. */
    fun parseAcceptAnswer(root: JSONObject): BenAcceptAnswer = BenAcceptAnswer(
        act = parseAct(root.optJSONObject("act") ?: root),
        talkThreadId = optStr(root, "talk_thread_id", "talkThreadId"),
        threadOpened = root.optBoolean("thread_opened"),
    )

    /**
     * One Standing line. Only the ledger's own fields are
     * read: a money-shaped field (amount_dollars, price,
     * balance…) or a rating-shaped one (rating, stars, score)
     * in the answer is ignored whole — Standing is a record
     * of acts, not money and not a rating.
     */
    fun parseStandingLine(json: JSONObject): BenStandingLine = BenStandingLine(
        id = str(json, "id"),
        actId = str(json, "act_id", "actId"),
        member = str(json, "member"),
        amount = at(json, "amount"),
        band = str(json, "band"),
        role = str(json, "role"),
        witnesses = stringsIn(json.optJSONArray("witnesses")),
        closedAt = at(json, "closed_at", "closedAt"),
    )

    private fun linesIn(array: JSONArray?): List<BenStandingLine> {
        if (array == null) return emptyList()
        return (0 until array.length()).mapNotNull { index ->
            array.optJSONObject(index)?.let { parseStandingLine(it) }
        }
    }

    /** The close answer: {act, minted, close_pending}. The
     *  minted lines stand only when the second key turned. */
    fun parseCloseAnswer(root: JSONObject): BenCloseAnswer = BenCloseAnswer(
        act = parseAct(root.optJSONObject("act") ?: root),
        minted = linesIn(root.optJSONArray("minted")),
        closePending = when {
            !root.isNull("close_pending") -> root.optBoolean("close_pending")
            !root.isNull("closePending") -> root.optBoolean("closePending")
            else -> false
        },
    )

    /** The Book answer: {member, acts, standing?} — the
     *  standing total rides only a member's own reading. */
    fun parseBook(root: JSONObject): BenBook = BenBook(
        member = str(root, "member"),
        acts = actsIn(root.optJSONArray("acts")),
        standing = if (root.isNull("standing")) null else root.optLong("standing"),
        patterns = patternsIn(root.optJSONArray("patterns")),
    )

    /** The standing answer: {member, total, lines}. The
     *  total is the ledger's own sum, read as spoken. */
    fun parseStanding(root: JSONObject): BenStanding = BenStanding(
        member = str(root, "member"),
        total = root.optLong("total"),
        lines = linesIn(root.optJSONArray("lines")),
        mintSuspended = when {
            !root.isNull("mint_suspended") -> root.optBoolean("mint_suspended")
            !root.isNull("mintSuspended") -> root.optBoolean("mintSuspended")
            else -> false
        },
        suspension = root.optJSONObject("suspension")?.let { parseSuspension(it) },
    )

    /** One act in the mine answer, exactly as the Core
     *  speaks it: {id, card_id, title, family, kind, band,
     *  other, role, state, close_pending_by, third_key_form,
     *  witness, created_at}. */
    fun parseMineAct(json: JSONObject): BenMineAct = BenMineAct(
        id = str(json, "id"),
        cardId = str(json, "card_id", "cardId"),
        title = str(json, "title"),
        family = str(json, "family"),
        kind = str(json, "kind"),
        band = str(json, "band").ifBlank { "errand" },
        other = str(json, "other"),
        role = str(json, "role"),
        state = str(json, "state").ifBlank { "open" },
        closePendingBy = optStr(json, "close_pending_by", "closePendingBy"),
        thirdKeyForm = optStr(json, "third_key_form", "thirdKeyForm"),
        witness = optStr(json, "witness"),
        createdAt = at(json, "created_at", "createdAt"),
    )

    private fun mineActsIn(array: JSONArray?): List<BenMineAct> {
        if (array == null) return emptyList()
        return (0 until array.length()).mapNotNull { index ->
            array.optJSONObject(index)?.let { parseMineAct(it) }
        }
    }

    /** The mine answer: {member, acts} — the caller's open
     *  acts only; closed acts are the Book's and the Core
     *  never sends them here. */
    fun parseMine(root: JSONObject): BenMine = BenMine(
        member = str(root, "member"),
        acts = mineActsIn(root.optJSONArray("acts")),
    )

    /** One gift entry, exactly as the Core speaks it:
     *  {gift, label, answer, state, card, lit_at}. */
    fun parseGift(json: JSONObject): BenGift = BenGift(
        gift = str(json, "gift"),
        label = str(json, "label"),
        answer = if (json.isNull("answer")) null else optStr(json, "answer"),
        state = str(json, "state").ifBlank { "rested" },
        card = if (json.isNull("card")) null
            else json.optJSONObject("card")?.let { parseCard(it) },
        litAt = at(json, "lit_at", "litAt").takeIf { it > 0L },
    )

    private fun giftsIn(array: JSONArray?): List<BenGift> {
        if (array == null) return emptyList()
        return (0 until array.length()).mapNotNull { index ->
            array.optJSONObject(index)?.let { parseGift(it) }
        }
    }

    /** The gifts answer: {member, gifts: [...]} — the
     *  member's three door answers and each gift's
     *  rested/lit state (§1.3). */
    fun parseGifts(root: JSONObject): List<BenGift> =
        giftsIn(root.optJSONArray("gifts"))

    /** The light body: the band always rides; the board
     *  rides only when one is named. */
    fun buildLightBody(board: String?, band: String): JSONObject {
        val json = JSONObject().put("band", band)
        if (!board.isNullOrBlank()) json.put("board", board.trim())
        return json
    }

    /** The composer body, exactly as the Core takes it:
     *  kind, family (the §2 head), gift, title, words, band —
     *  all wire names, all from the pickers. */
    fun buildCreateBody(
        kind: String,
        family: String,
        gift: String,
        title: String,
        words: String,
        band: String,
        board: String? = null,
        expiresInDays: Int? = null,
        hearthId: String? = null,
    ): JSONObject {
        val json = JSONObject()
            .put("kind", kind)
            .put("family", family)
            .put("gift", gift)
            .put("title", title)
            .put("band", band)
        if (words.isNotBlank()) json.put("words", words)
        if (!board.isNullOrBlank()) json.put("board", board)
        if (expiresInDays != null) json.put("expires_in_days", expiresInDays)
        if (!hearthId.isNullOrBlank()) json.put("hearth", hearthId)
        return json
    }

    /** The raise-a-hearth body (§6): the place rides only
     *  when one is named; the name, the neighbourhood, and
     *  the about words always ride. */
    fun buildHearthBody(
        place: String?,
        name: String,
        neighborhood: String,
        about: String,
    ): JSONObject {
        val json = JSONObject()
            .put("name", name)
            .put("neighborhood", neighborhood)
            .put("about", about)
        if (!place.isNullOrBlank()) json.put("place", place.trim())
        return json
    }

    /** The fall body (§6): the stated reason alone rides. */
    fun buildFallBody(reason: String): JSONObject =
        JSONObject().put("reason", reason)

    /** The pattern body: the note alone rides. */
    fun buildPatternBody(note: String): JSONObject =
        JSONObject().put("note", note)

    /** The accept body: the chosen answer's act, when the
     *  author picked one. Unpicked, the field stays out and
     *  the Core takes the one answer that stands. */
    fun buildAcceptBody(actId: String?): JSONObject {
        val json = JSONObject()
        if (!actId.isNullOrBlank()) json.put("act_id", actId)
        return json
    }

    /** The close body: a named witness rides on any band's
     *  close only when the closer named one. No witness
     *  named on a Day close is the pair form — the record
     *  labels which form it took. */
    fun buildCloseBody(witness: String?): JSONObject {
        val json = JSONObject()
        if (!witness.isNullOrBlank()) json.put("witness", witness.trim())
        return json
    }
}
