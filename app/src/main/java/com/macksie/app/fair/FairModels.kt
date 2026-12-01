package com.macksie.app.fair

import org.json.JSONArray
import org.json.JSONObject
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale

/**
 * THE FAIR — SLICE S1: THE STORAGE MARKET (COMPUTE-AND-
 * STORAGE-MARKET.md §2 + §4, the app half). Members sell
 * spare disk on their own nodes to other members: a standing
 * offer, a contract, sealed envelopes, a standing proof
 * record, and a monthly settlement that is RECORDED, never
 * moved.
 *
 * The wire shapes are the Core's own (core/src/market.rs,
 * contract_json / offer_json), parsed null-tolerantly in the
 * house style: a missing field is an empty one, never a
 * crash.
 *
 * Prices are FREE-FORM (the founder retired the fixed steps
 * on 2026-11-29): an offer's price is the seller's own words
 * or number, carried exactly as written — nothing here
 * rounds it, snaps it, or reads a number out of it.
 */

/** One member's witnessed holding record (§2.2): months
 *  held, proofs answered, proofs missed — COUNTS, computed
 *  by the Core from the proof and settlement records, never
 *  written by the seller. */
data class FairHolding(
    val monthsHeld: Long,
    val proofsAnswered: Long,
    val proofsMissed: Long,
)

/** One standing offer on the board (§2.2): who, how much
 *  room in all, how much room is still free, the price AS
 *  WRITTEN, the trickle this node accepts, the minimum
 *  term, and the holder's witnessed record. */
data class FairOffer(
    val member: String,
    val gibOffered: Double,
    val gibFree: Double,
    val price: String,
    val trickleGibDay: Double,
    val minMonths: Long,
    val createdAt: Long,
    val holding: FairHolding,
)

/** The §2.5 exit ceremony standing on a contract: when
 *  notice was given, and until when the window runs. */
data class FairExit(
    val noticeAt: Long,
    val ceremonyUntil: Long,
)

/** One month's recorded settlement (§2.4): the fact,
 *  recorded. Amount as written, the payment hash (the
 *  receipt), and the month's proof rate at settle time.
 *  No money moved through this record. */
data class FairSettledMonth(
    val amount: String,
    val paymentHash: String,
    val proofRate: Double,
    val at: Long,
)

/** One storage contract (§2.2), either side. States in the
 *  Core's words: proposed | active | settling | closed |
 *  lost. [envelopeChunks] is the COUNT the roads answer —
 *  the chunk hashes themselves never ride this road.
 *  [proofsAnswered] / [proofsMissed] are the counts; the
 *  rate is answered / issued, derived from them. */
data class FairContract(
    val id: String,
    val buyer: String,
    val holder: String,
    val gib: Double,
    val price: String,
    val months: Long,
    val trickleGibDay: Double,
    val state: String,
    val envelopeId: String?,
    val envelopeChunks: Int,
    val exit: FairExit?,
    val settledMonths: List<FairSettledMonth>,
    val proofsAnswered: Long,
    val proofsMissed: Long,
    val proofRate: Double,
    val holderDarkSince: Long?,
    val replacesId: String?,
    val declined: Boolean,
    val createdAt: Long,
) {
    /** Proofs issued in all: answered + missed. */
    val proofsIssued: Long get() = proofsAnswered + proofsMissed

    /** I hold this copy (I am the holder). */
    fun iHold(me: String): Boolean = holder == me

    /** This copy is held for me (I am the buyer). */
    fun heldForMe(me: String): Boolean = buyer == me
}

/** Plain words for the Fair: every face explains itself in
 *  one plain sentence; states are said in short, plain
 *  words; the Core's sentences are carried whole. Pure, so
 *  the suites can hold every sentence to the design. */
object FairWords {

    /** The room's home sentence (the presentation law: one
     *  plain sentence that says what the room is). */
    const val HOME_SENTENCE =
        "Members sell spare room on their own computers here. You pay the member, not the kingdom."

    /** The board's own sentence. */
    const val BOARD_SENTENCE =
        "These members offer room on their own computers. The price is each member's own words."

    /** Honesty line 1 (§2.1), standing where offers are
     *  made: what is sold is EXTRA copies and extra room —
     *  the free inviter copy is a gift and is never sold. */
    const val FREE_COPY_SENTENCE =
        "Your first copy is a gift from the member who invited you. It is never sold. " +
            "Only extra copies and extra room are sold here."

    /** Honesty line 2 (§2.4), standing at the settle act:
     *  settlement RECORDS that a payment happened — no
     *  money moves inside Macksie. */
    const val SETTLE_SENTENCE =
        "The kingdom keeps the record. The money itself travels outside."

    /** Honesty line 3 (§2.3): a holder who stops answering
     *  proofs stops being paid — said where proof counts
     *  stand. */
    const val PROOF_SENTENCE =
        "A holder who stops answering proofs stops being paid."

    /** The Core's family sentence, verbatim. Family
     *  accounts are refused at every Fair road. */
    const val FAMILY_SENTENCE =
        "A family member cannot use the Fair. The family version has no storage market."

    /** A contract's state in plain words. */
    fun stateWords(contract: FairContract): String = when (contract.state) {
        "proposed" -> "Waiting. The holder has not answered yet."
        "active" -> "Standing. The copy is held."
        "settling" -> "Leaving. The leaving time is running."
        "closed" ->
            if (contract.declined) "Closed. The holder said no."
            else "Closed. This contract has ended."
        "lost" -> "Lost. The holder stopped answering, and this copy is gone."
        else -> contract.state
    }

    /** The proof rate as counts, in plain numbers:
     *  answered / issued. */
    fun proofWords(contract: FairContract): String =
        "Proofs answered: ${contract.proofsAnswered} of ${contract.proofsIssued}. " +
            "Proofs missed: ${contract.proofsMissed}."

    /** A holder's witnessed record on the board, as counts. */
    fun holdingWords(holding: FairHolding): String =
        "Months held: ${holding.monthsHeld}. " +
            "Proofs answered: ${holding.proofsAnswered}. " +
            "Proofs missed: ${holding.proofsMissed}."

    /** GiB in plain words: whole numbers stand whole, a
     *  part stands with one figure after the point. */
    fun gibWords(gib: Double): String =
        if (gib == gib.toLong().toDouble()) "${gib.toLong()} GiB"
        else String.format(Locale.US, "%.1f GiB", gib)

    /** A trickle rate in plain words. */
    fun trickleWords(gibDay: Double): String = "${gibWords(gibDay)} a day"

    /** A day, in plain words: 29 November 2026. */
    fun dateWords(epochSeconds: Long): String {
        if (epochSeconds <= 0L) return ""
        return runCatching {
            DateTimeFormatter.ofPattern("d MMMM yyyy", Locale.ENGLISH)
                .withZone(ZoneId.systemDefault())
                .format(Instant.ofEpochSecond(epochSeconds))
        }.getOrDefault("")
    }

    /**
     * The leaving ceremony, said plainly FROM THE
     * CONTRACT'S OWN FIELDS (§2.5): the notice stands for
     * 30 days, and during that time the data leaves at the
     * fast rate. While the window runs, its end date is
     * named from the record. Before it begins, the close
     * act's own words say what pressing it starts.
     */
    fun ceremonyWords(contract: FairContract): String {
        val exit = contract.exit
        return if (contract.state == "settling" && exit != null) {
            "The leaving time is running. Notice was given on ${dateWords(exit.noticeAt)}. " +
                "The data leaves at the fast rate until ${dateWords(exit.ceremonyUntil)}. " +
                "Then this contract can close."
        } else {
            "To leave early is a ceremony: 30 days of notice, and during those days " +
                "the data leaves at the fast rate."
        }
    }

    /** What the close act will do, said before it is
     *  pressed, from the contract's own state and term. */
    fun closeWords(contract: FairContract, nowSeconds: Long): String {
        val termEnd = contract.createdAt +
            contract.months * 30L * 86_400L
        return when {
            contract.state == "proposed" ->
                "Closing now ends this wait. No copy was made."
            contract.state == "settling" -> ceremonyWords(contract)
            nowSeconds >= termEnd ->
                "The term has ended. Closing now ends this contract."
            else -> ceremonyWords(contract)
        }
    }

    /**
     * THE CENTRE LINE (design §4): the centre jewel gains a
     * line — market-held for others: N GiB, and the names
     * the member holds market copies with. Computed here,
     * client-side, from contracts/mine: a contract counts
     * while it stands (proposed, standing, or leaving) and
     * I am its holder. Closed, lost, and declined contracts
     * hold nothing. With no standing market holding, the
     * line says so plainly.
     */
    fun centreLine(contracts: List<FairContract>, me: String): String {
        val holding = contracts.filter { contract ->
            contract.holder == me &&
                contract.state in setOf("proposed", "active", "settling")
        }
        if (holding.isEmpty()) return "You hold no market copies for others."
        val total = holding.sumOf { it.gib }
        val names = holding.map { it.buyer }.distinct()
        return "Market-held for others: ${gibWords(total)} · " +
            "you hold market copies with: ${names.joinToString(", ")}"
    }

    /** The other line of the centre pair: the market copies
     *  held FOR me, while they stand. */
    fun centreHeldForMeLine(contracts: List<FairContract>, me: String): String {
        val held = contracts.filter { contract ->
            contract.buyer == me &&
                contract.state in setOf("proposed", "active", "settling")
        }
        if (held.isEmpty()) return "No market copy is held for you."
        val total = held.sumOf { it.gib }
        val names = held.map { it.holder }.distinct()
        return "Market copies held for you: ${gibWords(total)} · " +
            "held by: ${names.joinToString(", ")}"
    }
}

object FairWire {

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

    private fun num(json: JSONObject, vararg names: String): Double {
        for (name in names) {
            if (!json.isNull(name)) {
                val raw = json.opt(name) ?: continue
                when (raw) {
                    is Number -> return raw.toDouble()
                    is String -> raw.toDoubleOrNull()?.let { return it }
                }
            }
        }
        return 0.0
    }

    private fun long(json: JSONObject, vararg names: String): Long {
        for (name in names) {
            if (!json.isNull(name)) {
                val raw = json.opt(name) ?: continue
                when (raw) {
                    is Number -> return raw.toLong()
                    is String -> raw.toLongOrNull()?.let { return it }
                }
            }
        }
        return 0L
    }

    private fun at(json: JSONObject, vararg names: String): Long {
        val value = long(json, *names)
        return if (value > 10_000_000_000L) value / 1000 else value
    }

    fun parseHolding(json: JSONObject?): FairHolding = FairHolding(
        monthsHeld = json?.let { long(it, "months_held", "monthsHeld") } ?: 0L,
        proofsAnswered = json?.let { long(it, "proofs_answered", "proofsAnswered") } ?: 0L,
        proofsMissed = json?.let { long(it, "proofs_missed", "proofsMissed") } ?: 0L,
    )

    /** One offer as the board answers it. The price is read
     *  as the string the seller wrote — never as a number,
     *  never re-formed. */
    fun parseOffer(json: JSONObject): FairOffer = FairOffer(
        member = str(json, "member"),
        gibOffered = num(json, "gib_offered", "gibOffered"),
        gibFree = num(json, "gib_free", "gibFree"),
        price = if (json.isNull("price")) "" else json.opt("price")?.toString() ?: "",
        trickleGibDay = num(json, "trickle_gib_day", "trickleGibDay"),
        minMonths = long(json, "min_months", "minMonths"),
        createdAt = at(json, "created_at", "createdAt"),
        holding = parseHolding(json.optJSONObject("holding")),
    )

    private fun offersIn(array: JSONArray?): List<FairOffer> {
        if (array == null) return emptyList()
        return (0 until array.length()).mapNotNull { index ->
            array.optJSONObject(index)?.let { parseOffer(it) }
        }
    }

    /** The board answer: {offers: [...]} — chronological,
     *  the Core's order, kept. */
    fun parseBoard(root: JSONObject): List<FairOffer> =
        offersIn(root.optJSONArray("offers"))

    fun parseExit(json: JSONObject?): FairExit? {
        if (json == null) return null
        return FairExit(
            noticeAt = at(json, "notice_at", "noticeAt"),
            ceremonyUntil = at(json, "ceremony_until", "ceremonyUntil"),
        )
    }

    fun parseSettledMonth(json: JSONObject): FairSettledMonth = FairSettledMonth(
        amount = if (json.isNull("amount")) "" else json.opt("amount")?.toString() ?: "",
        paymentHash = str(json, "payment_hash", "paymentHash"),
        proofRate = num(json, "proof_rate", "proofRate"),
        at = at(json, "at"),
    )

    private fun settledIn(array: JSONArray?): List<FairSettledMonth> {
        if (array == null) return emptyList()
        return (0 until array.length()).mapNotNull { index ->
            array.optJSONObject(index)?.let { parseSettledMonth(it) }
        }
    }

    /** One contract as the roads answer it, with its proof
     *  counts. The price rides exactly as written. */
    fun parseContract(json: JSONObject): FairContract = FairContract(
        id = str(json, "id"),
        buyer = str(json, "buyer"),
        holder = str(json, "holder"),
        gib = num(json, "gib"),
        price = if (json.isNull("price")) "" else json.opt("price")?.toString() ?: "",
        months = long(json, "months"),
        trickleGibDay = num(json, "trickle_gib_day", "trickleGibDay"),
        state = str(json, "state").ifBlank { "proposed" },
        envelopeId = optStr(json, "envelope_id", "envelopeId"),
        envelopeChunks = long(json, "envelope_chunks", "envelopeChunks").toInt(),
        exit = parseExit(json.optJSONObject("exit")),
        settledMonths = settledIn(json.optJSONArray("settled_months")),
        proofsAnswered = long(json, "proofs_answered", "proofsAnswered"),
        proofsMissed = long(json, "proofs_missed", "proofsMissed"),
        proofRate = num(json, "proof_rate", "proofRate"),
        holderDarkSince = at(json, "holder_dark_since", "holderDarkSince").takeIf { it > 0L },
        replacesId = optStr(json, "replaces_id", "replacesId"),
        declined = json.optBoolean("declined"),
        createdAt = at(json, "created_at", "createdAt"),
    )

    private fun contractsIn(array: JSONArray?): List<FairContract> {
        if (array == null) return emptyList()
        return (0 until array.length()).mapNotNull { index ->
            array.optJSONObject(index)?.let { parseContract(it) }
        }
    }

    /** The mine answer: {contracts: [...]} — both sides,
     *  newest first, the Core's order, kept. */
    fun parseMine(root: JSONObject): List<FairContract> =
        contractsIn(root.optJSONArray("contracts"))

    /** The offer body, exactly as the Core takes it. The
     *  price rides as the member wrote it — the same string,
     *  untrimmed by any step, unparsed as a number. */
    fun buildOfferBody(
        gibOffered: Double,
        price: String,
        trickleGibDay: Double,
        minMonths: Long,
    ): JSONObject = JSONObject()
        .put("gib_offered", gibOffered)
        .put("price", price)
        .put("trickle_gib_day", trickleGibDay)
        .put("min_months", minMonths)

    /** The propose body: the holder, the room, the term,
     *  the trickle — and, only when named, the envelope and
     *  the lost contract this one replaces. */
    fun buildProposeBody(
        holder: String,
        gib: Double,
        months: Long,
        trickleGibDay: Double,
        envelopeId: String? = null,
        replacesId: String? = null,
    ): JSONObject {
        val json = JSONObject()
            .put("holder", holder)
            .put("gib", gib)
            .put("months", months)
            .put("trickle_gib_day", trickleGibDay)
        if (!envelopeId.isNullOrBlank()) json.put("envelope_id", envelopeId)
        if (!replacesId.isNullOrBlank()) json.put("replaces_id", replacesId)
        return json
    }

    /** The envelope body: the package id and its sealed
     *  chunks' hashes — hashes only, never bytes. */
    fun buildEnvelopeBody(envelopeId: String, chunkHashes: List<String>): JSONObject =
        JSONObject()
            .put("envelope_id", envelopeId)
            .put("chunk_hashes", JSONArray(chunkHashes))

    /** The settle body: the amount as written and the
     *  payment hash — the receipt. The record of a payment,
     *  never the payment itself. */
    fun buildSettleBody(amount: String, paymentHash: String): JSONObject =
        JSONObject()
            .put("amount", amount)
            .put("payment_hash", paymentHash)
}
