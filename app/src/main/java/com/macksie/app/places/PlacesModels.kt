package com.macksie.app.places

import org.json.JSONArray
import org.json.JSONObject

/**
 * THE COMMONS — the place browser (COMMONS-WORLD.md Slice 1,
 * the app half): every place in the world, walked from the
 * home Core's places roads. A place lights when a member
 * calls it home. Dark places are honest-empty — never locked,
 * never greyed, never a tease: they read "No one yet." and
 * any member may walk through them and read their boards.
 *
 * Wire shapes (core/src/routes/places.rs, read whole):
 *  door  {id, name, level, retired}
 *  tree  {pack_version, place: door, state, light,
 *         member_count, ancestors: [door] (root-first),
 *         children: [door + state + light + member_count]}
 *  room  {place: door, ancestors: [door], state, light,
 *         member_count, people: {count, listed: []},
 *         woken_at, dormant,
 *         furniture: {place_board: {kind, address, topic_id},
 *                     benevolence, table_chapter, topic_boards,
 *                     ledger_window},
 *         benevolence: "Crestview"|null}
 *  mine  {member, home, roots: [], road: [], leaf,
 *         declared_at} — home/leaf/declared_at null when the
 *         member has declared nothing.
 *  declare answer {member, home, roots, road, leaf,
 *         newly_woken: [], went_dormant: []}
 *  board {place_id, kind: "place", topic_id, posts:
 *         [{post_id, author, body, created_at_unix, held}]}
 *  chapter (Slice 3) {place_id, tier, member_count, court,
 *         chapter_stands, steward, steward_since, council: [],
 *         seats: [], pool: [], sortition: {basis, pool_size}|null,
 *         duty_holders: [], welcome_words, pins: [],
 *         you: {declared_here, in_pool, seated, stewardship, duty}}
 *         — the room carries it whole, and every chapter road
 *         answers it. The ledger window rides the room too:
 *         [{seq, at, kind, case_id, actor, verdict,
 *         appeal_verdict, court}] — the public ledger filtered
 *         to the place, each line marked with its court.
 *  petition court (Slice 3) {kind: "chapter"|"founding",
 *         place_id, place_name} — who decides the ask: the
 *         chapter of the nearest place that seats one, or the
 *         founding Table where none sits.
 *
 * Levels (the World Pack's own): 0 Earth, 1 continent,
 * 2 country, 3 first admin land, 4 second admin land,
 * 5 a town or city, 6 a part of a town or city. A home is
 * declared at a town-or-city-level place (5 or 6) — the
 * face offers the act there and nowhere else; the Core is
 * the backstop for every road.
 *
 * The people shelf is a count only: under 33 members no name
 * is ever assembled into a roster, and the Core's `listed`
 * stands empty at every size in this slice. The face keeps
 * the count and invents no roster.
 * Parsed null-tolerantly, house style.
 */

/** One place's door: its name, its level, the way up. */
data class PlaceDoor(
    val id: String,
    val name: String,
    val level: Int,
    val retired: Boolean = false,
)

/** One child in a tree reading, carrying its light. */
data class PlaceChild(
    val door: PlaceDoor,
    val state: String,
    val light: String,
    val memberCount: Int,
    val handsRaised: Int = 0,
)

/** One tree reading: where I stand, the way up, the way down. */
data class PlaceTree(
    val packVersion: String,
    val place: PlaceDoor,
    val state: String,
    val light: String,
    val memberCount: Int,
    val ancestors: List<PlaceDoor>,
    val children: List<PlaceChild>,
    val handsRaised: Int = 0,
)

/** One place read as a room. */
data class PlaceRoom(
    val place: PlaceDoor,
    val ancestors: List<PlaceDoor>,
    val state: String,
    val light: String,
    val memberCount: Int,
    /** The people shelf: a count, and the listed butterflies
     *  (empty in this slice — no listing switch exists yet). */
    val peopleCount: Int,
    val listed: List<String>,
    /** The Benevolence board's own name where one stands at
     *  this place ("Crestview"), null everywhere else. */
    val benevolence: String?,
    val dormant: Boolean,
    val wokenAt: Long?,
    val tableChapter: String,
    val boardTopicId: String?,
    val handsRaised: Int = 0,
    /** The place's chapter, read whole (Slice 3). */
    val chapter: PlaceChapter? = null,
    /** The place's ledger window (Slice 3): its own cases'
     *  lines in the public ledger, each marked with its court. */
    val ledgerWindow: List<LedgerWindowEntry> = emptyList(),
    /** The business directory's count for this place's
     *  subtree (BUSINESS-DIRECTORY.md §6): the Businesses
     *  door's true count. Null when the room carries no
     *  directory furniture at all. */
    val businessesCount: Int? = null,
)

/** My own standing in a place's chapter. */
data class ChapterYou(
    val declaredHere: Boolean = false,
    val inPool: Boolean = false,
    val seated: Boolean = false,
    val stewardship: Boolean = false,
    val duty: Boolean = false,
)

/**
 * One place's chapter (Slice 3): its steward or council, its
 * standing pool and the seats the pool (or the lot) fills,
 * its own Hunt duty-holders, its welcome words, and its
 * board's pins. The offices are named because the design
 * names them publicly — this is the place's government,
 * never its member roster.
 */
data class PlaceChapter(
    val placeId: String,
    val tier: String,
    val memberCount: Int,
    val court: String,
    val chapterStands: Boolean,
    val steward: String?,
    val council: List<String>,
    val seats: List<String>,
    val pool: List<String>,
    val sortitionBasis: String?,
    val sortitionPoolSize: Int?,
    val dutyHolders: List<String>,
    val welcomeWords: String?,
    val pins: List<String>,
    val you: ChapterYou = ChapterYou(),
)

/** One line of a place's ledger window. */
data class LedgerWindowEntry(
    val seq: Long,
    val at: Long,
    val kind: String,
    val caseId: Long,
    val actor: String,
    val verdict: String?,
    val appealVerdict: String?,
    val court: String,
)

/** My declared places and my leaf, as the mine road answers. */
data class MyPlaces(
    val member: String,
    val home: String?,
    val roots: List<String>,
    val road: List<String>,
    /** pl:<home>/@<name> — stands only when a home stands. */
    val leaf: String?,
    val declaredAt: Long?,
) {
    val declared: List<String> get() = listOfNotNull(home) + roots + road
    fun isHome(placeId: String): Boolean = home == placeId
    fun isDeclared(placeId: String): Boolean = placeId in declared
}

/** The declare road's answer. */
data class DeclareAnswer(
    val member: String,
    val home: String?,
    val roots: List<String>,
    val road: List<String>,
    val leaf: String?,
    val newlyWoken: List<String>,
    val wentDormant: List<String>,
)

/** One post on a place board, in the order it was spoken. */
data class PlacePost(
    val postId: String,
    val author: String,
    val body: String,
    val createdAtUnix: Long,
    val held: Boolean = false,
)

/** A place board read whole. A dark place's board stands
 *  with no topic and no posts: honest-empty. */
data class PlaceBoard(
    val placeId: String,
    val kind: String,
    val topicId: String?,
    val posts: List<PlacePost>,
)

/**
 * One place petition (Slice 2): a member asks the Round
 * Table to plant a place the tree does not hold. [mine] is
 * my own asking; [decidable] stands only while the petition
 * is open, I hold a seat, and it is not my own.
 */
data class Petition(
    val id: Long,
    val name: String,
    val parentId: String,
    val parentName: String,
    val by: String,
    val proposedAt: Long,
    val status: String,
    val decidedBy: String? = null,
    val decidedAt: Long? = null,
    val decisionWords: String? = null,
    val placeId: String? = null,
    val mine: Boolean = false,
    val decidable: Boolean = false,
    /** Who decides (Slice 3): "chapter" of the named place,
     *  or "founding" — the founding Table. */
    val courtKind: String = "founding",
    val courtPlaceName: String? = null,
)

/** Plain words for the Commons faces, pinned by the suites. */
object PlacesWords {
    const val TITLE = "THE COMMONS"
    const val INTRO = "Every place in the world. A place lights when a member calls it home."
    const val BOARD_INTRO = "Posts by the members of this place. Any member may read."
    const val BOARD_EMPTY = "No one has spoken here yet."
    const val MINE_INTRO = "The places you have declared. You may declare three at most."
    const val MINE_EMPTY = "You have not made any place your home yet."
    const val DECLARE = "MAKE THIS MY HOME"
    const val IS_HOME = "This is your home."
    const val NO_LEAF = "You have no leaf yet. Make a place your home and your leaf grows there."

    /** The Core's family sentence at declare, whole. */
    const val FAMILY_SENTENCE =
        "A family member's places stay inside the family. The family version has no place declaring."

    /** The Core's not-shelved sentence, whole. */
    const val NOT_SHELVED_SENTENCE =
        "The world is not shelved on this house yet. The places are not here to walk."

    /** The Core's board sentences, whole. */
    const val BOARD_BELONG_SENTENCE =
        "Only members of this place can post to its board. Declare this place, or a place under it, and the board is yours to speak on."
    const val BOARD_DARK_SENTENCE =
        "This place is dark. Its board opens when its first member wakes it."

    const val PETITIONS_TITLE = "THE PETITIONS"
    const val PETITIONS_INTRO =
        "A place the tree does not hold can be asked for. The chapter of the nearest place that seats one decides — the founding Table where none sits — and a place it plants stands on the tree for everyone."
    const val PETITION_ASK = "ASK THE TABLE"
    const val PETITION_MINE = "Your asking."

    /** The Core's petition sentences, whole. */
    const val PETITION_EMPTY_SENTENCE =
        "The petition names no place. A petition carries the name of the place that is missing."
    const val PETITION_SEAT_SENTENCE =
        "Only a seated member of the Round Table can decide a place petition."
    const val PETITION_OWN_SENTENCE =
        "A member does not decide their own petition. Another seat of the Table decides it."

    fun petitionSiblingSentence(parentName: String): String =
        "That place already stands under $parentName. It is not missing."

    fun petitionDuplicateSentence(parentName: String): String =
        "That place is already asked for under $parentName. Its petition stands open before the Table."

    /** Raised hands in plain words; 0 reads as nothing. */
    fun handsLine(handsRaised: Int): String = when {
        handsRaised <= 0 -> ""
        handsRaised == 1 -> "A hand is raised here."
        else -> "$handsRaised hands are raised here."
    }

    /** Who decides a petition, in plain words (Slice 3). */
    fun petitionCourtWords(petition: Petition): String =
        if (petition.courtKind == "chapter" && petition.courtPlaceName != null) {
            "the chapter of ${petition.courtPlaceName}"
        } else {
            "the founding Table"
        }

    /** One petition's state in plain words. */
    fun petitionStateLine(petition: Petition): String = when (petition.status) {
        "placed" -> "Placed on the tree by ${petition.decidedBy ?: "the Table"}."
        "declined" -> {
            val words = petition.decisionWords?.ifBlank { null }
            val court = capital(petitionCourtWords(petition))
            if (words == null) "$court declined this place."
            else "$court declined this place. $words"
        }
        else -> "Waiting for ${petitionCourtWords(petition)}."
    }

    const val CHAPTER_TITLE = "THE CHAPTER"
    const val LEDGER_WINDOW_TITLE = "THE LEDGER WINDOW"
    const val LEDGER_WINDOW_EMPTY = "No case of this place stands in the ledger yet."

    /** The Core's chapter sentences, whole. */
    const val CHAPTER_POOL_SENTENCE =
        "Only a member of this place can stand for its chapter. Declare this place — home, roots, or road — and the standing is yours."
    const val CHAPTER_STEWARD_MEMBER_SENTENCE =
        "Only a member of this place can stand as its steward. Declare this place — home, roots, or road — and the standing is yours."
    const val CHAPTER_STEWARD_TIER_SENTENCE =
        "A place seats a steward at nine members, when it stands as a village. This place does not stand there yet."
    const val CHAPTER_STEWARD_HELD_SENTENCE = "You do not hold this place's stewardship."
    const val CHAPTER_WELCOME_SENTENCE =
        "The welcome words are set by this place's steward — the housekeeping is theirs."
    const val CHAPTER_PIN_SENTENCE =
        "Pinning is this place's steward's housekeeping — it is not yours to do."
    const val CHAPTER_PIN_BOARD_SENTENCE = "That post does not stand on this place's board."
    const val CHAPTER_DUTY_TIER_SENTENCE =
        "A place seats its own Hunt duty-holders at 333 members, when it stands as a city in full. Until then the Hunt's duty stays with the founding Table's roster."
    const val CHAPTER_DUTY_COUNCIL_SENTENCE =
        "Duty-holders here are seated by this place's council — the steward grown into three."
    const val CHAPTER_DUTY_MEMBER_SENTENCE =
        "A duty-holder is seated from this place's own members."

    fun petitionChapterSentence(placeName: String): String =
        "The chapter of $placeName decides petitions for the places under it. Only its seated members can decide this one."

    /** The court over a place, in plain words. */
    fun chapterCourtLine(chapter: PlaceChapter): String = when {
        chapter.chapterStands -> "Its own chapter of the Round Table sits here."
        chapter.memberCount >= 33 ->
            "This place may seat its own chapter — ${chapter.seats.size} of 3 seats stand filled. Until then the founding Table holds its cases in trust."
        else -> "The founding Table holds this place's cases in trust."
    }

    /** The steward's line, or the council's in a city. */
    fun stewardLine(chapter: PlaceChapter): String = when {
        chapter.council.isNotEmpty() ->
            "The council: ${chapter.council.joinToString(", ")} — the steward grown into three."
        chapter.steward != null -> "Steward: ${chapter.steward}."
        chapter.memberCount >= 9 -> "No steward stands here yet. A member of the place may stand."
        else -> "A steward may stand at nine members."
    }

    /** The chapter's bench, or the pool still gathering. */
    fun seatsLine(chapter: PlaceChapter): String = when {
        chapter.seats.isEmpty() && chapter.pool.isEmpty() ->
            "No one stands for the chapter yet."
        chapter.seats.isEmpty() ->
            "${chapter.pool.size} stand in the pool. The chapter seats three."
        chapter.sortitionBasis != null ->
            "Its chapter sits: ${chapter.seats.joinToString(", ")} — drawn by lot from the pool of ${chapter.sortitionPoolSize ?: chapter.pool.size}. Any member may recompute the draw."
        else ->
            "Its chapter sits: ${chapter.seats.joinToString(", ")}."
    }

    /** The place's own Hunt duty-holders, when it seats any. */
    fun dutyLine(chapter: PlaceChapter): String =
        if (chapter.dutyHolders.isEmpty()) ""
        else "Its Hunt duty-holders: ${chapter.dutyHolders.joinToString(", ")}."

    /** One ledger window line, in plain words. */
    fun ledgerWindowLine(entry: LedgerWindowEntry): String {
        val what = when (entry.kind) {
            "case_opened" -> "Case ${entry.caseId} opened"
            "verdict" -> "Case ${entry.caseId} — verdict ${(entry.verdict ?: "spoken").uppercase()}"
            "appeal_opened" -> "Case ${entry.caseId} — appeal opened"
            "appeal_verdict" -> "Case ${entry.caseId} — appeal ${(entry.appealVerdict ?: "spoken").uppercase()}"
            "carried" -> "Case ${entry.caseId} carried up"
            "hunt_quarantine" -> "Case ${entry.caseId} — the Hunt quarantines"
            "hunt_escalation" -> "Case ${entry.caseId} — the Hunt takes it up"
            "collapsed" -> "Case ${entry.caseId} — the words fold"
            "uncollapsed" -> "Case ${entry.caseId} — the words stand again"
            else -> "Case ${entry.caseId} — ${entry.kind}"
        }
        return "${entry.seq} · $what · ${entry.court}."
    }

    /**
     * The planted child's slug: lowercase ASCII alphanumerics
     * stand; every other run folds to one '-'; trimmed; an
     * empty fold falls back to place-{petitionId}.
     */
    fun petitionSlug(name: String, petitionId: Long): String {
        val folded = StringBuilder()
        var inRun = false
        for (ch in name.trim().lowercase()) {
            if (ch in 'a'..'z' || ch in '0'..'9') {
                folded.append(ch); inRun = false
            } else if (!inRun) {
                folded.append('-'); inRun = true
            }
        }
        val slug = folded.toString().trim('-')
        return slug.ifEmpty { "place-$petitionId" }
    }

    /** Earth: where the walk starts when no home stands. */
    const val EARTH_ID = "pl:EARTH"

    /** A home is declared at a town-or-city-level place:
     *  level 5 (a town or city) or 6 (a part of one). */
    fun isDeclarable(level: Int): Boolean = level >= 5

    /** The §5.1 tier word for a lit place, by its members —
     *  the same words the Core speaks, kept for the fake. */
    fun tierWord(memberCount: Int): String = when (memberCount) {
        0 -> "dark"
        1 -> "first light"
        in 2..8 -> "hearth"
        in 9..32 -> "village"
        in 33..332 -> "chapter"
        else -> "city in full"
    }

    fun memberWords(count: Int): String = when (count) {
        0 -> "No members."
        1 -> "1 member."
        else -> "$count members."
    }

    private fun capital(word: String): String =
        word.replaceFirstChar { it.uppercase() }

    /**
     * One place's light in plain words, from the Core's own
     * state + light + count. Dark reads "No one yet." — never
     * a lock, never greyed. Dormant says it was lit once.
     * A place on a lit path has no members of its own and
     * says so. A lit place reads its light word and its
     * member count as a number.
     */
    fun lightLine(state: String, light: String, memberCount: Int): String = when {
        state == "dark" -> "No one yet."
        state == "dormant" -> "It was lit once. No one is here now."
        light == "on a lit path" -> "On a lit path. No one here yet."
        else -> "${capital(light)}. ${memberWords(memberCount)}"
    }

    fun childLine(child: PlaceChild): String =
        lightLine(child.state, child.light, child.memberCount)

    fun roomLine(room: PlaceRoom): String =
        lightLine(room.state, room.light, room.memberCount)

    /** Where the walk starts: my home place, or Earth. */
    fun startPlace(mine: MyPlaces?): String = mine?.home ?: EARTH_ID

    /** The path of stones at the top: the ancestor chain,
     *  root-first, with the place I stand in last. */
    fun pathStones(ancestors: List<PlaceDoor>, place: PlaceDoor): List<PlaceDoor> =
        ancestors + place

    /** My leaf, named plainly: "Your leaf: Crestview / @you". */
    fun leafLine(mine: MyPlaces, homeName: String?): String {
        val leaf = mine.leaf ?: return NO_LEAF
        val member = leaf.substringAfterLast("/@").ifBlank { mine.member }
        val name = homeName?.ifBlank { null } ?: mine.home ?: leaf
        return "Your leaf: $name / @$member"
    }
}

/**
 * The Commons door on the Plaza panel (space 14), beside the
 * Work Board door: it stands under exactly the Work Board
 * door's guard — grown-up members only. In family mode the
 * Plaza itself is an absent space (FamilyMode's map: 14 and
 * 15 both absent), so the family grid never shows the panel
 * at all and this door changes nothing there; the Core's
 * family sentence at declare is the backstop.
 */
object CommonsDoor {
    fun stands(isKid: Boolean, familyKnownNotFamily: Boolean): Boolean =
        !isKid && familyKnownNotFamily
}

/** The places wire: parsers and body builders, pure. */
object PlacesWire {

    fun parseDoor(json: JSONObject): PlaceDoor = PlaceDoor(
        id = json.optString("id"),
        name = json.optString("name"),
        level = json.optInt("level"),
        retired = json.optBoolean("retired"),
    )

    private fun parseDoors(array: JSONArray?): List<PlaceDoor> =
        (0 until (array?.length() ?: 0)).map { parseDoor(array!!.getJSONObject(it)) }

    private fun stringList(array: JSONArray?): List<String> =
        (0 until (array?.length() ?: 0)).map { array!!.optString(it) }

    fun parseTree(json: JSONObject): PlaceTree {
        val childrenJson = json.optJSONArray("children")
        return PlaceTree(
            packVersion = json.optString("pack_version"),
            place = parseDoor(json.getJSONObject("place")),
            state = json.optString("state"),
            light = json.optString("light"),
            memberCount = json.optInt("member_count"),
            ancestors = parseDoors(json.optJSONArray("ancestors")),
            children = (0 until (childrenJson?.length() ?: 0)).map { index ->
                val child = childrenJson!!.getJSONObject(index)
                PlaceChild(
                    door = parseDoor(child),
                    state = child.optString("state"),
                    light = child.optString("light"),
                    memberCount = child.optInt("member_count"),
                    handsRaised = child.optInt("hands_raised"),
                )
            },
            handsRaised = json.optInt("hands_raised"),
        )
    }

    fun parseRoom(json: JSONObject): PlaceRoom {
        val people = json.optJSONObject("people")
        val furniture = json.optJSONObject("furniture")
        val placeBoard = furniture?.optJSONObject("place_board")
        val window = json.optJSONObject("ledger_window")?.optJSONArray("entries")
        return PlaceRoom(
            place = parseDoor(json.getJSONObject("place")),
            ancestors = parseDoors(json.optJSONArray("ancestors")),
            state = json.optString("state"),
            light = json.optString("light"),
            memberCount = json.optInt("member_count"),
            peopleCount = people?.optInt("count") ?: json.optInt("member_count"),
            listed = stringList(people?.optJSONArray("listed")),
            benevolence = json.optString("benevolence").ifBlank { null },
            dormant = json.optBoolean("dormant"),
            wokenAt = if (json.isNull("woken_at")) null else json.optLong("woken_at"),
            tableChapter = furniture?.optString("table_chapter").orEmpty(),
            boardTopicId = placeBoard?.optString("topic_id")?.ifBlank { null },
            handsRaised = json.optInt("hands_raised"),
            chapter = json.optJSONObject("chapter")?.let { parseChapter(it) },
            ledgerWindow = (0 until (window?.length() ?: 0)).map {
                parseLedgerWindowEntry(window!!.getJSONObject(it))
            },
            businessesCount = furniture?.optJSONObject("businesses")?.let {
                if (it.has("count")) it.optInt("count") else null
            },
        )
    }

    /** One place's chapter, from the room or a chapter road. */
    fun parseChapter(json: JSONObject): PlaceChapter {
        val sortition = json.optJSONObject("sortition")
        val you = json.optJSONObject("you")
        return PlaceChapter(
            placeId = json.optString("place_id"),
            tier = json.optString("tier"),
            memberCount = json.optInt("member_count"),
            court = json.optString("court"),
            chapterStands = json.optBoolean("chapter_stands"),
            steward = if (json.isNull("steward")) null else json.optString("steward").ifBlank { null },
            council = stringList(json.optJSONArray("council")),
            seats = stringList(json.optJSONArray("seats")),
            pool = stringList(json.optJSONArray("pool")),
            sortitionBasis = sortition?.optString("basis")?.ifBlank { null },
            sortitionPoolSize = if (sortition == null) null else sortition.optInt("pool_size"),
            dutyHolders = stringList(json.optJSONArray("duty_holders")),
            welcomeWords = if (json.isNull("welcome_words")) null else json.optString("welcome_words").ifBlank { null },
            pins = stringList(json.optJSONArray("pins")),
            you = ChapterYou(
                declaredHere = you?.optBoolean("declared_here") ?: false,
                inPool = you?.optBoolean("in_pool") ?: false,
                seated = you?.optBoolean("seated") ?: false,
                stewardship = you?.optBoolean("stewardship") ?: false,
                duty = you?.optBoolean("duty") ?: false,
            ),
        )
    }

    fun parseLedgerWindowEntry(json: JSONObject): LedgerWindowEntry = LedgerWindowEntry(
        seq = json.optLong("seq"),
        at = json.optLong("at"),
        kind = json.optString("kind"),
        caseId = json.optLong("case_id"),
        actor = json.optString("actor"),
        verdict = if (json.isNull("verdict")) null else json.optString("verdict").ifBlank { null },
        appealVerdict = if (json.isNull("appeal_verdict")) null else json.optString("appeal_verdict").ifBlank { null },
        court = json.optString("court"),
    )

    fun parseMine(json: JSONObject): MyPlaces = MyPlaces(
        member = json.optString("member"),
        home = if (json.isNull("home")) null else json.optString("home").ifBlank { null },
        roots = stringList(json.optJSONArray("roots")),
        road = stringList(json.optJSONArray("road")),
        leaf = if (json.isNull("leaf")) null else json.optString("leaf").ifBlank { null },
        declaredAt = if (json.isNull("declared_at")) null else json.optLong("declared_at"),
    )

    fun parseDeclareAnswer(json: JSONObject): DeclareAnswer = DeclareAnswer(
        member = json.optString("member"),
        home = if (json.isNull("home")) null else json.optString("home").ifBlank { null },
        roots = stringList(json.optJSONArray("roots")),
        road = stringList(json.optJSONArray("road")),
        leaf = if (json.isNull("leaf")) null else json.optString("leaf").ifBlank { null },
        newlyWoken = stringList(json.optJSONArray("newly_woken")),
        wentDormant = stringList(json.optJSONArray("went_dormant")),
    )

    fun parseBoard(json: JSONObject): PlaceBoard {
        val postsJson = json.optJSONArray("posts")
        return PlaceBoard(
            placeId = json.optString("place_id"),
            kind = json.optString("kind"),
            topicId = if (json.isNull("topic_id")) null else json.optString("topic_id").ifBlank { null },
            posts = (0 until (postsJson?.length() ?: 0)).map { index ->
                val post = postsJson!!.getJSONObject(index)
                PlacePost(
                    postId = post.optString("post_id"),
                    author = post.optString("author"),
                    body = post.optString("body"),
                    createdAtUnix = post.optLong("created_at_unix"),
                    held = post.optBoolean("held"),
                )
            },
        )
    }

    fun parsePost(json: JSONObject): PlacePost = PlacePost(
        postId = json.optString("post_id"),
        author = json.optString("author"),
        body = json.optString("body"),
        createdAtUnix = json.optLong("created_at_unix"),
        held = json.optBoolean("held"),
    )

    /** The declare body. This face declares HOME only —
     *  roots and road are left empty for a later face; the
     *  Core takes them when a face offers them. */
    fun buildDeclareBody(home: String): JSONObject =
        JSONObject().put("home", home)

    /** The full declare body, for when a face offers all three. */
    fun buildDeclareBody(home: String, roots: List<String>, road: List<String>): JSONObject =
        JSONObject()
            .put("home", home)
            .put("roots", JSONArray(roots))
            .put("road", JSONArray(road))

    fun buildBoardPostBody(body: String): JSONObject =
        JSONObject().put("body", body)

    fun parsePetition(json: JSONObject): Petition {
        val court = json.optJSONObject("court")
        return Petition(
            id = json.optLong("id"),
            name = json.optString("name"),
            parentId = json.optString("parent_id"),
            parentName = json.optString("parent_name"),
            by = json.optString("by"),
            proposedAt = json.optLong("proposed_at"),
            status = json.optString("status"),
            decidedBy = if (json.isNull("decided_by")) null else json.optString("decided_by").ifBlank { null },
            decidedAt = if (json.isNull("decided_at")) null else json.optLong("decided_at"),
            decisionWords = if (json.isNull("decision_words")) null else json.optString("decision_words").ifBlank { null },
            placeId = if (json.isNull("place_id")) null else json.optString("place_id").ifBlank { null },
            mine = json.optBoolean("mine"),
            decidable = json.optBoolean("decidable"),
            courtKind = court?.optString("kind")?.ifBlank { null } ?: "founding",
            courtPlaceName = court?.optString("place_name")?.ifBlank { null },
        )
    }

    fun parsePetitions(json: JSONObject): List<Petition> {
        val array = json.optJSONArray("petitions")
        return (0 until (array?.length() ?: 0)).map { parsePetition(array!!.getJSONObject(it)) }
    }

    fun buildProposeBody(name: String, parentId: String): JSONObject =
        JSONObject().put("name", name).put("parent_id", parentId)

    fun buildDecideBody(id: Long, place: Boolean, words: String): JSONObject =
        JSONObject()
            .put("id", id)
            .put("decision", if (place) "place" else "decline")
            .put("words", words)

    /** The chapter roads' bodies (Slice 3). */
    fun buildStandBody(stand: Boolean): JSONObject =
        JSONObject().put("stand", stand)

    fun buildWelcomeBody(words: String): JSONObject =
        JSONObject().put("words", words)

    fun buildPinBody(postId: String, pinned: Boolean): JSONObject =
        JSONObject().put("post_id", postId).put("pinned", pinned)

    fun buildDutyBody(member: String, seat: Boolean): JSONObject =
        JSONObject().put("member", member).put("seat", seat)
}
