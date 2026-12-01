package com.macksie.app.places

import kotlinx.coroutines.delay
import java.io.IOException

/**
 * Offline stand-in: a small tree in the real pack's shape —
 * Earth, North America, the United States, Florida, Okaloosa
 * County, Crestview and Niceville; and, ragged as the real
 * pack is, Europe, Andorra, Encamp, and Vila standing under
 * Encamp with no second-admin land between. Crestview
 * carries the Benevolence slot, as on the Core. The fake
 * member declares, wakes, and speaks exactly as the Core
 * allows, and refuses in the Core's own words.
 */
class FakePlacesRepository(
    private val me: String = "maxwell",
    var family: Boolean = false,
    /** Whether the fake member holds a seat at the Round
     *  Table. Default false: petitions are never decidable
     *  until a test (or a face) seats the member. */
    var seated: Boolean = false,
    /** Synthetic neighbours: the other members declared at a
     *  place, by name (Slice 3). The fake's own member is
     *  added wherever they declared. With neighbours a place
     *  can stand at the village, chapter, and city tiers, so
     *  the chapter faces can be exercised whole. */
    var neighbours: Map<String, List<String>> = emptyMap(),
) : PlacesRepository {

    private data class Node(
        val id: String,
        val name: String,
        val level: Int,
        val parent: String?,
    )

    private val nodes = mutableListOf(
        Node("pl:EARTH", "Earth", 0, null),
        Node("pl:CONT:NA", "North America", 1, "pl:EARTH"),
        Node("pl:CONT:EU", "Europe", 1, "pl:EARTH"),
        Node("pl:US", "United States", 2, "pl:CONT:NA"),
        Node("pl:AD", "Andorra", 2, "pl:CONT:EU"),
        Node("pl:US:FL", "Florida", 3, "pl:US"),
        Node("pl:AD:03", "Encamp", 3, "pl:AD"),
        Node("pl:US:FL:Okaloosa", "Okaloosa County", 4, "pl:US:FL"),
        Node("pl:US:FL:Okaloosa:4152311", "Crestview", 5, "pl:US:FL:Okaloosa"),
        Node("pl:US:FL:Okaloosa:4152758", "Niceville", 5, "pl:US:FL:Okaloosa"),
        Node("pl:AD:03:3038832", "Vila", 5, "pl:AD:03"),
    )
    private val byId: Map<String, Node> get() = nodes.associateBy { it.id }

    private var declared: MyPlaces? = null
    private val wokenAt = mutableMapOf<String, Long>()
    private val boards = mutableMapOf<String, MutableList<PlacePost>>()
    private var clock = 1_796_000_000L
    private val petitionStore = mutableListOf<Petition>()
    private var nextPetitionId = 1L
    // The chapters (Slice 3): pools in standing order,
    // stewards, welcome words, pins, and place-seated duty.
    private val pools = mutableMapOf<String, MutableList<String>>()
    private val stewards = mutableMapOf<String, String>()
    private val welcomes = mutableMapOf<String, String>()
    private val pinStore = mutableMapOf<String, MutableList<String>>()
    private val dutyStore = mutableMapOf<String, MutableList<String>>()

    private fun door(node: Node) = PlaceDoor(node.id, node.name, node.level)

    private fun ancestorsOf(id: String): List<PlaceDoor> {
        val chain = mutableListOf<Node>()
        var parent = byId[id]?.parent
        while (parent != null) {
            val node = byId[parent] ?: break
            chain.add(node)
            parent = node.parent
        }
        return chain.reversed().map { door(it) }
    }

    private fun isAncestorOf(ancestor: String, id: String): Boolean {
        var parent = byId[id]?.parent
        while (parent != null) {
            if (parent == ancestor) return true
            parent = byId[parent]?.parent
        }
        return false
    }

    /** Members of the place itself: members who declared
     *  this very place — the fake's synthetic neighbours,
     *  plus the fake member where they declared it.
     *  (Belonging is wider — see [belongs] — but an ancestor's
     *  own count stands at 0 while its light reads "on a lit
     *  path", as the Core reads it.) */
    private fun memberCount(id: String): Int = declarersOf(id).size

    /** The place's declarers: its neighbours, and me where I
     *  declared it — the chapters' counting set. */
    private fun declarersOf(id: String): List<String> {
        val out = (neighbours[id] ?: emptyList()).toMutableList()
        val mine = declared
        if (mine != null && mine.declared.any { it == id } && me !in out) out.add(me)
        return out
    }

    /** Whether anything under this place (or the place
     *  itself) stands declared — the lit path runs through. */
    private fun pathLit(id: String): Boolean {
        val mine = declared ?: return false
        return mine.declared.any { it == id || isAncestorOf(id, it) }
    }

    private fun lightOf(id: String): Pair<String, String> {
        val count = memberCount(id)
        if (count > 0) return "lit" to PlacesWords.tierWord(count)
        if (pathLit(id)) return "lit" to "on a lit path"
        if (wokenAt.containsKey(id)) return "dormant" to "dormant"
        return "dark" to "dark"
    }

    private fun belongs(placeId: String): Boolean {
        val mine = declared ?: return false
        return mine.declared.any { it == placeId || isAncestorOf(placeId, it) }
    }

    override suspend fun tree(from: String): PlaceTree {
        delay(20)
        val node = byId[from] ?: throw IOException(
            "That place is not on the tree. The tree holds the places the World Pack names.",
        )
        val (state, light) = lightOf(from)
        return PlaceTree(
            packVersion = "world-v2026.1",
            place = door(node),
            state = state,
            light = light,
            memberCount = memberCount(from),
            ancestors = ancestorsOf(from),
            children = nodes.filter { it.parent == from }.map { child ->
                val (childState, childLight) = lightOf(child.id)
                PlaceChild(door(child), childState, childLight, memberCount(child.id))
            },
        )
    }

    /** One place's chapter, derived as the Core derives it —
     *  with one stand-in's simplification, spoken plainly: the
     *  fake's lot at the city tier speaks the pool in standing
     *  order where the Core draws by lot from the same pool. */
    private fun chapterOf(placeId: String): PlaceChapter {
        val declarers = declarersOf(placeId)
        val count = declarers.size
        val pool = (pools[placeId] ?: emptyList()).filter { it in declarers }
        val steward = stewards[placeId]?.takeIf { it in declarers }
        val city = count >= 333
        val seats = pool.take(3)
        val council = if (city) {
            if (steward != null) {
                listOf(steward) + pool.filter { it != steward }.take(2)
            } else {
                pool.take(3)
            }
        } else {
            emptyList()
        }
        val stands = count >= 33 && seats.size >= 3
        return PlaceChapter(
            placeId = placeId,
            tier = PlacesWords.tierWord(count),
            memberCount = count,
            court = if (stands) "its own chapter sits" else "held in trust by the founding Table",
            chapterStands = stands,
            steward = if (city) null else steward,
            council = council,
            seats = seats,
            pool = pool,
            sortitionBasis = if (city) {
                "chapter-lot|place:$placeId|pool:${pool.sorted().joinToString(",")}"
            } else {
                null
            },
            sortitionPoolSize = if (city) pool.size else null,
            dutyHolders = (dutyStore[placeId] ?: emptyList()).filter { it in declarers },
            welcomeWords = welcomes[placeId],
            pins = pinStore[placeId]?.toList() ?: emptyList(),
            you = ChapterYou(
                declaredHere = me in declarers,
                inPool = me in pool,
                seated = me in seats,
                stewardship = steward == me || me in council,
                duty = me in (dutyStore[placeId] ?: emptyList()),
            ),
        )
    }

    override suspend fun room(placeId: String): PlaceRoom {
        delay(20)
        val node = byId[placeId] ?: throw IOException(
            "That place is not on the tree. The tree holds the places the World Pack names.",
        )
        val (state, light) = lightOf(placeId)
        val count = memberCount(placeId)
        val chapter = chapterOf(placeId)
        return PlaceRoom(
            place = door(node),
            ancestors = ancestorsOf(placeId),
            state = state,
            light = light,
            memberCount = count,
            peopleCount = count,
            listed = emptyList(),
            benevolence = if (placeId == "pl:US:FL:Okaloosa:4152311") "Crestview" else null,
            dormant = state == "dormant",
            wokenAt = wokenAt[placeId],
            tableChapter = when {
                chapter.chapterStands -> "Its own chapter of the Round Table sits here."
                count >= 33 ->
                    "This place may seat its own chapter of the Round Table — ${chapter.seats.size} of 3 seats stand filled."
                else -> "held in trust by the founding Table"
            },
            boardTopicId = if (wokenAt.containsKey(placeId)) "fake-topic-$placeId" else null,
            chapter = chapter,
            ledgerWindow = emptyList(),
        )
    }

    override suspend fun mine(): MyPlaces {
        delay(20)
        return declared ?: MyPlaces(me, null, emptyList(), emptyList(), null, null)
    }

    override suspend fun declareHome(placeId: String): DeclareAnswer {
        delay(20)
        if (family) throw IOException(PlacesWords.FAMILY_SENTENCE)
        val node = byId[placeId] ?: throw IOException(
            "That place is not on the tree. The tree holds the places the World Pack names.",
        )
        val before = declared
        // The new home and every place on its way up wake if
        // they have never woken; a place left behind with no
        // one under it goes dormant and keeps its history
        // (its woken day and its board stand).
        val path = ancestorsOf(placeId).map { it.id } + placeId
        declared = MyPlaces(
            member = me,
            home = placeId,
            roots = before?.roots ?: emptyList(),
            road = before?.road ?: emptyList(),
            leaf = "$placeId/@$me",
            declaredAt = ++clock,
        )
        val newlyWoken = mutableListOf<String>()
        for (id in path) {
            if (pathLit(id) && !wokenAt.containsKey(id)) {
                wokenAt[id] = clock
                newlyWoken.add(id)
            }
        }
        // The waking stone on the home place's own board.
        if (placeId in newlyWoken) {
            boards.getOrPut(placeId) { mutableListOf() }.add(
                PlacePost(
                    postId = "fake-stone-$placeId",
                    author = me,
                    body = "${node.name} woke today: a first neighbour declared this place, and its light is lit.",
                    createdAtUnix = clock,
                ),
            )
        }
        val wentDormant = before?.declared
            ?.filter { !pathLit(it) && wokenAt.containsKey(it) } ?: emptyList()
        return DeclareAnswer(
            member = me,
            home = placeId,
            roots = declared!!.roots,
            road = declared!!.road,
            leaf = declared!!.leaf,
            newlyWoken = newlyWoken,
            wentDormant = wentDormant,
        )
    }

    override suspend fun board(placeId: String): PlaceBoard {
        delay(20)
        if (!byId.containsKey(placeId)) {
            throw IOException(
                "That place is not on the tree. The tree holds the places the World Pack names.",
            )
        }
        return PlaceBoard(
            placeId = placeId,
            kind = "place",
            topicId = if (wokenAt.containsKey(placeId)) "fake-topic-$placeId" else null,
            posts = boards[placeId]?.toList() ?: emptyList(),
        )
    }

    override suspend fun postToBoard(placeId: String, body: String): PlacePost {
        delay(20)
        if (!belongs(placeId)) throw IOException(PlacesWords.BOARD_BELONG_SENTENCE)
        if (!wokenAt.containsKey(placeId)) throw IOException(PlacesWords.BOARD_DARK_SENTENCE)
        val post = PlacePost(
            postId = "fake-post-${++clock}",
            author = me,
            body = body,
            createdAtUnix = clock,
        )
        boards.getOrPut(placeId) { mutableListOf() }.add(post)
        return post
    }

    // ----- The chapters (Slice 3) -----

    override suspend fun volunteer(placeId: String, stand: Boolean): PlaceChapter {
        delay(20)
        if (!byId.containsKey(placeId)) {
            throw IOException(
                "That place is not on the tree. The tree holds the places the World Pack names.",
            )
        }
        if (stand && me !in declarersOf(placeId)) {
            throw IOException(PlacesWords.CHAPTER_POOL_SENTENCE)
        }
        val pool = pools.getOrPut(placeId) { mutableListOf() }
        if (stand) {
            if (me !in pool) pool.add(me)
        } else {
            pool.remove(me)
        }
        return chapterOf(placeId)
    }

    override suspend fun standAsSteward(placeId: String, stand: Boolean): PlaceChapter {
        delay(20)
        if (!byId.containsKey(placeId)) {
            throw IOException(
                "That place is not on the tree. The tree holds the places the World Pack names.",
            )
        }
        if (stand) {
            if (memberCount(placeId) < 9) {
                throw IOException(PlacesWords.CHAPTER_STEWARD_TIER_SENTENCE)
            }
            if (me !in declarersOf(placeId)) {
                throw IOException(PlacesWords.CHAPTER_STEWARD_MEMBER_SENTENCE)
            }
            stewards[placeId] = me
        } else {
            if (stewards[placeId] != me) {
                throw IOException(PlacesWords.CHAPTER_STEWARD_HELD_SENTENCE)
            }
            stewards.remove(placeId)
        }
        return chapterOf(placeId)
    }

    override suspend fun setWelcome(placeId: String, words: String): PlaceChapter {
        delay(20)
        if (!chapterOf(placeId).you.stewardship) {
            throw IOException(PlacesWords.CHAPTER_WELCOME_SENTENCE)
        }
        val trimmed = words.trim()
        if (trimmed.isEmpty()) welcomes.remove(placeId) else welcomes[placeId] = trimmed
        return chapterOf(placeId)
    }

    override suspend fun pinPost(placeId: String, postId: String, pinned: Boolean): PlaceChapter {
        delay(20)
        if (!chapterOf(placeId).you.stewardship) {
            throw IOException(PlacesWords.CHAPTER_PIN_SENTENCE)
        }
        if (pinned && boards[placeId]?.none { it.postId == postId } != false) {
            throw IOException(PlacesWords.CHAPTER_PIN_BOARD_SENTENCE)
        }
        val pins = pinStore.getOrPut(placeId) { mutableListOf() }
        if (pinned) {
            if (postId !in pins) pins.add(postId)
        } else {
            pins.remove(postId)
        }
        return chapterOf(placeId)
    }

    override suspend fun seatDuty(placeId: String, member: String, seat: Boolean): PlaceChapter {
        delay(20)
        val chapter = chapterOf(placeId)
        if (chapter.memberCount < 333) {
            throw IOException(PlacesWords.CHAPTER_DUTY_TIER_SENTENCE)
        }
        if (me !in chapter.council) {
            throw IOException(PlacesWords.CHAPTER_DUTY_COUNCIL_SENTENCE)
        }
        if (seat && member !in declarersOf(placeId)) {
            throw IOException(PlacesWords.CHAPTER_DUTY_MEMBER_SENTENCE)
        }
        val duty = dutyStore.getOrPut(placeId) { mutableListOf() }
        if (seat) {
            if (member !in duty) duty.add(member)
        } else {
            duty.remove(member)
        }
        return chapterOf(placeId)
    }

    /** Test/face helper: neighbours standing in a place's
     *  pool (the Core would have taken their standings on
     *  their own roads). */
    fun seedPool(placeId: String, names: List<String>) {
        pools.getOrPut(placeId) { mutableListOf() }.addAll(names)
    }

    /** Test/face helper: a neighbour holding a place's
     *  stewardship (taken on their own road, on the Core). */
    fun seedSteward(placeId: String, name: String) {
        stewards[placeId] = name
    }

    /** The court that decides a petition under [parentId]:
     *  the chapter of the nearest place on the parent's chain
     *  that seats one — the parent first, then upward — else
     *  the founding Table. Answers the bench and, for a
     *  chapter, its place's name. */
    private fun petitionCourt(parentId: String): Pair<List<String>, String?> {
        val chain = (ancestorsOf(parentId).map { it.id } + parentId).reversed()
        for (placeId in chain) {
            val chapter = chapterOf(placeId)
            if (chapter.chapterStands) {
                return chapter.seats to byId[placeId]?.name
            }
        }
        return (if (seated) listOf(me) else emptyList()) to null
    }

    /** A petition as this member sees it now: mine and
     *  decidable are read off the deciding court's bench and
     *  the asking (Slice 3: the court may be a chapter). */
    private fun present(stored: Petition): Petition {
        val (bench, courtName) = petitionCourt(stored.parentId)
        return stored.copy(
            mine = stored.by == me,
            decidable = stored.status == "open" && me in bench && stored.by != me,
            courtKind = if (courtName != null) "chapter" else "founding",
            courtPlaceName = courtName,
        )
    }

    override suspend fun petitions(): List<Petition> {
        delay(20)
        val open = petitionStore.filter { it.status == "open" }
        val decided = petitionStore.filter { it.status != "open" }
        return (open + decided).map { present(it) }
    }

    /** Test/face helper: another member's asking, standing
     *  open before the Table (the Core would have taken it
     *  on their own road). */
    fun seedPetition(name: String, parentId: String, by: String): Petition {
        val parent = byId[parentId]
        val petition = Petition(
            id = nextPetitionId++,
            name = name.trim(),
            parentId = parentId,
            parentName = parent?.name ?: parentId,
            by = by,
            proposedAt = ++clock,
            status = "open",
        )
        petitionStore.add(petition)
        return present(petition)
    }

    override suspend fun propose(name: String, parentId: String): Petition {
        delay(20)
        if (family) throw IOException(PlacesWords.FAMILY_SENTENCE)
        val trimmed = name.trim()
        if (trimmed.isEmpty()) throw IOException(PlacesWords.PETITION_EMPTY_SENTENCE)
        val parent = byId[parentId] ?: throw IOException(
            "That place is not on the tree. The tree holds the places the World Pack names.",
        )
        if (nodes.any { it.parent == parentId && it.name.equals(trimmed, ignoreCase = true) }) {
            throw IOException(PlacesWords.petitionSiblingSentence(parent.name))
        }
        if (petitionStore.any {
                it.status == "open" && it.parentId == parentId &&
                    it.name.equals(trimmed, ignoreCase = true)
            }
        ) {
            throw IOException(PlacesWords.petitionDuplicateSentence(parent.name))
        }
        val petition = Petition(
            id = nextPetitionId++,
            name = trimmed,
            parentId = parentId,
            parentName = parent.name,
            by = me,
            proposedAt = ++clock,
            status = "open",
        )
        petitionStore.add(petition)
        return present(petition)
    }

    override suspend fun decide(id: Long, place: Boolean, words: String): Petition {
        delay(20)
        val index = petitionStore.indexOfFirst { it.id == id }
        if (index < 0) throw IOException("That petition does not stand before the Table.")
        val stored = petitionStore[index]
        val (bench, courtName) = petitionCourt(stored.parentId)
        if (me !in bench || stored.status != "open") {
            throw IOException(
                if (courtName != null) {
                    PlacesWords.petitionChapterSentence(courtName)
                } else {
                    PlacesWords.PETITION_SEAT_SENTENCE
                },
            )
        }
        if (stored.by == me) throw IOException(PlacesWords.PETITION_OWN_SENTENCE)
        val trimmedWords = words.trim().ifBlank { null }
        val decided: Petition = if (place) {
            val baseSlug = PlacesWords.petitionSlug(stored.name, stored.id)
            var slug = baseSlug
            var suffix = 2
            while (byId.containsKey("${stored.parentId}:local:$slug")) {
                slug = "$baseSlug-${suffix++}"
            }
            val plantedId = "${stored.parentId}:local:$slug"
            val parentLevel = byId[stored.parentId]?.level ?: 0
            nodes.add(Node(plantedId, stored.name, parentLevel + 1, stored.parentId))
            stored.copy(
                status = "placed",
                decidedBy = me,
                decidedAt = ++clock,
                decisionWords = trimmedWords,
                placeId = plantedId,
            )
        } else {
            stored.copy(
                status = "declined",
                decidedBy = me,
                decidedAt = ++clock,
                decisionWords = trimmedWords,
                placeId = null,
            )
        }
        petitionStore[index] = decided
        return present(decided)
    }
}
