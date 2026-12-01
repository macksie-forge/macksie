package com.macksie.app.fair

/**
 * The Fair's storage roads on the home Core (COMPUTE-AND-
 * STORAGE-MARKET.md §2 + §4, slice S1): the board, my
 * offer, the contracts on both sides, and the acts that
 * fit each standing — accept, decline, the envelope, the
 * settlement record, and the close. Every road rides the
 * member session and acts only as that member. A refusal
 * arrives in the Core's own plain words and is carried
 * back whole.
 *
 * Family accounts are refused on every road by the Core
 * with the family sentence ([FairWords.FAMILY_SENTENCE]);
 * the family version's grid holds space 21 ABSENT and
 * never reaches these roads.
 *
 * NO MONEY MOVES on the settle road: it records the
 * settlement fact — amount as written, payment hash (the
 * receipt) — and claims nothing moved.
 */
interface FairRepository {
    /** The board: every standing offer, chronological,
     *  with the witnessed holding counts attached. */
    suspend fun board(): List<FairOffer>

    /** Publish (or replace) my node's standing offer. The
     *  price is my own words, carried exactly as written. */
    suspend fun publishOffer(
        gibOffered: Double,
        price: String,
        trickleGibDay: Double,
        minMonths: Long,
    ): FairOffer

    /** Take my node's standing offer down. Standing
     *  contracts are untouched. */
    suspend fun removeMyOffer()

    /** Propose a contract to a holder on the board. The
     *  price is the offer's, as written, set by the Core. */
    suspend fun propose(
        holder: String,
        gib: Double,
        months: Long,
        trickleGibDay: Double,
        envelopeId: String? = null,
        replacesId: String? = null,
    ): FairContract

    /** The holder accepts a proposed contract. */
    suspend fun accept(contractId: String): FairContract

    /** The holder declines a proposed contract. */
    suspend fun decline(contractId: String): FairContract

    /** Register my envelope's index on my contract —
     *  the package id and its sealed chunks' hashes. */
    suspend fun registerEnvelope(
        contractId: String,
        envelopeId: String,
        chunkHashes: List<String>,
    ): FairContract

    /** My contracts, both sides, with proof rates. */
    suspend fun contractsMine(): List<FairContract>

    /** Record a month's settlement: the amount as written
     *  and the payment hash, the receipt. No money moves. */
    suspend fun settle(
        contractId: String,
        amount: String,
        paymentHash: String,
    ): FairContract

    /** End a contract at term, or begin the exit ceremony. */
    suspend fun close(contractId: String): FairContract
}
