package com.macksie.app.teddy

import org.json.JSONObject
import java.time.Instant
import java.time.ZoneOffset

/**
 * TEDDY QUEST (TEDDY-QUEST.md §6 + §8, slice 1 "Scarlett's
 * shelf" + slice 2 "the kind-tree"): photograph a real
 * thing, give it its name and its story, and it stands on
 * your shelf — visible to you and your family circle only.
 * Slice 2 places every thing on a shelf in the tree of
 * things: kinds are proposed by their first cataloger and
 * confirmed by a keeper, a specimen may carry many photos
 * across its years, and its card tells every move it made.
 *
 * The wire shapes are parsed null-tolerantly in the house
 * pattern: a missing field is an empty one, never a crash.
 * The specimen, exactly as the Core speaks it:
 * {"id","owner","name","story","photo_path","cataloged_at",
 *  "portrait":{"state":"none"|"queued"|"ready"|"held",
 *                "queued_at":<unix|null>,"path":<path|null>,
 *                "made_at":<unix|null>,"maker":<name|null>,
 *                "makes":<count>,"held_reason":<words>,
 *                "label":"generated portrait"},
 *  "kind_id","kind":{"id","name","status"}|null,
 *  "photos":[{"path","added_at"}],
 *  "placement":[{"from_kind_id","from_name","to_kind_id",
 *                "to_name","by","at"}],
 *  "merged_names":[...]}
 * A kind, exactly as the Core speaks it:
 * {"id","name","parent_id","line","status","merged_into",
 *  "proposed_by","first_cataloger","created_at",
 *  "confirmed_by","confirmed_at","specimen_count"}
 */

/** A specimen's portrait card standing: none yet, in line
 *  to be made, made and standing beside the photograph, or
 *  held back by the house's first look with its words in
 *  [heldReason]. [queuedAt] is unix seconds, null until the
 *  card is queued. A made portrait's [path] stands on the
 *  pictures shelf like any photograph; [makes] counts the
 *  makings, so a re-made card remembers it was re-made. */
data class Portrait(
    val state: String,
    val queuedAt: Long?,
    val path: String? = null,
    val madeAt: Long? = null,
    val maker: String? = null,
    val makes: Int = 0,
    val heldReason: String = "",
) {
    val isQueued: Boolean get() = state == "queued"
    val isReady: Boolean get() = state == "ready" && !path.isNullOrBlank()
    val isHeld: Boolean get() = state == "held"
}

/** One photograph of a thing, and when it joined the
 *  specimen (unix seconds). The primary stands first; its
 *  addedAt is the specimen's catalogedAt. */
data class SpecimenPhoto(
    val path: String,
    val addedAt: Long,
)

/** One move of a specimen from one shelf to another. */
data class PlacementMove(
    val fromKindId: String?,
    val fromName: String,
    val toKindId: String?,
    val toName: String,
    val by: String,
    val at: Long,
)

/** One shelf in the tree of things. [status] is
 *  "confirmed" or "proposed". Ids look like
 *  "kind:brown-bear-stuffy"; the great limbs have a null
 *  [parentId]. */
data class KindNode(
    val id: String,
    val name: String,
    val parentId: String?,
    val line: String,
    val status: String,
    val mergedInto: String?,
    val proposedBy: String?,
    val firstCataloger: String?,
    val createdAt: Long,
    val confirmedBy: String?,
    val confirmedAt: Long?,
    val specimenCount: Int,
) {
    val isConfirmed: Boolean get() = status == "confirmed"
    val isProposed: Boolean get() = status == "proposed"
}

/** A new kind of thing, proposed at cataloging: its name,
 *  the shelf it should hang from (null = a limb of its
 *  own), and one line on what makes it itself. */
data class NewKind(
    val name: String,
    val parentId: String?,
    val line: String,
)

/** One photograph's standing at the public gate (slice 3,
 *  §4): private, waiting before the Table, public, or held
 *  back. A photo with no record stands private. [flags] are
 *  the house screen's sentences — its first look, spoken
 *  kindly, never an accusation. [reason] is the soft words
 *  a seated NO leaves on the owner's card. */
data class Publication(
    val path: String,
    val state: String,
    val askedBy: String? = null,
    val askedAt: Long? = null,
    val caseId: Long? = null,
    val decidedBy: String? = null,
    val decidedAt: Long? = null,
    val reason: String = "",
    val flags: List<String> = emptyList(),
    val flaggedBy: String? = null,
) {
    val isPrivate: Boolean get() = state == "private"
    val isWaiting: Boolean get() = state == "waiting"
    val isPublic: Boolean get() = state == "public"
    val isHeld: Boolean get() = state == "held"
}

/** One quest's answer, as the standing list speaks it:
 *  the specimen that answers it, its name, and when
 *  (unix seconds). */
data class QuestAnswer(
    val specimenId: String,
    val specimenName: String,
    val at: Long,
)

/** A gentle quest (slice 4, §1): a small kind errand,
 *  offered by a member or by the house itself. [offeredBy]
 *  is null when the house offers it; [offeredTo] is null
 *  when it stands for everyone. [answered] is null while
 *  the quest still waits. */
data class Quest(
    val id: String,
    val text: String,
    val offeredBy: String?,
    val offeredTo: String?,
    val createdAt: Long,
    val answered: QuestAnswer?,
) {
    val isAnswered: Boolean get() = answered != null
}

/** One quest mark on a specimen's card: the quests this
 *  specimen answers, as its own record speaks them. */
data class QuestMark(
    val id: String,
    val text: String,
    val offeredBy: String?,
)

/** The quests answer: the quests standing for the caller,
 *  and the caller's own offered quests. */
data class QuestsAnswer(
    val quests: List<Quest>,
    val offered: List<Quest>,
)

/** The answer road's answer: the specimen, now carrying
 *  the quest's mark, and the quest, now answered. */
data class QuestAnswerOutcome(
    val specimen: Specimen,
    val quest: Quest?,
)

/** One shaped hole in a family shelf (slice 4, §1): a
 *  kind that could stand here. [lit] when a specimen of
 *  that kind stands in the scope the shelf is read in. */
data class ShelfHole(
    val kindId: String,
    val name: String,
    val lit: Boolean,
)

/** One family shelf: a kind-group and its shaped holes. */
data class TeddyShelf(
    val kindId: String,
    val name: String,
    val holes: List<ShelfHole>,
) {
    val litCount: Int get() = holes.count { it.lit }
}

/** The shelves answer: my shelves and my family's, each
 *  read in its own scope. */
data class ShelvesAnswer(
    val mine: List<TeddyShelf>,
    val family: List<TeddyShelf>,
)

/** One real thing standing on a shelf. */
data class Specimen(
    val id: String,
    val owner: String,
    val name: String,
    val story: String,
    val photoPath: String,
    val catalogedAt: Long,
    val portrait: Portrait,
    val kindId: String? = null,
    val kindName: String? = null,
    val kindStatus: String? = null,
    val photos: List<SpecimenPhoto> = emptyList(),
    val placement: List<PlacementMove> = emptyList(),
    val mergedNames: List<String> = emptyList(),
    val publications: List<Publication> = emptyList(),
    val quests: List<QuestMark> = emptyList(),
) {
    /** This photo's gate record, if the gate has ever been
     *  asked about it. No record stands private. */
    fun publicationFor(path: String): Publication? =
        publications.firstOrNull { it.path == path }

    /** This photo's gate standing, in the Core's word:
     *  private, waiting, public, or held. */
    fun gateState(path: String): String =
        publicationFor(path)?.state ?: "private"

    /** The photographs the public shelf may show: the ones
     *  the Table cleared. A public view the Core sends
     *  already carries only these; where records ride
     *  along, they are the proof. */
    fun clearedPhotos(): List<SpecimenPhoto> =
        if (publications.isEmpty()) photos
        else photos.filter { gateState(it.path) == "public" }
}

/** The shelf answer: my specimens and my family's, plus
 *  whether I keep the kinds and whether I founded the
 *  kingdom. */
data class ShelfAnswer(
    val specimens: List<Specimen>,
    val keeper: Boolean,
    val founder: Boolean,
    /** The members whose collections I stand as linked
     *  parent over, when the Core names them in the shelf
     *  answer's "you". Empty when it does not. */
    val parentOf: List<String> = emptyList(),
    /** True when the shelf answer's "you" named the
     *  parent link at all (even as an empty list). When it
     *  did not, the face still shows the gate buttons on
     *  the family shelf and the Core road — the real gate —
     *  refuses any hand that is not the owner's or the
     *  linked parent's, in its own plain words. */
    val parentInfoKnown: Boolean = false,
) {
    /** May I work the public gate for this specimen? My
     *  own, always; a family child's, when I am its linked
     *  parent — or when the Core has not named the link
     *  and its road must be the judge. */
    fun canGate(specimen: Specimen, myName: String): Boolean =
        specimen.owner == myName || specimen.owner in parentOf || !parentInfoKnown
}

/** The tree answer: every standing kind, and whether the
 *  caller keeps the kinds. */
data class TreeAnswer(
    val kinds: List<KindNode>,
    val keeper: Boolean,
)

/** One kind's page: the kind, its child shelves, and the
 *  specimens standing on it that the caller may see. */
data class KindPage(
    val kind: KindNode?,
    val children: List<KindNode>,
    val specimens: List<Specimen>,
    /** How many specimens stand on the public shelf for
     *  this kind, spoken as a pile (slice 4, §5). Null
     *  when the Core withholds it — family accounts see
     *  no popularity numbers, ever. */
    val pile: Int? = null,
)

/** Plain words for Teddy Quest. Pure, so the suites can hold
 *  every sentence to the design. */
object TeddyWords {

    /** The head sentence, standing at the top of the face,
     *  verbatim (the presentation law). */
    const val HEAD_SENTENCE =
        "Teddy Quest is your collection of real things. Photograph a thing, give it its name and its story, and it stands on your shelf. Only your family can see your shelf."

    /** The one plain line under the KNOW door. */
    const val DOOR_LINE =
        "The catalog of things. Photograph a thing and put it on your shelf."

    /** The portrait line when no card stands yet. */
    const val PORTRAIT_NONE = "No card yet."

    /** The portrait line while the card is in line. */
    const val PORTRAIT_QUEUED =
        "Its card is in line. It arrives when the house makes it."

    /** The portrait line while a re-making is in line and
     *  the first card still stands. */
    const val PORTRAIT_QUEUED_AGAIN =
        "A new card is in line. This one stands until the new one lands."

    /** The portrait line when the card stands made. */
    const val PORTRAIT_READY =
        "Its generated portrait stands below, beside its photo."

    /** The words standing over a made portrait wherever it
     *  shows: the art is the art, never the truth. */
    const val PORTRAIT_LABEL = "GENERATED PORTRAIT"

    /** The portrait line when the house's first look held
     *  the ask and gave no words of its own. */
    const val PORTRAIT_HELD =
        "Its portrait waits: a person may be in its photograph. Photograph just the thing, and ask again."

    /** The button that asks for a card again — a re-making,
     *  or a fresh ask after a hold. */
    const val MAKE_CARD_AGAIN = "MAKE ITS CARD AGAIN"

    /** The small line under a made portrait naming its
     *  maker, as the record names them. */
    const val PORTRAIT_MADE_BY = "Made by"

    /** A specimen's portrait line, in plain words. */
    fun portraitLine(portrait: Portrait): String = when {
        portrait.isReady -> PORTRAIT_READY
        portrait.isHeld ->
            portrait.heldReason.ifBlank { PORTRAIT_HELD }
        portrait.isQueued ->
            if (portrait.path.isNullOrBlank()) PORTRAIT_QUEUED
            else PORTRAIT_QUEUED_AGAIN
        else -> PORTRAIT_NONE
    }

    /** What taking a thing down does, said before it is
     *  pressed: the thing leaves the shelf; its photo stays
     *  in the Photos room. */
    const val DROP_CONFIRM =
        "Take it down from your shelf? The thing leaves your shelf. Its photo stays in the Photos room."

    /** The drop confirm, naming the thing. */
    fun dropConfirmWords(name: String): String =
        "Take ${name.ifBlank { "it" }} down from your shelf? The thing leaves your shelf. Its photo stays in the Photos room."

    /** Standing when my shelf holds nothing. */
    const val EMPTY_MINE =
        "Your shelf is empty. Photograph a thing you love and put it here."

    /** Standing when the family's shelves hold nothing. */
    const val EMPTY_FAMILY =
        "No one in your family has put a thing on their shelf yet."

    /** The stripping verdict for a Teddy photograph, spoken
     *  from the Library upload answer (the Photos room's
     *  wording): the door's work is always spoken. */
    fun strippedWords(stripped: String): String = when (stripped) {
        "yes" -> "Its location marks were stripped at the door."
        "no-metadata" -> "It carried no location marks."
        else -> "That kind of picture carries no location marks to strip."
    }

    // ---- Slice 2: the kind-tree ----

    /** The tree section's word. */
    const val TREE_SECTION = "THE TREE OF THINGS"

    /** The kind queue section's word (keepers only). */
    const val KIND_QUEUE_SECTION = "THE KIND QUEUE"

    /** The head line over the tree of things. */
    const val TREE_HEAD =
        "Every thing has its place. Walk the shelves from the great limbs down to the kind your thing stands with."

    /** The head line over the kind queue. */
    const val QUEUE_HEAD =
        "New shelves wait here. A keeper reads each one and says whether it stands."

    /** Standing on a specimen whose shelf is proposed and
     *  not yet confirmed by a keeper. */
    const val KIND_UNCONFIRMED =
        "Its shelf is new and waits for a keeper to confirm it."

    /** The kind line for a placed specimen. */
    fun kindLine(specimen: Specimen): String =
        if (specimen.kindName.isNullOrBlank()) {
            "Not on a shelf yet"
        } else {
            "On the shelf of ${specimen.kindName}"
        }

    /** The first-cataloger line on a kind page. */
    fun firstCatalogerLine(name: String): String =
        "First cataloged by $name."

    /** One placement move, in plain words. */
    fun placementLine(move: PlacementMove): String =
        "Moved to ${move.toName.ifBlank { "a shelf" }} by ${move.by.ifBlank { "a keeper" }}."

    /** The photos line: how many photographs, and the years
     *  they were taken in, distinct and in order —
     *  "3 photos · 2026, 2027". */
    fun photosLine(photos: List<SpecimenPhoto>): String {
        if (photos.isEmpty()) return "No photos yet."
        val years = photos.map { photo ->
            Instant.ofEpochSecond(photo.addedAt).atZone(ZoneOffset.UTC).year
        }.distinct()
        val word = if (photos.size == 1) "photo" else "photos"
        return "${photos.size} $word · ${years.joinToString(", ")}"
    }

    /** The merged-names line on a survivor's card. */
    fun mergedNamesLine(names: List<String>): String =
        "Also once called: ${names.joinToString(", ")}"

    /** What merging two of my things does, said before it
     *  is pressed: both things' photos stand together on
     *  the survivor. */
    fun mergeConfirmWords(name: String, survivor: String): String =
        "Merge ${name.ifBlank { "this thing" }} into ${survivor.ifBlank { "the other thing" }}? Both things' photos will stand together on ${survivor.ifBlank { "the survivor" }}, and ${name.ifBlank { "this thing" }}'s name is kept on its card."

    /** The shelf-step words in the catalog flow. */
    const val SHELF_STEP_HEAD = "Put it on a shelf"
    const val NO_SHELF_YET = "No shelf yet"
    const val NEW_KIND_CHOICE = "None of these — a new kind of thing"
    const val NEW_KIND_NAME_LABEL = "The new kind's name"
    const val NEW_KIND_PARENT_LABEL = "The shelf it hangs from"
    const val NEW_KIND_LINE_LABEL = "One line on what makes it itself"

    /** The buttons of slice 2. */
    const val PUT_ON_SHELF = "PUT IT ON A SHELF"
    const val ADD_PHOTO = "ADD A PHOTO OF IT"
    const val MERGE_INTO = "MERGE INTO ANOTHER OF MY THINGS"
    const val CONFIRM_SHELF = "CONFIRM THIS SHELF"
    const val MERGE_KIND_INTO = "MERGE INTO A STANDING SHELF"
    const val MAKE_KEEPER = "MAKE A KEEPER"
    const val TAKE_KEEPING_BACK = "TAKE KEEPING BACK"
    const val KIND_KEEPERS = "KIND KEEPERS"

    /** Standing when the tree holds nothing. */
    const val EMPTY_TREE =
        "The tree of things is still growing. Its first shelves will stand here."

    /** Standing when the kind queue holds nothing. */
    const val EMPTY_QUEUE =
        "No new shelves are waiting. Every proposed kind has been read."

    /** Standing when a kind page holds no specimens the
     *  caller may see. */
    const val EMPTY_KIND_PAGE =
        "Nothing of yours or your family's stands on this shelf yet."

    // ---- Slice 3: the public gate (§4) ----

    /** The public shelf section's word. */
    const val PUBLIC_SHELF_SECTION = "THE PUBLIC SHELF"

    /** The head line over the public shelf. */
    const val PUBLIC_SHELF_HEAD =
        "The kingdom's public shelf. Every photo here was looked at by the Table, and every one shows only the thing."

    /** Standing when the public shelf holds nothing. */
    const val EMPTY_PUBLIC =
        "Nothing stands on the public shelf yet. When the Table clears a photo, it stands here for anyone to wander past."

    /** A photo's gate standing, in one or two plain words. */
    fun gateWord(state: String): String = when (state) {
        "waiting" -> "BEFORE THE TABLE"
        "public" -> "PUBLIC"
        "held" -> "HELD BACK"
        else -> "PRIVATE"
    }

    /** A photo's gate standing, said whole on its card —
     *  words a parent and a child can read together. A held
     *  photo carries the Table's soft reason when it has
     *  one; the screen's sentences are the house's first
     *  look, never an accusation. */
    fun gateLine(publication: Publication?): String = when {
        publication == null || publication.isPrivate ->
            "PRIVATE — only you and your family can see this photo."
        publication.isWaiting ->
            "BEFORE THE TABLE — the Table is looking at this photo. Only an object can go public."
        publication.isPublic ->
            "PUBLIC — anyone can see this photo on the public shelf."
        publication.isHeld ->
            if (publication.reason.isNotBlank()) {
                "HELD BACK — ${publication.reason}"
            } else {
                "HELD BACK — the Table held this photo back. Public photos show only the thing. Try again with just the thing."
            }
        else ->
            "PRIVATE — only you and your family can see this photo."
    }

    /** The screen's sentences over a photo, headed kindly:
     *  the house's first look, not an accusation. */
    fun flagsLine(flags: List<String>): String =
        "The house's first look: ${flags.joinToString(" ")}"

    /** The buttons of slice 3. */
    const val ASK_PUBLIC = "ASK FOR THE PUBLIC SHELF"
    const val NARROW_PRIVATE = "NARROW BACK TO PRIVATE"
    const val FLAG_PHOTO = "FLAG THIS PHOTO"

    /** The flag's two plain choices. The second rides the
     *  Hunt lane at the Core. */
    const val FLAG_PERSON = "A person can be seen"
    const val FLAG_CHILD = "A child could be known from this"

    /** What a flag does, said before it is pressed. */
    const val FLAG_WORDS =
        "Flagging takes the photo off the public shelf at once, until the Table looks again."

    // ---- Slice 4: the game layer (§1, §5) ----

    /** The quests section's word. */
    const val QUESTS_SECTION = "QUESTS"

    /** The head line over the quests. */
    const val QUESTS_HEAD =
        "Quests are gentle errands. Catalog a thing that answers one, and its card carries the quest's mark. A quest waits for you like a friend does."

    /** Standing when no quest waits for the caller. */
    const val EMPTY_QUESTS =
        "No quests are waiting just now. Offer one, and it will wait here."

    /** The offer-a-quest act and its fields. */
    const val OFFER_QUEST = "OFFER A QUEST"
    const val OFFER_QUEST_BUTTON = "OFFER THIS QUEST"
    const val QUEST_TEXT_LABEL = "The quest's words"
    const val QUEST_FOR_LABEL = "For a member (it may be empty — then it stands for everyone)"

    /** The quests the caller offered, standing under
     *  their own small head. */
    const val OFFERED_HEAD = "Quests you offered"

    /** A quest offered to a named member, from the
     *  offerer's side. */
    fun offeredForLine(name: String): String = "For $name."

    /** A quest's source line, in plain words: the house,
     *  a member, or a member speaking to the caller. */
    fun questSourceLine(quest: Quest, myName: String): String {
        val by = quest.offeredBy ?: return "From the house."
        return if (quest.offeredTo != null && quest.offeredTo == myName) {
            "For you, from $by."
        } else {
            "From $by."
        }
    }

    /** An answered quest's line: the answering specimen
     *  carries its mark. */
    fun questAnsweredLine(answer: QuestAnswer): String =
        "Answered — ${answer.specimenName} carries its mark."

    /** One quest mark on a specimen's card. */
    fun questMarkLine(text: String): String = "Answers the quest: $text"

    /** The answer-a-quest act on my own cards. */
    const val ANSWER_QUEST = "ANSWER A QUEST"

    /** Standing on my card when every standing quest is
     *  already answered. */
    const val NO_QUEST_TO_ANSWER =
        "Every quest standing for you is answered already."

    /** The family shelves face (slice 4, §1): two scopes. */
    const val SHELVES_SECTION = "THE FAMILY SHELVES"
    const val SHELVES_HEAD =
        "Every family of things stands as a shelf with shaped holes. A hole lights when a thing of its kind stands in the collection."
    const val MY_SHELVES = "MY SHELVES"
    const val FAMILY_SHELVES = "MY FAMILY'S SHELVES"
    const val EMPTY_SHELVES =
        "No family shelves stand yet. The tree of things is still growing."

    /** A shelf's caption, in words — never a percentage,
     *  never a score: "{lit} of {total} shelves lit". */
    fun shelfCaption(lit: Int, total: Int): String = "$lit of $total shelves lit"

    /** The pile's plain line on a kind page (§5). */
    const val PILE_HEAD = "On the public shelf:"

    /** A pile spoken as ● marks in clusters of five —
     *  a heap about the catalog's fullness, never a
     *  score beside a name. */
    fun pileMarks(pile: Int): String {
        if (pile <= 0) return ""
        return (1..pile).chunked(5).joinToString(" ") { group ->
            "●".repeat(group.size)
        }
    }
}

object TeddyWire {

    private fun str(json: JSONObject, vararg names: String): String {
        for (name in names) {
            if (!json.isNull(name)) {
                val value = json.optString(name)
                if (value.isNotBlank()) return value
            }
        }
        return ""
    }

    private fun strOrNull(json: JSONObject, vararg names: String): String? =
        str(json, *names).ifBlank { null }

    private fun longOrNull(json: JSONObject, vararg names: String): Long? {
        for (name in names) {
            if (!json.isNull(name)) {
                when (val raw = json.opt(name)) {
                    is Number -> return raw.toLong()
                    is String -> raw.toLongOrNull()?.let { return it }
                }
            }
        }
        return null
    }

    fun parsePortrait(json: JSONObject?): Portrait {
        if (json == null) return Portrait(state = "none", queuedAt = null)
        return Portrait(
            state = str(json, "state").ifBlank { "none" },
            queuedAt = longOrNull(json, "queued_at", "queuedAt"),
            path = strOrNull(json, "path"),
            madeAt = longOrNull(json, "made_at", "madeAt"),
            maker = strOrNull(json, "maker"),
            makes = (longOrNull(json, "makes") ?: 0L).toInt(),
            heldReason = str(json, "held_reason", "heldReason"),
        )
    }

    /** One kind as the Core speaks it. */
    fun parseKind(json: JSONObject): KindNode = KindNode(
        id = str(json, "id"),
        name = str(json, "name"),
        parentId = strOrNull(json, "parent_id", "parentId"),
        line = str(json, "line"),
        status = str(json, "status").ifBlank { "confirmed" },
        mergedInto = strOrNull(json, "merged_into", "mergedInto"),
        proposedBy = strOrNull(json, "proposed_by", "proposedBy"),
        firstCataloger = strOrNull(json, "first_cataloger", "firstCataloger"),
        createdAt = longOrNull(json, "created_at", "createdAt") ?: 0L,
        confirmedBy = strOrNull(json, "confirmed_by", "confirmedBy"),
        confirmedAt = longOrNull(json, "confirmed_at", "confirmedAt"),
        specimenCount = (longOrNull(json, "specimen_count", "specimenCount") ?: 0L).toInt(),
    )

    private fun parseKinds(root: JSONObject, key: String): List<KindNode> {
        val out = mutableListOf<KindNode>()
        val array = root.optJSONArray(key) ?: return out
        for (i in 0 until array.length()) {
            array.optJSONObject(i)?.let { out += parseKind(it) }
        }
        return out
    }

    /** One specimen as the Core speaks it. */
    fun parseSpecimen(json: JSONObject): Specimen {
        val kind = json.optJSONObject("kind")
        val photos = mutableListOf<SpecimenPhoto>()
        json.optJSONArray("photos")?.let { array ->
            for (i in 0 until array.length()) {
                array.optJSONObject(i)?.let { photo ->
                    photos += SpecimenPhoto(
                        path = str(photo, "path"),
                        addedAt = longOrNull(photo, "added_at", "addedAt") ?: 0L,
                    )
                }
            }
        }
        val placement = mutableListOf<PlacementMove>()
        json.optJSONArray("placement")?.let { array ->
            for (i in 0 until array.length()) {
                array.optJSONObject(i)?.let { move ->
                    placement += PlacementMove(
                        fromKindId = strOrNull(move, "from_kind_id", "fromKindId"),
                        fromName = str(move, "from_name", "fromName"),
                        toKindId = strOrNull(move, "to_kind_id", "toKindId"),
                        toName = str(move, "to_name", "toName"),
                        by = str(move, "by"),
                        at = longOrNull(move, "at") ?: 0L,
                    )
                }
            }
        }
        val mergedNames = mutableListOf<String>()
        json.optJSONArray("merged_names")?.let { array ->
            for (i in 0 until array.length()) {
                array.optString(i).takeIf { it.isNotBlank() }?.let { mergedNames += it }
            }
        }
        val publications = mutableListOf<Publication>()
        json.optJSONArray("publications")?.let { array ->
            for (i in 0 until array.length()) {
                array.optJSONObject(i)?.let { publications += parsePublication(it) }
            }
        }
        val quests = mutableListOf<QuestMark>()
        json.optJSONArray("quests")?.let { array ->
            for (i in 0 until array.length()) {
                array.optJSONObject(i)?.let { quests += parseQuestMark(it) }
            }
        }
        return Specimen(
            id = str(json, "id"),
            owner = str(json, "owner"),
            name = str(json, "name"),
            story = str(json, "story"),
            photoPath = str(json, "photo_path", "photoPath"),
            catalogedAt = longOrNull(json, "cataloged_at", "catalogedAt") ?: 0L,
            portrait = parsePortrait(json.optJSONObject("portrait")),
            kindId = strOrNull(json, "kind_id", "kindId")
                ?: kind?.let { strOrNull(it, "id") },
            kindName = kind?.let { strOrNull(it, "name") },
            kindStatus = kind?.let { strOrNull(it, "status") },
            photos = photos,
            placement = placement,
            mergedNames = mergedNames,
            publications = publications,
            quests = quests,
        )
    }

    /** One quest mark on a specimen, as the Core speaks
     *  it: {"id","text","offered_by"}. */
    fun parseQuestMark(json: JSONObject): QuestMark = QuestMark(
        id = str(json, "id"),
        text = str(json, "text"),
        offeredBy = strOrNull(json, "offered_by", "offeredBy"),
    )

    /** One quest, as the Core speaks it:
     *  {"id","text","offered_by","offered_to","created_at",
     *   "answered": null | {"specimen_id","specimen_name","at"}}. */
    fun parseQuest(json: JSONObject): Quest {
        val answeredJson = json.optJSONObject("answered")
        return Quest(
            id = str(json, "id"),
            text = str(json, "text"),
            offeredBy = strOrNull(json, "offered_by", "offeredBy"),
            offeredTo = strOrNull(json, "offered_to", "offeredTo"),
            createdAt = longOrNull(json, "created_at", "createdAt") ?: 0L,
            answered = answeredJson?.let {
                QuestAnswer(
                    specimenId = str(it, "specimen_id", "specimenId"),
                    specimenName = str(it, "specimen_name", "specimenName"),
                    at = longOrNull(it, "at") ?: 0L,
                )
            },
        )
    }

    private fun parseQuests(root: JSONObject, key: String): List<Quest> {
        val out = mutableListOf<Quest>()
        val array = root.optJSONArray(key) ?: return out
        for (i in 0 until array.length()) {
            array.optJSONObject(i)?.let { out += parseQuest(it) }
        }
        return out
    }

    /** The quests answer: {"quests":[...],"offered":[...]}. */
    fun parseQuestsAnswer(root: JSONObject): QuestsAnswer = QuestsAnswer(
        quests = parseQuests(root, "quests"),
        offered = parseQuests(root, "offered"),
    )

    /** A single quest answer: {"quest": quest}. */
    fun parseQuestAnswer(root: JSONObject): Quest? =
        root.optJSONObject("quest")?.let { parseQuest(it) }

    /** The answer road's answer: {"specimen","quest"}. */
    fun parseQuestAnswerOutcome(root: JSONObject): QuestAnswerOutcome =
        QuestAnswerOutcome(
            specimen = parseSpecimenAnswer(root),
            quest = parseQuestAnswer(root),
        )

    private fun parseShelfHoles(root: JSONObject): List<ShelfHole> {
        val out = mutableListOf<ShelfHole>()
        val array = root.optJSONArray("holes") ?: return out
        for (i in 0 until array.length()) {
            array.optJSONObject(i)?.let { hole ->
                out += ShelfHole(
                    kindId = str(hole, "kind_id", "kindId"),
                    name = str(hole, "name"),
                    lit = hole.optBoolean("lit", false),
                )
            }
        }
        return out
    }

    private fun parseShelves(root: JSONObject, key: String): List<TeddyShelf> {
        val out = mutableListOf<TeddyShelf>()
        val array = root.optJSONArray(key) ?: return out
        for (i in 0 until array.length()) {
            array.optJSONObject(i)?.let { shelf ->
                out += TeddyShelf(
                    kindId = str(shelf, "kind_id", "kindId"),
                    name = str(shelf, "name"),
                    holes = parseShelfHoles(shelf),
                )
            }
        }
        return out
    }

    /** The shelves answer: {"mine":[Shelf],"family":[Shelf]}. */
    fun parseShelvesAnswer(root: JSONObject): ShelvesAnswer = ShelvesAnswer(
        mine = parseShelves(root, "mine"),
        family = parseShelves(root, "family"),
    )

    /** One photograph's gate record, as the Core speaks it:
     *  {"path","state","asked_by","asked_at","case_id",
     *   "decided_by","decided_at","reason","flags":[...],
     *   "flagged_by"}. A case id may ride as a number or a
     *  string; both read. */
    fun parsePublication(json: JSONObject): Publication {
        val flags = mutableListOf<String>()
        json.optJSONArray("flags")?.let { array ->
            for (i in 0 until array.length()) {
                array.optString(i).takeIf { it.isNotBlank() }?.let { flags += it }
            }
        }
        return Publication(
            path = str(json, "path", "photo_path", "photoPath"),
            state = str(json, "state").ifBlank { "private" },
            askedBy = strOrNull(json, "asked_by", "askedBy"),
            askedAt = longOrNull(json, "asked_at", "askedAt"),
            caseId = longOrNull(json, "case_id", "caseId"),
            decidedBy = strOrNull(json, "decided_by", "decidedBy"),
            decidedAt = longOrNull(json, "decided_at", "decidedAt"),
            reason = str(json, "reason"),
            flags = flags,
            flaggedBy = strOrNull(json, "flagged_by", "flaggedBy"),
        )
    }

    /** The shelf answer: {"specimens":[...]} — own + family
     *  circle, newest first as the Core sends them. */
    fun parseShelf(root: JSONObject): List<Specimen> {
        val out = mutableListOf<Specimen>()
        val array = root.optJSONArray("specimens") ?: return out
        for (i in 0 until array.length()) {
            array.optJSONObject(i)?.let { out += parseSpecimen(it) }
        }
        return out
    }

    /** The slice-2 shelf answer: the specimens plus the
     *  caller's keeper and founder standing. */
    fun parseShelfAnswer(root: JSONObject): ShelfAnswer {
        val you = root.optJSONObject("you")
        val parentOf = mutableListOf<String>()
        var parentInfoKnown = false
        if (you != null) {
            for (key in listOf("parent_of", "parentOf", "linked_children", "children")) {
                if (you.has(key) && !you.isNull(key)) {
                    parentInfoKnown = true
                    you.optJSONArray(key)?.let { array ->
                        for (i in 0 until array.length()) {
                            array.optString(i).takeIf { it.isNotBlank() }
                                ?.let { if (it !in parentOf) parentOf += it }
                        }
                    }
                }
            }
        }
        return ShelfAnswer(
            specimens = parseShelf(root),
            keeper = you?.optBoolean("keeper", false) ?: false,
            founder = you?.optBoolean("founder", false) ?: false,
            parentOf = parentOf,
            parentInfoKnown = parentInfoKnown,
        )
    }

    /** The public shelf answer: specimens with at least one
     *  cleared photo, each carrying only its cleared photos.
     *  The Core's key is "specimens"; "public" reads too. */
    fun parsePublicShelf(root: JSONObject): List<Specimen> {
        val direct = parseShelf(root)
        if (direct.isNotEmpty() || root.has("specimens")) return direct
        val out = mutableListOf<Specimen>()
        val array = root.optJSONArray("public") ?: return out
        for (i in 0 until array.length()) {
            array.optJSONObject(i)?.let { out += parseSpecimen(it) }
        }
        return out
    }

    /** The tree answer: {"kinds":[...],"keeper":bool}. */
    fun parseTreeAnswer(root: JSONObject): TreeAnswer = TreeAnswer(
        kinds = parseKinds(root, "kinds"),
        keeper = root.optBoolean("keeper", false),
    )

    /** A kind answer: {"kind": kind}. */
    fun parseKindAnswer(root: JSONObject): KindNode? =
        root.optJSONObject("kind")?.let { parseKind(it) }

    /** The kind-page answer: {"kind","children","specimens",
     *  "pile"}. The pile is a number when the Core speaks it
     *  and null when it withholds it (family accounts) — an
     *  absent key reads the same as a spoken null. */
    fun parseKindPage(root: JSONObject): KindPage = KindPage(
        kind = parseKindAnswer(root),
        children = parseKinds(root, "children"),
        specimens = parseShelf(root),
        pile = if (root.has("pile") && !root.isNull("pile")) {
            longOrNull(root, "pile")?.toInt()
        } else {
            null
        },
    )

    /** The proposals answer: {"proposals":[kind...]}. */
    fun parseProposals(root: JSONObject): List<KindNode> =
        parseKinds(root, "proposals")

    /** The keepers answer: {"ok":bool,"keepers":[...]}. */
    fun parseKeepers(root: JSONObject): List<String> {
        val out = mutableListOf<String>()
        val array = root.optJSONArray("keepers") ?: return out
        for (i in 0 until array.length()) {
            array.optString(i).takeIf { it.isNotBlank() }?.let { out += it }
        }
        return out
    }

    /** A specimen answer: {"specimen": specimen}. */
    fun parseSpecimenAnswer(root: JSONObject): Specimen =
        parseSpecimen(root.optJSONObject("specimen") ?: root)

    /** The catalog body, exactly as the Core takes it. */
    fun buildCatalogBody(photoPath: String, name: String, story: String): JSONObject =
        JSONObject()
            .put("photo_path", photoPath)
            .put("name", name)
            .put("story", story)

    /** The slice-2 catalog body: the chosen shelf rides as
     *  "kind_id"; a proposed shelf rides as "new_kind". */
    fun buildCatalogBody(
        photoPath: String,
        name: String,
        story: String,
        kindId: String?,
        newKind: NewKind?,
    ): JSONObject {
        val body = buildCatalogBody(photoPath, name, story)
        if (kindId != null) body.put("kind_id", kindId)
        if (newKind != null) {
            body.put(
                "new_kind",
                JSONObject()
                    .put("name", newKind.name)
                    .put("parent_id", newKind.parentId ?: JSONObject.NULL)
                    .put("line", newKind.line),
            )
        }
        return body
    }

    /** The edit body, exactly as the Core takes it. */
    fun buildEditBody(id: String, name: String, story: String): JSONObject =
        JSONObject()
            .put("id", id)
            .put("name", name)
            .put("story", story)

    /** The portrait body, exactly as the Core takes it. */
    fun buildPortraitBody(id: String): JSONObject =
        JSONObject().put("id", id)

    /** The drop body, exactly as the Core takes it. */
    fun buildDropBody(id: String): JSONObject =
        JSONObject().put("id", id)

    /** The place body: {"id","kind_id"}. */
    fun buildPlaceBody(id: String, kindId: String): JSONObject =
        JSONObject().put("id", id).put("kind_id", kindId)

    /** The add-photo body: {"id","photo_path"}. */
    fun buildAddPhotoBody(id: String, photoPath: String): JSONObject =
        JSONObject().put("id", id).put("photo_path", photoPath)

    /** The specimen-merge body: {"id","into_id"}. */
    fun buildMergeBody(id: String, intoId: String): JSONObject =
        JSONObject().put("id", id).put("into_id", intoId)

    /** The kind-confirm body: {"id","name"?,"parent_id"?}. */
    fun buildConfirmKindBody(id: String, name: String?, parentId: String?): JSONObject {
        val body = JSONObject().put("id", id)
        if (name != null) body.put("name", name)
        if (parentId != null) body.put("parent_id", parentId)
        return body
    }

    /** The kind-merge body: {"from_id","into_id"}. */
    fun buildMergeKindsBody(fromId: String, intoId: String): JSONObject =
        JSONObject().put("from_id", fromId).put("into_id", intoId)

    /** The keepers body: {"member","grant"}. */
    fun buildSetKeeperBody(member: String, grant: Boolean): JSONObject =
        JSONObject().put("member", member).put("grant", grant)

    /** The ask body: {"id","photo_path"} — ask the Table to
     *  look at one photograph for the public shelf. */
    fun buildAskBody(id: String, photoPath: String): JSONObject =
        JSONObject().put("id", id).put("photo_path", photoPath)

    /** The narrow body: {"id","photo_path"} — bring one
     *  photograph back to private at once. */
    fun buildNarrowBody(id: String, photoPath: String): JSONObject =
        JSONObject().put("id", id).put("photo_path", photoPath)

    /** The flag body: {"id","photo_path","child_identifiable"}
     *  — any member, on a public photo only. The second
     *  choice rides the Hunt lane at the Core. */
    fun buildFlagBody(id: String, photoPath: String, childIdentifiable: Boolean): JSONObject =
        JSONObject()
            .put("id", id)
            .put("photo_path", photoPath)
            .put("child_identifiable", childIdentifiable)

    /** The offer body: {"text","to"?} — "to" rides only
     *  when the quest is for a named member. */
    fun buildOfferBody(text: String, to: String?): JSONObject {
        val body = JSONObject().put("text", text)
        if (!to.isNullOrBlank()) body.put("to", to)
        return body
    }

    /** The quest-answer body: {"quest_id","specimen_id"}. */
    fun buildAnswerQuestBody(questId: String, specimenId: String): JSONObject =
        JSONObject().put("quest_id", questId).put("specimen_id", specimenId)
}
