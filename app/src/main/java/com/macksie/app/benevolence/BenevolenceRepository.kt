package com.macksie.app.benevolence

/**
 * The Benevolence roads on the home Core (BENEVOLENCE.md
 * §7, slice B1 "TWO HANDS"): the place boards, the cards,
 * the lifecycle (answer → accept → close), the Book, and
 * the Standing reading. Every road rides the member
 * session and acts only as that member. A refusal arrives
 * in the Core's own plain words and is carried back whole —
 * the composer shows the sentence as-is and writes nothing.
 *
 * Family accounts are refused on every road by the Core
 * with the family sentence ([BenevolenceWords.FAMILY_SENTENCE]);
 * the family version's space-5 face is a different face and
 * never reaches these roads.
 */
interface BenevolenceRepository {
    /** The member's place boards, with their counts. */
    suspend fun boards(): List<BenPlace>

    /** One board read whole: its printed words, its
     *  emergency line, and its cards in board order. */
    suspend fun board(place: String): BenBoard

    /** Post a card. The Core's refusals (a home address, a
     *  phone number, a card naming a child, a WIRE card
     *  asking for a password) come back whole and write
     *  nothing. */
    suspend fun createCard(
        kind: String,
        family: String,
        gift: String,
        title: String,
        words: String,
        band: String,
        board: String? = null,
        expiresInDays: Int? = null,
        hearthId: String? = null,
    ): BenCard

    /** The hearths (§6): every hearth standing on the place
     *  boards — standing first, then fallen — or only one
     *  place's when [place] is named. */
    suspend fun hearths(place: String? = null): List<BenHearth>

    /** Raise a hearth for an organisation: the caller is
     *  its steward. It starts UNPROVEN. Refusals come back
     *  whole. */
    suspend fun raiseHearth(
        place: String?,
        name: String,
        neighborhood: String,
        about: String,
    ): BenHearth

    /** Prove a hearth by a visit-witness. The steward
     *  cannot prove their own hearth, and neither can the
     *  steward's inviter — the Core's refusals come back
     *  whole. */
    suspend fun witnessHearth(id: String): BenHearth

    /** Mark a hearth fallen (Round Table seats only): its
     *  cards stop, its history stays readable. The seat
     *  refusal comes back whole. */
    suspend fun fallHearth(id: String, reason: String): BenHearth

    /** Mark one of my own closed acts as a pattern (§6.3):
     *  the note of how I did it files into the knowledge
     *  commons. Refusals (not closed, not mine, already a
     *  pattern, the note law) come back whole. A pattern
     *  mints nothing. */
    suspend fun markPattern(actId: String, note: String): BenPattern

    /** Every pattern on the commons, newest first (§6.3). */
    suspend fun patterns(): List<BenPattern>

    /** Answer a card: the act is born, helper and receiver
     *  derived by the Core from the card's kind. My own card
     *  refuses in the Core's plain words. */
    suspend fun answer(cardId: String): BenAct

    /** Accept an answer on my card: opens (or returns) the
     *  pair's Talk thread and answers its id. */
    suspend fun accept(cardId: String, actId: String? = null): BenAcceptAnswer

    /** Withdraw my own card. The author's act alone. */
    suspend fun withdraw(cardId: String): BenCard

    /** Close an act: the two-key witnessing event. The
     *  first key answers close_pending and mints nothing;
     *  the other person's key completes it. A named witness
     *  rides on any band's close when the closer names one (§3.2). */
    suspend fun close(actId: String, witness: String? = null): BenCloseAnswer

    /** One member's Book: their closed acts. My own reading
     *  also carries my Standing total. */
    suspend fun book(member: String): BenBook

    /** One member's Standing: the total and the lines. */
    suspend fun standing(member: String): BenStanding

    /** My open acts, from the Core: every act where I am
     *  helper or receiver that is not closed — the source
     *  of truth for MY HAND, whole after a restart. Closed
     *  acts are the Book's and never stand here. */
    suspend fun mine(): BenMine

    /** My three gifts (§1.3): my door answers and each
     *  gift's rested/lit state. */
    suspend fun gifts(): List<BenGift>

    /** Turn one of my gifts outward: it stands as an offer
     *  on the board. Refusals come back whole. */
    suspend fun lightGift(gift: String, board: String?, band: String): BenGift

    /** Rest one of my gifts: it comes back to me. */
    suspend fun restGift(gift: String): BenGift
}
