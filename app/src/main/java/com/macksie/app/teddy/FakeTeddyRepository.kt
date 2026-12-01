package com.macksie.app.teddy

import kotlinx.coroutines.delay
import java.util.UUID

/**
 * The sandbox Teddy shelf: the slice-1 road and the
 * slice-2 kind-tree walked locally, in the Core's own
 * shapes — the catalog stands a thing on my shelf (portrait:
 * none), the portrait road queues its card, the edit renames
 * and retells, and the drop takes it down. The shelf answers
 * newest first, mine and the family's together, the way the
 * Core answers.
 *
 * The fake is seeded with an honest subset of the seed
 * tree's shape: the three great limbs, stuffed animals,
 * bears, and the brown bear stuffy beneath them. Proposals
 * stand unconfirmed until a keeper confirms them; kinds
 * merge into standing shelves; specimens place, gain
 * photos across their years, and merge into one another
 * keeping both things' photos. Another member's thing
 * refuses the acts in plain words, as the Core refuses them.
 */
class FakeTeddyRepository(
    private val myName: String = "ada",
    seed: List<Specimen> = emptyList(),
    private val amKeeper: Boolean = false,
    private val amFounder: Boolean = false,
    seedKeepers: List<String> = emptyList(),
    /** The family children I stand as linked parent over:
     *  their specimens' gates are mine to ask and narrow,
     *  as the Core allows a linked parent. */
    private val familyOf: Set<String> = emptySet(),
    /** A family (kid) account: the Core withholds the
     *  kind-page pile from it — kids see no popularity
     *  numbers, ever (§5). */
    private val familyAccount: Boolean = false,
) : TeddyRepository {

    private val specimens = seed.map { specimen ->
        if (specimen.photos.isEmpty() && specimen.photoPath.isNotBlank()) {
            specimen.copy(photos = listOf(SpecimenPhoto(specimen.photoPath, specimen.catalogedAt)))
        } else {
            specimen
        }
    }.toMutableList()

    private val kinds = seedKinds().toMutableList()
    private val keepers = seedKeepers.toMutableList()
    private var clock = 1_796_000_000L
    private var nextCaseId = 900L
    private var nextQuest = 0

    /** The quests standing in the fake's house: the four
     *  founding quests the game ships with, offered by the
     *  house (no member), standing for everyone — then any
     *  quest a member offers in this world. */
    private val quests = foundingQuests().toMutableList()

    companion object {
        /** The fake's seed tree: the three limbs, then
         *  stuffed animals → bears → brown bear stuffy. */
        fun seedKinds(): List<KindNode> = listOf(
            KindNode("kind:made-things", "Made Things", null, "Things people made.", "confirmed", null, null, null, 1795000000L, null, null, 0),
            KindNode("kind:grown-things", "Grown Things", null, "Things that grew.", "confirmed", null, null, null, 1795000000L, null, null, 0),
            KindNode("kind:found-things", "Found Things", null, "Things found as they are.", "confirmed", null, null, null, 1795000000L, null, null, 0),
            KindNode("kind:stuffed-animals", "Stuffed Animals", "kind:made-things", "Soft things made to be held.", "confirmed", null, null, "ada", 1795000100L, null, null, 0),
            KindNode("kind:bears", "Bears", "kind:stuffed-animals", "Stuffed bears of every size.", "confirmed", null, null, "ada", 1795000200L, null, null, 0),
            KindNode("kind:brown-bear-stuffy", "Brown Bear Stuffy", "kind:bears", "A brown stuffed bear.", "confirmed", null, null, "ada", 1795000300L, null, null, 0),
        )

        /** A kind id from its name, the Core's shape:
         *  "Brown Bear Stuffy" → "kind:brown-bear-stuffy". */
        fun kindIdFor(name: String): String =
            "kind:" + name.trim().lowercase()
                .replace(Regex("[^a-z0-9]+"), "-").trim('-')

        /** The four founding quests, verbatim (§1). */
        fun foundingQuests(): List<Quest> = listOf(
            Quest("quest:older-than-you", "Find something older than you.", null, null, 1795000400L, null),
            Quest("quest:red-thing-that-rolls", "Find a red thing that rolls.", null, null, 1795000500L, null),
            Quest("quest:thing-that-was-a-gift", "Find a thing that was a gift.", null, null, 1795000600L, null),
            Quest("quest:softest-thing", "Find the softest thing in your house.", null, null, 1795000700L, null),
        )

        /** A quest id from its words, the kind id's shape. */
        fun questIdFor(text: String): String =
            "quest:" + text.trim().lowercase()
                .replace(Regex("[^a-z0-9]+"), "-").trim('-')
    }

    private fun kindById(id: String?): KindNode? =
        id?.let { wanted -> kinds.firstOrNull { it.id == wanted && it.mergedInto == null } }

    private fun counted(kind: KindNode): KindNode =
        kind.copy(specimenCount = specimens.count { it.kindId == kind.id })

    private fun withKind(specimen: Specimen, kind: KindNode?): Specimen =
        specimen.copy(
            kindId = kind?.id,
            kindName = kind?.name,
            kindStatus = kind?.status,
        )

    private fun mineIndex(id: String): Int {
        val index = specimens.indexOfFirst { it.id == id }
        if (index < 0) throw TeddyFailure("No such thing stands on a shelf.")
        if (specimens[index].owner != myName) {
            throw TeddyFailure("That thing is not yours to change.")
        }
        return index
    }

    override suspend fun shelf(): ShelfAnswer {
        delay(30)
        return ShelfAnswer(
            specimens = specimens.sortedByDescending { it.catalogedAt },
            keeper = amKeeper,
            founder = amFounder,
        )
    }

    override suspend fun catalog(
        photoPath: String,
        name: String,
        story: String,
        kindId: String?,
        newKind: NewKind?,
    ): Specimen {
        delay(30)
        val clean = name.trim()
        if (clean.isEmpty()) throw TeddyFailure("A thing needs its name.")
        if (photoPath.isBlank()) throw TeddyFailure("A thing needs its photograph.")
        var kind: KindNode? = null
        if (newKind != null) {
            val cleanKind = newKind.name.trim()
            if (cleanKind.isEmpty()) throw TeddyFailure("A new kind of thing needs its name.")
            kind = KindNode(
                id = kindIdFor(cleanKind),
                name = cleanKind,
                parentId = newKind.parentId,
                line = newKind.line,
                status = "proposed",
                mergedInto = null,
                proposedBy = myName,
                firstCataloger = myName,
                createdAt = ++clock,
                confirmedBy = null,
                confirmedAt = null,
                specimenCount = 0,
            )
            kinds += kind
        } else if (kindId != null) {
            kind = kindById(kindId)
                ?: throw TeddyFailure("No such shelf stands in the tree.")
        }
        val at = ++clock
        val specimen = withKind(
            Specimen(
                id = UUID.randomUUID().toString(),
                owner = myName,
                name = clean,
                story = story,
                photoPath = photoPath,
                catalogedAt = at,
                portrait = Portrait(state = "none", queuedAt = null),
                photos = listOf(SpecimenPhoto(photoPath, at)),
            ),
            kind,
        )
        specimens += specimen
        return specimen
    }

    override suspend fun edit(id: String, name: String, story: String): Specimen {
        delay(30)
        val index = specimens.indexOfFirst { it.id == id }
        if (index < 0) throw TeddyFailure("No such thing stands on a shelf.")
        val mine = specimens[index]
        if (mine.owner != myName) throw TeddyFailure("That thing is not yours to edit.")
        val clean = name.trim()
        if (clean.isEmpty()) throw TeddyFailure("A thing needs its name.")
        val edited = mine.copy(name = clean, story = story)
        specimens[index] = edited
        return edited
    }

    override suspend fun queuePortrait(id: String): Specimen {
        delay(30)
        val index = specimens.indexOfFirst { it.id == id }
        if (index < 0) throw TeddyFailure("No such thing stands on a shelf.")
        val mine = specimens[index]
        if (mine.owner != myName) throw TeddyFailure("That thing is not yours to queue.")
        if (mine.portrait.isQueued) return mine
        // Asking from ready queues a re-making (the standing
        // portrait rides the copy untouched, as the Core keeps
        // it); asking from held clears the held words.
        val queued = mine.copy(
            portrait = mine.portrait.copy(
                state = "queued",
                queuedAt = ++clock,
                heldReason = "",
            ),
        )
        specimens[index] = queued
        return queued
    }

    override suspend fun drop(id: String) {
        delay(30)
        val index = specimens.indexOfFirst { it.id == id }
        if (index < 0) throw TeddyFailure("No such thing stands on a shelf.")
        if (specimens[index].owner != myName) {
            throw TeddyFailure("That thing is not yours to take down.")
        }
        specimens.removeAt(index)
    }

    override suspend fun tree(): TreeAnswer {
        delay(30)
        return TreeAnswer(
            kinds = kinds.filter { it.mergedInto == null }.map { counted(it) },
            keeper = amKeeper,
        )
    }

    override suspend fun kind(id: String): KindPage {
        delay(30)
        val kind = kindById(id) ?: throw TeddyFailure("No such shelf stands in the tree.")
        return KindPage(
            kind = counted(kind),
            children = kinds
                .filter { it.mergedInto == null && it.parentId == id }
                .map { counted(it) },
            specimens = specimens
                .filter { it.kindId == id }
                .sortedByDescending { it.catalogedAt },
            // The pile is the kind's fullness in this
            // world. A family account is told nothing:
            // the Core withholds it, and so does the fake.
            pile = if (familyAccount) null else specimens.count { it.kindId == id },
        )
    }

    override suspend fun place(id: String, kindId: String): Specimen {
        delay(30)
        val index = mineIndex(id)
        val kind = kindById(kindId)
            ?: throw TeddyFailure("No such shelf stands in the tree.")
        val mine = specimens[index]
        val move = PlacementMove(
            fromKindId = mine.kindId,
            fromName = mine.kindName ?: "",
            toKindId = kind.id,
            toName = kind.name,
            by = myName,
            at = ++clock,
        )
        val placed = withKind(mine, kind).copy(placement = mine.placement + move)
        specimens[index] = placed
        return placed
    }

    override suspend fun addPhoto(id: String, photoPath: String): Specimen {
        delay(30)
        val index = mineIndex(id)
        if (photoPath.isBlank()) {
            throw TeddyFailure("That photo does not stand on the pictures shelf.")
        }
        val mine = specimens[index]
        val grown = mine.copy(photos = mine.photos + SpecimenPhoto(photoPath, ++clock))
        specimens[index] = grown
        return grown
    }

    override suspend fun merge(id: String, intoId: String): Specimen {
        delay(30)
        if (id == intoId) throw TeddyFailure("A thing cannot merge into itself.")
        val fromIndex = mineIndex(id)
        val intoIndex = mineIndex(intoId)
        val from = specimens[fromIndex]
        val survivor = specimens[intoIndex]
        val merged = survivor.copy(
            photos = survivor.photos + from.photos,
            mergedNames = survivor.mergedNames + from.name + from.mergedNames,
            quests = survivor.quests + from.quests.filter { mark ->
                survivor.quests.none { it.id == mark.id }
            },
        )
        specimens[intoIndex] = merged
        specimens.removeAt(fromIndex)
        return merged
    }

    override suspend fun proposals(): List<KindNode> {
        delay(30)
        if (!amKeeper) throw TeddyFailure("Only a keeper can see the kind queue.")
        return kinds
            .filter { it.mergedInto == null && it.status == "proposed" }
            .map { counted(it) }
    }

    override suspend fun confirmKind(id: String, name: String?, parentId: String?): KindNode {
        delay(30)
        if (!amKeeper) throw TeddyFailure("Only a keeper can confirm a shelf.")
        val index = kinds.indexOfFirst { it.id == id && it.mergedInto == null }
        if (index < 0) throw TeddyFailure("No such shelf stands in the tree.")
        val confirmed = kinds[index].copy(
            name = name?.trim()?.ifBlank { null } ?: kinds[index].name,
            parentId = parentId ?: kinds[index].parentId,
            status = "confirmed",
            confirmedBy = myName,
            confirmedAt = ++clock,
        )
        kinds[index] = confirmed
        // Specimens standing on it read the confirmed shelf.
        for (i in specimens.indices) {
            if (specimens[i].kindId == id) {
                specimens[i] = withKind(specimens[i], confirmed)
            }
        }
        return counted(confirmed)
    }

    override suspend fun mergeKinds(fromId: String, intoId: String): KindNode {
        delay(30)
        if (!amKeeper) throw TeddyFailure("Only a keeper can merge shelves.")
        val fromIndex = kinds.indexOfFirst { it.id == fromId && it.mergedInto == null }
        if (fromIndex < 0) throw TeddyFailure("No such shelf stands in the tree.")
        val into = kindById(intoId)
            ?: throw TeddyFailure("No such shelf stands in the tree.")
        kinds[fromIndex] = kinds[fromIndex].copy(mergedInto = intoId)
        for (i in specimens.indices) {
            val specimen = specimens[i]
            if (specimen.kindId == fromId) {
                val move = PlacementMove(
                    fromKindId = fromId,
                    fromName = kinds[fromIndex].name,
                    toKindId = into.id,
                    toName = into.name,
                    by = myName,
                    at = ++clock,
                )
                specimens[i] = withKind(specimen, into)
                    .copy(placement = specimen.placement + move)
            }
        }
        return counted(into)
    }

    // ---- Slice 4: the game layer ----

    /** A quest stands for me when the house offered it,
     *  or a member offered it to everyone or to me — and
     *  it is not one of my own offered quests. */
    private fun standsForMe(quest: Quest): Boolean =
        quest.offeredBy != myName &&
            (quest.offeredTo == null || quest.offeredTo == myName)

    override suspend fun quests(): QuestsAnswer {
        delay(30)
        return QuestsAnswer(
            quests = quests.filter { standsForMe(it) },
            offered = quests.filter { it.offeredBy == myName },
        )
    }

    override suspend fun offerQuest(text: String, to: String?): Quest {
        delay(30)
        val clean = text.trim()
        if (clean.isEmpty()) throw TeddyFailure("A quest needs its words.")
        val quest = Quest(
            id = questIdFor(clean) + "-" + (++nextQuest),
            text = clean,
            offeredBy = myName,
            offeredTo = to?.trim()?.ifBlank { null },
            createdAt = ++clock,
            answered = null,
        )
        quests += quest
        return quest
    }

    override suspend fun answerQuest(questId: String, specimenId: String): QuestAnswerOutcome {
        delay(30)
        val questIndex = quests.indexOfFirst { it.id == questId }
        if (questIndex < 0) throw TeddyFailure("No such quest stands.")
        val quest = quests[questIndex]
        if (!standsForMe(quest)) {
            throw TeddyFailure("That quest does not stand for you.")
        }
        val prior = quest.answered
        if (prior != null) {
            throw TeddyFailure("You have answered this quest — ${prior.specimenName} carries its mark.")
        }
        val index = specimens.indexOfFirst { it.id == specimenId }
        if (index < 0) throw TeddyFailure("No such thing stands on a shelf.")
        val mine = specimens[index]
        if (mine.owner != myName) {
            throw TeddyFailure("That thing is not yours to answer with.")
        }
        if (mine.quests.any { it.id == quest.id }) {
            throw TeddyFailure("You have answered this quest — ${mine.name} carries its mark.")
        }
        val answeredQuest = quest.copy(
            answered = QuestAnswer(
                specimenId = mine.id,
                specimenName = mine.name,
                at = ++clock,
            ),
        )
        quests[questIndex] = answeredQuest
        val marked = mine.copy(
            quests = mine.quests + QuestMark(quest.id, quest.text, quest.offeredBy),
        )
        specimens[index] = marked
        return QuestAnswerOutcome(specimen = marked, quest = answeredQuest)
    }

    /** Does this kind stand under [holeId] — itself, or
     *  down the parent chain from it? */
    private fun kindStandsUnder(kindId: String?, holeId: String): Boolean {
        var current = kindId
        val seen = mutableSetOf<String>()
        while (current != null && seen.add(current)) {
            if (current == holeId) return true
            current = kindById(current)?.parentId
        }
        return false
    }

    override suspend fun shelves(): ShelvesAnswer {
        delay(30)
        val standing = kinds.filter { it.mergedInto == null }
        fun build(scope: (Specimen) -> Boolean): List<TeddyShelf> =
            standing
                .filter { parent -> standing.any { it.parentId == parent.id } }
                .map { parent ->
                    TeddyShelf(
                        kindId = parent.id,
                        name = parent.name,
                        holes = standing
                            .filter { it.parentId == parent.id }
                            .map { hole ->
                                ShelfHole(
                                    kindId = hole.id,
                                    name = hole.name,
                                    lit = specimens.any { specimen ->
                                        scope(specimen) && kindStandsUnder(specimen.kindId, hole.id)
                                    },
                                )
                            },
                    )
                }
        return ShelvesAnswer(
            mine = build { it.owner == myName },
            family = build { it.owner != myName },
        )
    }

    // ---- Slice 3: the public gate ----

    /** The house screen's first look, as the fake speaks
     *  it: a photo whose path names a person is flagged for
     *  the Table's eye. The screen can hold a photo back in
     *  the telling; it never clears one — clearing is the
     *  Table's, through [tableDecides]. */
    private fun screenFlags(photoPath: String): List<String> =
        if (photoPath.contains("person", ignoreCase = true)) {
            listOf("A person may be in this photo.")
        } else {
            emptyList()
        }

    private fun gateIndex(id: String, photoPath: String, forGate: Boolean): Int {
        val index = specimens.indexOfFirst { it.id == id }
        if (index < 0) throw TeddyFailure("No such thing stands on a shelf.")
        val specimen = specimens[index]
        if (specimen.photos.none { it.path == photoPath } && specimen.photoPath != photoPath) {
            throw TeddyFailure("That photo does not stand with this thing.")
        }
        if (forGate && specimen.owner != myName && specimen.owner !in familyOf) {
            throw TeddyFailure("That thing is not yours to take to the gate.")
        }
        return index
    }

    private fun withPublication(
        specimen: Specimen,
        publication: Publication,
    ): Specimen = specimen.copy(
        publications = specimen.publications.filter { it.path != publication.path } + publication,
    )

    override suspend fun ask(id: String, photoPath: String): Specimen {
        delay(30)
        val index = gateIndex(id, photoPath, forGate = true)
        val specimen = specimens[index]
        val standing = specimen.publicationFor(photoPath)
        if (standing?.isWaiting == true) {
            throw TeddyFailure("That photo already stands before the Table.")
        }
        if (standing?.isPublic == true) {
            throw TeddyFailure("That photo already stands on the public shelf.")
        }
        val asked = withPublication(
            specimen,
            Publication(
                path = photoPath,
                state = "waiting",
                askedBy = myName,
                askedAt = ++clock,
                caseId = ++nextCaseId,
                flags = screenFlags(photoPath),
            ),
        )
        specimens[index] = asked
        return asked
    }

    override suspend fun narrow(id: String, photoPath: String): Specimen {
        delay(30)
        val index = gateIndex(id, photoPath, forGate = true)
        val specimen = specimens[index]
        val narrowed = withPublication(
            specimen,
            Publication(path = photoPath, state = "private"),
        )
        specimens[index] = narrowed
        return narrowed
    }

    override suspend fun flag(id: String, photoPath: String, childIdentifiable: Boolean): Specimen {
        delay(30)
        val index = gateIndex(id, photoPath, forGate = false)
        val specimen = specimens[index]
        val standing = specimen.publicationFor(photoPath)
        if (standing?.isPublic != true) {
            throw TeddyFailure("That photo does not stand on the public shelf.")
        }
        // As the Core walks it: an ordinary flag takes the
        // photo down into a fresh Table look (waiting, a new
        // case); a flag that says a child could be known
        // rides the Hunt lane and the record stands private.
        val flagged = withPublication(
            specimen,
            standing.copy(
                state = if (childIdentifiable) "private" else "waiting",
                caseId = if (childIdentifiable) standing.caseId else ++nextCaseId,
                decidedBy = null,
                decidedAt = null,
                reason = "",
                flaggedBy = myName,
                flags = if (childIdentifiable) {
                    listOf("A child could be known from this photo.")
                } else {
                    listOf("A person can be seen in this photo.")
                },
            ),
        )
        specimens[index] = flagged
        return flagged
    }

    override suspend fun publicShelf(): List<Specimen> {
        delay(30)
        return specimens
            .filter { specimen -> specimen.publications.any { it.isPublic } }
            .map { specimen ->
                specimen.copy(
                    photos = specimen.clearedPhotos(),
                    publications = specimen.publications.filter { it.isPublic },
                )
            }
            .sortedByDescending { it.catalogedAt }
    }

    /** The Table's word on a waiting photo, walked locally
     *  so the suites can stand a photo public or held: a
     *  YES clears it; a NO holds it back with the voter's
     *  reason as the soft words on the owner's card. Not a
     *  repository road — the Core's Table speaks it. */
    fun tableDecides(id: String, photoPath: String, keep: Boolean, reason: String = ""): Specimen {
        val index = specimens.indexOfFirst { it.id == id }
        if (index < 0) throw TeddyFailure("No such thing stands on a shelf.")
        val specimen = specimens[index]
        val standing = specimen.publicationFor(photoPath)
        if (standing?.isWaiting != true) {
            throw TeddyFailure("That photo does not stand before the Table.")
        }
        val decided = withPublication(
            specimen,
            standing.copy(
                state = if (keep) "public" else "held",
                decidedBy = "the Table",
                decidedAt = ++clock,
                reason = if (keep) "" else reason,
            ),
        )
        specimens[index] = decided
        return decided
    }

    override suspend fun setKeeper(member: String, grant: Boolean): List<String> {
        delay(30)
        if (!amFounder) throw TeddyFailure("Only the founder can name a keeper.")
        val clean = member.trim()
        if (clean.isEmpty()) throw TeddyFailure("A keeper needs a name.")
        if (grant) {
            if (clean !in keepers) keepers += clean
        } else {
            keepers.remove(clean)
        }
        return keepers.toList()
    }
}
