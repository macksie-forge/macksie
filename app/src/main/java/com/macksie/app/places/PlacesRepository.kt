package com.macksie.app.places

/**
 * The places roads on the home Core (COMMONS-WORLD.md
 * Slice 1). Every road rides the member session and acts
 * only as that member. Reading is open to every member —
 * the commons is public to the kingdom; declaring is
 * refused for family accounts with the family sentence;
 * posting to a place board is for members who belong to
 * the place. Every refusal arrives in the Core's own plain
 * words and is carried back whole.
 */
interface PlacesRepository {
    /** The tree at [from]: the place, its way up, its children. */
    suspend fun tree(from: String): PlaceTree

    /** One place read as a room. */
    suspend fun room(placeId: String): PlaceRoom

    /** My declared places and my leaf. */
    suspend fun mine(): MyPlaces

    /** Make [placeId] my home. Home only in this slice —
     *  roots and road are left for a later face. */
    suspend fun declareHome(placeId: String): DeclareAnswer

    /** A place's board, read whole. Any member may read. */
    suspend fun board(placeId: String): PlaceBoard

    /** Speak on a place board. Members who belong only —
     *  the Core refuses others in its own words, whole. */
    suspend fun postToBoard(placeId: String, body: String): PlacePost

    /** The place petitions before the Table: open first,
     *  then decided (Slice 2). */
    suspend fun petitions(): List<Petition>

    /** Ask the Table to plant [name] under [parentId]. */
    suspend fun propose(name: String, parentId: String): Petition

    /** Decide a petition: place it on the tree, or decline
     *  it, with the deciding court's words. The decider is
     *  the chapter of the nearest place that seats one, or
     *  the founding Table where none sits (Slice 3) — and
     *  never one's own asking. */
    suspend fun decide(id: Long, place: Boolean, words: String): Petition

    /** Stand for a place's chapter, or stand down (Slice 3).
     *  Members of the place only; the seats are the pool's
     *  first three, or the lot's in a city. */
    suspend fun volunteer(placeId: String, stand: Boolean): PlaceChapter

    /** Stand as a place's steward, or step down (Slice 3).
     *  The office opens at nine members. */
    suspend fun standAsSteward(placeId: String, stand: Boolean): PlaceChapter

    /** Set the place's welcome words — the steward's
     *  housekeeping (Slice 3). Empty words clear them. */
    suspend fun setWelcome(placeId: String, words: String): PlaceChapter

    /** Pin or unpin one of the place board's posts — the
     *  steward's housekeeping (Slice 3). */
    suspend fun pinPost(placeId: String, postId: String, pinned: Boolean): PlaceChapter

    /** Seat or lift one of the place's own Hunt duty-holders
     *  (Slice 3): a city in full, by its council. */
    suspend fun seatDuty(placeId: String, member: String, seat: Boolean): PlaceChapter
}
