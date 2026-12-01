package com.macksie.app.fair

import com.macksie.app.familymode.FamilyMode
import kotlinx.coroutines.runBlocking
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * THE FAIR wire (COMPUTE-AND-STORAGE-MARKET.md §2 + §4,
 * slice S1): the offers, the board, the contracts and the
 * settlement records exactly as the Core speaks them
 * (core/src/market.rs, offer_json / contract_json); the
 * request bodies in the Core's own wire names; and the
 * honesty pins — the price rides EXACTLY as written with
 * no step-snapping, the free copy is a gift and is never
 * sold, a settlement is a record and not a payment, a
 * holder who stops answering proofs stops being paid, and
 * the family version's space 21 stays ABSENT.
 */
class FairWireTest {

    private fun offerJson(
        member: String = "ada",
        price: String = "a song and $7.25",
    ): JSONObject = JSONObject(
        """
        {"member":"$member","gib_offered":100.0,"gib_free":95.0,
         "price":${JSONObject.quote(price)},"trickle_gib_day":2.0,"min_months":1,
         "created_at":1796000000,
         "holding":{"months_held":3,"proofs_answered":40,"proofs_missed":2}}
        """.trimIndent(),
    )

    private fun contractJson(
        state: String = "active",
        price: String = "a song and $7.25",
    ): JSONObject = JSONObject(
        """
        {"id":"ct-1","buyer":"bob","holder":"ada","gib":5.0,
         "price":${JSONObject.quote(price)},"months":3,"trickle_gib_day":1.0,
         "state":"$state","envelope_id":"bob-pkg-1","envelope_chunks":4,
         "exit":null,
         "settled_months":[{"amount":"$7.25","payment_hash":"deadbeef",
           "proof_rate":0.95,"at":1796100000}],
         "proofs_answered":19,"proofs_missed":1,"proof_rate":0.95,
         "holder_dark_since":null,"replaces_id":null,"declined":false,
         "created_at":1796000100}
        """.trimIndent(),
    )

    @Test fun boardAnswerCarriesOffersWithWitnessedCounts() {
        val board = FairWire.parseBoard(
            JSONObject().put(
                "offers",
                org.json.JSONArray(listOf(offerJson(), offerJson(member = "cy"))),
            ),
        )
        assertEquals(2, board.size)
        val ada = board[0]
        assertEquals("ada", ada.member)
        assertEquals(100.0, ada.gibOffered, 0.0)
        assertEquals(95.0, ada.gibFree, 0.0)
        assertEquals(2.0, ada.trickleGibDay, 0.0)
        assertEquals(1L, ada.minMonths)
        assertEquals(1796000000L, ada.createdAt)
        assertEquals(3L, ada.holding.monthsHeld)
        assertEquals(40L, ada.holding.proofsAnswered)
        assertEquals(2L, ada.holding.proofsMissed)
        assertEquals(
            "Months held: 3. Proofs answered: 40. Proofs missed: 2.",
            FairWords.holdingWords(ada.holding),
        )
    }

    @Test fun priceRidesExactlyAsWrittenWithNoStepSnapping() {
        // Free-form prices (the founder retired the fixed
        // steps on 2026-11-29): odd amounts, words, and a
        // bare zero all ride character for character — the
        // parser never reads a number out of the price and
        // never re-forms it.
        listOf(
            "a song and $7.25",
            "$7.33",
            "0",
            "free to a friend",
            "12 dollars and a cake",
            "  spaced words  ",
        ).forEach { written ->
            val offer = FairWire.parseOffer(offerJson(price = written))
            assertEquals(written, offer.price)
            val body = FairWire.buildOfferBody(10.0, written, 1.0, 1L)
            assertEquals(written, body.getString("price"))
            val contract = FairWire.parseContract(contractJson(price = written))
            assertEquals(written, contract.price)
        }
    }

    @Test fun offerBodyUsesTheCoresWireNamesExactly() {
        val body = FairWire.buildOfferBody(250.5, "ten dollars", 1.5, 2L)
        assertEquals(250.5, body.getDouble("gib_offered"), 0.0)
        assertEquals("ten dollars", body.getString("price"))
        assertEquals(1.5, body.getDouble("trickle_gib_day"), 0.0)
        assertEquals(2L, body.getLong("min_months"))
    }

    @Test fun contractParsesBothSidesProofsAndSettlement() {
        val contract = FairWire.parseContract(contractJson())
        assertEquals("ct-1", contract.id)
        assertEquals("bob", contract.buyer)
        assertEquals("ada", contract.holder)
        assertEquals(5.0, contract.gib, 0.0)
        assertEquals(3L, contract.months)
        assertEquals("active", contract.state)
        assertEquals("bob-pkg-1", contract.envelopeId)
        assertEquals(4, contract.envelopeChunks)
        assertNull(contract.exit)
        assertEquals(19L, contract.proofsAnswered)
        assertEquals(1L, contract.proofsMissed)
        assertEquals(20L, contract.proofsIssued)
        assertEquals(0.95, contract.proofRate, 0.0)
        assertFalse(contract.declined)
        assertEquals(1, contract.settledMonths.size)
        val month = contract.settledMonths[0]
        assertEquals("$7.25", month.amount)
        assertEquals("deadbeef", month.paymentHash)
        assertEquals(0.95, month.proofRate, 0.0)
        assertEquals(1796100000L, month.at)
        // The proof rate stands as counts, in plain numbers.
        assertEquals(
            "Proofs answered: 19 of 20. Proofs missed: 1.",
            FairWords.proofWords(contract),
        )
        assertEquals("Standing. The copy is held.", FairWords.stateWords(contract))
    }

    @Test fun mineAnswerCarriesBothSides() {
        val mine = FairWire.parseMine(
            JSONObject().put(
                "contracts",
                org.json.JSONArray(
                    listOf(
                        contractJson(),
                        contractJson(state = "proposed"),
                    ),
                ),
            ),
        )
        assertEquals(2, mine.size)
        assertEquals("active", mine[0].state)
        assertEquals("proposed", mine[1].state)
    }

    @Test fun proposeBodyNamesOnlyWhatIsNamed() {
        val plain = FairWire.buildProposeBody("ada", 5.0, 3L, 1.0)
        assertEquals("ada", plain.getString("holder"))
        assertEquals(5.0, plain.getDouble("gib"), 0.0)
        assertEquals(3L, plain.getLong("months"))
        assertEquals(1.0, plain.getDouble("trickle_gib_day"), 0.0)
        assertFalse(plain.has("envelope_id"))
        assertFalse(plain.has("replaces_id"))
        val full = FairWire.buildProposeBody("ada", 5.0, 3L, 1.0, "pkg-9", "ct-lost")
        assertEquals("pkg-9", full.getString("envelope_id"))
        assertEquals("ct-lost", full.getString("replaces_id"))
    }

    @Test fun envelopeBodyCarriesHashesOnly() {
        val hash = "a".repeat(64)
        val body = FairWire.buildEnvelopeBody("pkg-1", listOf(hash))
        assertEquals("pkg-1", body.getString("envelope_id"))
        val hashes = body.getJSONArray("chunk_hashes")
        assertEquals(1, hashes.length())
        assertEquals(hash, hashes.getString(0))
    }

    @Test fun settleBodyIsTheRecordShape() {
        val body = FairWire.buildSettleBody("seven dollars", "cafe0123")
        assertEquals("seven dollars", body.getString("amount"))
        assertEquals("cafe0123", body.getString("payment_hash"))
        // The record carries no money-moving field at all.
        assertEquals(2, body.length())
    }

    @Test fun statesAreSaidInPlainWords() {
        assertEquals(
            "Waiting. The holder has not answered yet.",
            FairWords.stateWords(FairWire.parseContract(contractJson(state = "proposed"))),
        )
        assertEquals(
            "Leaving. The leaving time is running.",
            FairWords.stateWords(FairWire.parseContract(contractJson(state = "settling"))),
        )
        assertEquals(
            "Lost. The holder stopped answering, and this copy is gone.",
            FairWords.stateWords(FairWire.parseContract(contractJson(state = "lost"))),
        )
        val declined = FairWire.parseContract(
            contractJson(state = "closed").put("declined", true),
        )
        assertEquals("Closed. The holder said no.", FairWords.stateWords(declined))
        val closed = FairWire.parseContract(contractJson(state = "closed"))
        assertEquals("Closed. This contract has ended.", FairWords.stateWords(closed))
    }

    @Test fun ceremonyWordsComeFromTheContractsOwnFields() {
        val settling = FairWire.parseContract(
            contractJson(state = "settling").put(
                "exit",
                JSONObject()
                    .put("notice_at", 1796000000L)
                    .put("ceremony_until", 1796000000L + 30L * 86_400L),
            ),
        )
        val words = FairWords.ceremonyWords(settling)
        assertTrue(words.contains("The leaving time is running."))
        assertTrue(words.contains("The data leaves at the fast rate until"))
        assertTrue(words.contains(FairWords.dateWords(1796000000L + 30L * 86_400L)))
        // Before the ceremony begins, the plain shape of it:
        // 30 days of notice, the fast rate while it runs.
        val active = FairWire.parseContract(contractJson(state = "active"))
        val before = FairWords.ceremonyWords(active)
        assertTrue(before.contains("30 days of notice"))
        assertTrue(before.contains("the data leaves at the fast rate"))
    }

    @Test fun honestySentencesStandAsWritten() {
        // (1) The free copy is a gift and is never sold.
        assertEquals(
            "Your first copy is a gift from the member who invited you. It is never sold. " +
                "Only extra copies and extra room are sold here.",
            FairWords.FREE_COPY_SENTENCE,
        )
        // (2) A settlement is a record; no money moves here.
        assertEquals(
            "The kingdom keeps the record. The money itself travels outside.",
            FairWords.SETTLE_SENTENCE,
        )
        // (3) A silent holder stops being paid.
        assertEquals(
            "A holder who stops answering proofs stops being paid.",
            FairWords.PROOF_SENTENCE,
        )
        // The room explains itself in one plain sentence.
        assertEquals(
            "Members sell spare room on their own computers here. You pay the member, not the kingdom.",
            FairWords.HOME_SENTENCE,
        )
        // The Core's family sentence, verbatim.
        assertEquals(
            "A family member cannot use the Fair. The family version has no storage market.",
            FairWords.FAMILY_SENTENCE,
        )
    }

    @Test fun familySpace21StaysAbsent() {
        // The family grid already holds space 21 ABSENT —
        // the Fair build keeps it so.
        assertEquals(FamilyMode.State.ABSENT, FamilyMode.state(21))
        assertTrue(21 in FamilyMode.ABSENT)
    }

    @Test fun centreLineCountsStandingMarketHoldingOnly() {
        fun held(state: String, buyer: String, gib: Double, holder: String = "knight") =
            FairWire.parseContract(
                contractJson(state = state)
                    .put("buyer", buyer).put("holder", holder).put("gib", gib),
            )
        val contracts = listOf(
            held("active", "dame", 5.0),
            held("settling", "ada", 2.5),
            held("closed", "dame", 9.0),
            held("lost", "ada", 9.0),
            held("active", "knight", 7.0, holder = "dame"),
        )
        assertEquals(
            "Market-held for others: 7.5 GiB · you hold market copies with: dame, ada",
            FairWords.centreLine(contracts, "knight"),
        )
        assertEquals(
            "Market copies held for you: 7 GiB · held by: dame",
            FairWords.centreHeldForMeLine(contracts, "knight"),
        )
        assertEquals(
            "You hold no market copies for others.",
            FairWords.centreLine(emptyList(), "knight"),
        )
    }

    @Test fun fakeWalksTheWholeRoad() = runBlocking {
        val fake = FakeFairRepository(me = "knight")
        // The board stands with the other member's offer,
        // its price exactly as written.
        val board = fake.board()
        assertEquals(1, board.size)
        assertEquals("dame", board[0].member)
        assertEquals("a song and $7.25", board[0].price)
        assertEquals(40L, board[0].holding.proofsAnswered)

        // I propose at the offer's numbers; the contract
        // carries the offer's price, as written.
        val proposed = fake.propose("dame", 5.0, 3L, 1.0)
        assertEquals("proposed", proposed.state)
        assertEquals("a song and $7.25", proposed.price)
        assertEquals("knight", proposed.buyer)
        assertEquals("dame", proposed.holder)

        // The envelope index rides: hashes only, counted.
        val hash = "b".repeat(64)
        val withEnvelope = fake.registerEnvelope(proposed.id, "knight-pkg-1", listOf(hash, hash))
        assertEquals("knight-pkg-1", withEnvelope.envelopeId)
        assertEquals(2, withEnvelope.envelopeChunks)

        // The holder side: an incoming proposal I accept.
        val incoming = fake.seedIncomingProposal()
        val accepted = fake.accept(incoming.id)
        assertEquals("active", accepted.state)

        // A second incoming proposal I decline: closed,
        // marked declined, said plainly.
        val second = fake.seedIncomingProposal()
        val declined = fake.decline(second.id)
        assertEquals("closed", declined.state)
        assertTrue(declined.declined)
        assertEquals("Closed. The holder said no.", FairWords.stateWords(declined))

        // My own offer: published with a free-form price,
        // standing on the board exactly as written.
        val myOffer = fake.publishOffer(50.0, "$3.17 and a favour", 1.0, 2L)
        assertEquals("$3.17 and a favour", myOffer.price)
        assertEquals(2, fake.board().size)
        fake.removeMyOffer()
        assertEquals(1, fake.board().size)

        // Settle needs a standing contract where I am the
        // buyer — the Core refuses a proposed one, in its
        // own words.
        val refusal = runCatching { fake.settle(proposed.id, "$7.25", "hash-1") }
        assertTrue(refusal.isFailure)
        assertEquals(
            "Only a standing contract settles a month.",
            refusal.exceptionOrNull()?.message,
        )
    }

    @Test fun fakeSettlesAndBeginsTheCeremony() = runBlocking {
        val fake = FakeFairRepository(me = "knight")
        // A standing contract where I am the buyer settles:
        // the month is recorded with the amount as written,
        // the payment hash, and the proof rate at settle
        // time — and no other field moves.
        val standing = fake.seedStandingContractForMe()
        val settled = fake.settle(standing.id, "$7.25 in the world", "cafe0123")
        assertEquals(1, settled.settledMonths.size)
        assertEquals("$7.25 in the world", settled.settledMonths[0].amount)
        assertEquals("cafe0123", settled.settledMonths[0].paymentHash)
        assertEquals(0.95, settled.settledMonths[0].proofRate, 0.0)
        assertEquals("active", settled.state)

        // The buyer-only law: on a contract where I hold,
        // settle is refused as no such contract — the road
        // is the buyer's alone.
        val incoming = fake.seedIncomingProposal()
        fake.accept(incoming.id)
        val notMine = runCatching { fake.settle(incoming.id, "x", "h") }
        assertTrue(notMine.isFailure)
        assertEquals("No such contract.", notMine.exceptionOrNull()?.message)

        // Close early begins the ceremony: settling, with
        // the window on the record; a second close inside
        // the window refuses in the Core's words.
        val leaving = fake.close(incoming.id)
        assertEquals("settling", leaving.state)
        assertTrue(leaving.exit != null)
        assertEquals(
            leaving.exit!!.noticeAt + 30L * 86_400L,
            leaving.exit!!.ceremonyUntil,
        )
        val tooSoon = runCatching { fake.close(incoming.id) }
        assertTrue(tooSoon.isFailure)
        assertEquals(
            "The exit ceremony is still running. The copy leaves when its window ends.",
            tooSoon.exceptionOrNull()?.message,
        )
        // Both sides stand in my contracts.
        val mine = fake.contractsMine()
        assertTrue(mine.any { it.id == incoming.id && it.holder == "knight" })
    }
}
