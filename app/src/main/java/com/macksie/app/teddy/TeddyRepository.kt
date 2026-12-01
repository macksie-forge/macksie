package com.macksie.app.teddy

/**
 * The Teddy roads on the home Core (TEDDY-QUEST.md §8,
 * slices 1 + 2): the shelf, the catalog, the edit, the
 * portrait queue, and the drop; and the kind-tree — the
 * tree, a kind's page, placing a thing on a shelf, adding
 * a photo to a thing, merging two of my things, and the
 * keeper's queue (proposals, confirmations, kind merges,
 * and the founder's keeper grants). Every road rides the
 * member session and acts only as that member.
 *
 * A refusal arrives in the Core's own plain words
 * ({"error": "<plain words>"}) and is carried back whole in
 * [TeddyFailure], like every other room.
 */
interface TeddyRepository {

    /** The whole shelf: mine and my family's, newest first,
     *  with my keeper and founder standing. */
    suspend fun shelf(): ShelfAnswer

    /** Put a photographed thing on my shelf: the photo's
     *  landed Library path, its name, and its story (the
     *  story may be empty). Slice 2: it may ride onto a
     *  standing shelf ([kindId]) or propose a new kind of
     *  thing ([newKind]). */
    suspend fun catalog(
        photoPath: String,
        name: String,
        story: String,
        kindId: String? = null,
        newKind: NewKind? = null,
    ): Specimen

    /** Rename one of my things, or retell its story. */
    suspend fun edit(id: String, name: String, story: String): Specimen

    /** Ask the house to make this thing's portrait card. */
    suspend fun queuePortrait(id: String): Specimen

    /** Take one of my things down. Its photo stays in the
     *  Photos room — only the shelf loses it. */
    suspend fun drop(id: String)

    /** The tree of things: every standing kind, and whether
     *  I keep the kinds. */
    suspend fun tree(): TreeAnswer

    /** One kind's page: the kind, its child shelves, and
     *  the specimens on it that I may see. */
    suspend fun kind(id: String): KindPage

    /** Put one of my things on a shelf (or move it). */
    suspend fun place(id: String, kindId: String): Specimen

    /** Add another photograph to one of my things — a
     *  thing may be photographed again as it ages. The
     *  photo rides the Library road first, like cataloging. */
    suspend fun addPhoto(id: String, photoPath: String): Specimen

    /** Merge one of my things into another of my things:
     *  the survivor stands, carrying both things' photos
     *  and the merged thing's name on its card. */
    suspend fun merge(id: String, intoId: String): Specimen

    /** The kind queue: proposed kinds waiting on a keeper.
     *  Keeper only. */
    suspend fun proposals(): List<KindNode>

    /** Confirm a proposed kind, optionally under a new name
     *  or a new parent shelf. Keeper only. */
    suspend fun confirmKind(id: String, name: String? = null, parentId: String? = null): KindNode

    /** Merge a kind into a standing shelf. Keeper only. */
    suspend fun mergeKinds(fromId: String, intoId: String): KindNode

    /** Grant or take back kind-keeping for a member.
     *  Founding only. Answers the standing keepers. */
    suspend fun setKeeper(member: String, grant: Boolean): List<String>

    /** Ask the Table to look at one of my photographs for
     *  the public shelf (slice 3, §4). The house screen
     *  looks first; a Table photo case opens. Mine — or a
     *  family child's, when I am its linked parent. Answers
     *  the specimen with the photo standing BEFORE THE
     *  TABLE. */
    suspend fun ask(id: String, photoPath: String): Specimen

    /** Narrow one photograph back to private at once — no
     *  one's permission, no waiting. Mine, or a family
     *  child's when I am its linked parent. */
    suspend fun narrow(id: String, photoPath: String): Specimen

    /** Flag someone's public photograph: it leaves the
     *  public shelf at once. [childIdentifiable] says a
     *  child could be known from it, and rides the Hunt
     *  lane. Any member may flag; only a public photo can
     *  be flagged. */
    suspend fun flag(id: String, photoPath: String, childIdentifiable: Boolean): Specimen

    /** The public shelf: the kingdom's specimens with at
     *  least one cleared photo, each carrying only its
     *  cleared photos. */
    suspend fun publicShelf(): List<Specimen>

    /** The game layer (slice 4, §1): the quests standing
     *  for me, and the quests I offered. */
    suspend fun quests(): QuestsAnswer

    /** Offer a quest: its words, and optionally the member
     *  it is for (null = it stands for everyone). A refusal
     *  arrives in the Core's own plain words, carried whole. */
    suspend fun offerQuest(text: String, to: String?): Quest

    /** Answer a quest with one of my things: the thing is
     *  cataloged already, and its card takes the quest's
     *  mark. Answers the specimen and the answered quest. */
    suspend fun answerQuest(questId: String, specimenId: String): QuestAnswerOutcome

    /** The family shelves (slice 4, §1): my shelves and my
     *  family's, each shelf a kind-group with shaped holes,
     *  lit where a thing of that kind stands. */
    suspend fun shelves(): ShelvesAnswer
}

/** A Teddy road's refusal, carried whole in the Core's own
 *  plain words. */
class TeddyFailure(message: String) : Exception(message)
