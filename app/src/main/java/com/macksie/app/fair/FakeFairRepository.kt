package com.macksie.app.fair

import kotlinx.coroutines.delay
import java.util.UUID

/**
 * The sandbox Fair: the whole S1 road walked locally, in
 * the Core's own shapes — one offer per member (publishing
 * replaces), the price carried exactly as written, a
 * proposal at the offer's price, the holder's accept and
 * decline, the envelope index, the settlement record with
 * its proof rate read at settle time, and the close: at
 * term it ends; early it begins the ceremony (30 days of
 * notice on the record); inside the window a second close
 * refuses in the Core's own words. The two-person test
 * world: I am [me], and one offer from the other member
 * already stands.
 */
class FakeFairRepository(
    private val me: String = "knight",
    private val members: Set<String> = setOf("knight", "dame"),
) : FairRepository {

    private val other: String = members.firstOrNull { it != me } ?: "dame"
    private var clock = 1_796_000_000L
    private val offers = mutableListOf<FairOffer>()
    private val contracts = mutableListOf<FairContract>()

    init {
        offers += FairOffer(
            member = other,
            gibOffered = 100.0,
            gibFree = 100.0,
            price = "a song and $7.25",
            trickleGibDay = 2.0,
            minMonths = 1L,
            createdAt = clock,
            holding = FairHolding(monthsHeld = 3L, proofsAnswered = 40L, proofsMissed = 2L),
        )
    }

    private fun freeOf(member: String, offered: Double): Double {
        val reserved = contracts
            .filter {
                it.holder == member &&
                    it.state in setOf("proposed", "active", "settling")
            }
            .sumOf { it.gib }
        return (offered - reserved).coerceAtLeast(0.0)
    }

    private fun recordOf(member: String): FairHolding {
        val held = contracts.filter { it.holder == member }
        return FairHolding(
            monthsHeld = held.sumOf { it.settledMonths.size.toLong() },
            proofsAnswered = held.sumOf { it.proofsAnswered },
            proofsMissed = held.sumOf { it.proofsMissed },
        )
    }

    private fun withBoardFacts(offer: FairOffer): FairOffer = offer.copy(
        gibFree = freeOf(offer.member, offer.gibOffered),
        holding = if (offer.member == other) {
            // The seeded holder keeps its witnessed record
            // until its own contracts speak.
            val computed = recordOf(offer.member)
            if (computed.proofsAnswered == 0L && computed.proofsMissed == 0L) {
                offer.holding
            } else {
                computed
            }
        } else {
            recordOf(offer.member)
        },
    )

    override suspend fun board(): List<FairOffer> {
        delay(30)
        return offers.sortedBy { it.createdAt }.map { withBoardFacts(it) }
    }

    override suspend fun publishOffer(
        gibOffered: Double,
        price: String,
        trickleGibDay: Double,
        minMonths: Long,
    ): FairOffer {
        delay(30)
        require(gibOffered > 0.0) { "An offer names how many GiB it holds, above none." }
        val clean = price.trim()
        require(clean.isNotEmpty() && clean.length <= 80) {
            "A price is written plainly, in a few letters."
        }
        require(trickleGibDay > 0.0 && trickleGibDay <= 10.0) {
            "The trickle is at most 10.0 GiB a day — the kingdom's pacing law, not a tier."
        }
        val offer = FairOffer(
            member = me,
            gibOffered = gibOffered,
            gibFree = freeOf(me, gibOffered),
            price = clean,
            trickleGibDay = trickleGibDay,
            minMonths = minMonths,
            createdAt = ++clock,
            holding = recordOf(me),
        )
        offers.removeAll { it.member == me }
        offers += offer
        return offer
    }

    override suspend fun removeMyOffer() {
        delay(30)
        val before = offers.size
        offers.removeAll { it.member == me }
        check(offers.size != before) { "No such offer." }
    }

    override suspend fun propose(
        holder: String,
        gib: Double,
        months: Long,
        trickleGibDay: Double,
        envelopeId: String?,
        replacesId: String?,
    ): FairContract {
        delay(30)
        require(holder != me) { "A member does not rent their own shelf." }
        require(gib > 0.0) { "A contract names how many GiB it holds, above none." }
        require(months >= 1L) { "A contract names its term in months, at least one." }
        val offer = offers.firstOrNull { it.member == holder }
            ?: throw IllegalStateException("No such offer.")
        require(gib <= offer.gibOffered) { "That shelf does not offer so many GiB." }
        require(months >= offer.minMonths) {
            "That shelf asks a term of at least ${offer.minMonths} months."
        }
        require(trickleGibDay <= offer.trickleGibDay) {
            "That shelf accepts a slower trickle than that."
        }
        if (replacesId != null) {
            val lost = contracts.firstOrNull { it.id == replacesId && it.buyer == me }
                ?: throw IllegalStateException("No such contract.")
            check(lost.state == "lost") {
                "Only a lost copy is re-replicated. That contract does not stand lost."
            }
        }
        val contract = FairContract(
            id = UUID.randomUUID().toString(),
            buyer = me,
            holder = holder,
            gib = gib,
            price = offer.price,
            months = months,
            trickleGibDay = trickleGibDay,
            state = "proposed",
            envelopeId = envelopeId,
            envelopeChunks = 0,
            exit = null,
            settledMonths = emptyList(),
            proofsAnswered = 0L,
            proofsMissed = 0L,
            proofRate = 1.0,
            holderDarkSince = null,
            replacesId = replacesId,
            declined = false,
            createdAt = ++clock,
        )
        contracts += contract
        return contract
    }

    override suspend fun accept(contractId: String): FairContract {
        delay(30)
        val contract = find(contractId)
        check(contract.holder == me) { "No such contract." }
        check(contract.state == "proposed") { "That contract is not waiting for an answer." }
        return replace(contract.copy(state = "active"))
    }

    override suspend fun decline(contractId: String): FairContract {
        delay(30)
        val contract = find(contractId)
        check(contract.holder == me) { "No such contract." }
        check(contract.state == "proposed") { "That contract is not waiting for an answer." }
        return replace(contract.copy(state = "closed", declined = true))
    }

    override suspend fun registerEnvelope(
        contractId: String,
        envelopeId: String,
        chunkHashes: List<String>,
    ): FairContract {
        delay(30)
        require(chunkHashes.all { hash ->
            hash.length == 64 && hash.all { it.isDigit() || it in 'a'..'f' || it in 'A'..'F' }
        }) { "An envelope's chunks are named by their SHA-256 hashes." }
        val contract = find(contractId)
        check(contract.buyer == me) { "No such contract." }
        check(contract.state == "proposed" || contract.state == "active") {
            "That contract no longer takes an envelope."
        }
        return replace(
            contract.copy(envelopeId = envelopeId, envelopeChunks = chunkHashes.size),
        )
    }

    override suspend fun contractsMine(): List<FairContract> {
        delay(30)
        return contracts
            .filter { it.buyer == me || it.holder == me }
            .sortedByDescending { it.createdAt }
    }

    override suspend fun settle(
        contractId: String,
        amount: String,
        paymentHash: String,
    ): FairContract {
        delay(30)
        val cleanAmount = amount.trim()
        require(cleanAmount.isNotEmpty() && cleanAmount.length <= 80) {
            "A settlement's amount is written plainly, in a few letters."
        }
        val cleanHash = paymentHash.trim()
        require(cleanHash.isNotEmpty() && cleanHash.length <= 200) {
            "A settlement carries its payment hash — the receipt."
        }
        val contract = find(contractId)
        check(contract.buyer == me) { "No such contract." }
        check(contract.state == "active" || contract.state == "settling") {
            "Only a standing contract settles a month."
        }
        val month = FairSettledMonth(
            amount = cleanAmount,
            paymentHash = cleanHash,
            proofRate = contract.proofRate,
            at = ++clock,
        )
        return replace(contract.copy(settledMonths = contract.settledMonths + month))
    }

    override suspend fun close(contractId: String): FairContract {
        delay(30)
        val contract = find(contractId)
        check(contract.buyer == me || contract.holder == me) { "No such contract." }
        val now = ++clock
        val termEnd = contract.createdAt + contract.months * 30L * 86_400L
        return when (contract.state) {
            "proposed" -> replace(contract.copy(state = "closed"))
            "active" -> if (now >= termEnd) {
                replace(contract.copy(state = "closed"))
            } else {
                replace(
                    contract.copy(
                        state = "settling",
                        exit = FairExit(noticeAt = now, ceremonyUntil = now + 30L * 86_400L),
                    ),
                )
            }
            "settling" -> {
                val until = contract.exit?.ceremonyUntil ?: 0L
                check(now >= until) {
                    "The exit ceremony is still running. The copy leaves when its window ends."
                }
                replace(contract.copy(state = "closed"))
            }
            else -> throw IllegalStateException("That contract already stands ended.")
        }
    }

    /** Seed a contract where I am the holder, waiting for
     *  my answer — the test world's second door, so the
     *  holder side can be walked without a second fake. */
    fun seedIncomingProposal(
        buyer: String = other,
        gib: Double = 5.0,
        months: Long = 3L,
        trickleGibDay: Double = 1.0,
        price: String = "two dollars a month",
    ): FairContract {
        val contract = FairContract(
            id = UUID.randomUUID().toString(),
            buyer = buyer,
            holder = me,
            gib = gib,
            price = price,
            months = months,
            trickleGibDay = trickleGibDay,
            state = "proposed",
            envelopeId = null,
            envelopeChunks = 0,
            exit = null,
            settledMonths = emptyList(),
            proofsAnswered = 0L,
            proofsMissed = 0L,
            proofRate = 1.0,
            holderDarkSince = null,
            replacesId = null,
            declined = false,
            createdAt = ++clock,
        )
        contracts += contract
        return contract
    }

    /** Seed a standing contract where I am the buyer and
     *  the other member holds for me — the state the real
     *  two-node road reaches after the holder accepts, so
     *  the settle act can be walked in the one-fake world. */
    fun seedStandingContractForMe(
        holder: String = other,
        gib: Double = 5.0,
        months: Long = 3L,
        trickleGibDay: Double = 1.0,
        price: String = "a song and $7.25",
    ): FairContract {
        val contract = FairContract(
            id = UUID.randomUUID().toString(),
            buyer = me,
            holder = holder,
            gib = gib,
            price = price,
            months = months,
            trickleGibDay = trickleGibDay,
            state = "active",
            envelopeId = null,
            envelopeChunks = 0,
            exit = null,
            settledMonths = emptyList(),
            proofsAnswered = 19L,
            proofsMissed = 1L,
            proofRate = 0.95,
            holderDarkSince = null,
            replacesId = null,
            declined = false,
            createdAt = ++clock,
        )
        contracts += contract
        return contract
    }

    private fun find(contractId: String): FairContract =
        contracts.firstOrNull { it.id == contractId }
            ?: throw IllegalStateException("No such contract.")

    private fun replace(contract: FairContract): FairContract {
        val index = contracts.indexOfFirst { it.id == contract.id }
        if (index >= 0) contracts[index] = contract
        return contract
    }
}
