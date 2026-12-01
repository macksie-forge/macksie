package com.macksie.app.places

import com.macksie.app.familymode.FamilyMode
import kotlinx.coroutines.runBlocking
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test
import java.io.IOException

class PlacesWireTest {

    private val crestview = "pl:US:FL:Okaloosa:4152311"

    private val chain = """[
      {"id":"pl:EARTH","name":"Earth","level":0,"retired":false},
      {"id":"pl:CONT:NA","name":"North America","level":1,"retired":false},
      {"id":"pl:US","name":"United States","level":2,"retired":false},
      {"id":"pl:US:FL","name":"Florida","level":3,"retired":false},
      {"id":"pl:US:FL:Okaloosa","name":"Okaloosa County","level":4,"retired":false}
    ]"""

    @Test fun treeParsesChainAndChildrenWithLight() {
        val tree = PlacesWire.parseTree(JSONObject(
            """{"pack_version":"world-v2026.1",
              "place":{"id":"pl:US:FL:Okaloosa","name":"Okaloosa County","level":4,"retired":false},
              "state":"lit","light":"on a lit path","member_count":0,
              "ancestors":$chain,
              "children":[
                {"id":"$crestview","name":"Crestview","level":5,"retired":false,"state":"lit","light":"first light","member_count":1},
                {"id":"pl:US:FL:Okaloosa:4152758","name":"Niceville","level":5,"retired":false,"state":"dark","light":"dark","member_count":0}
              ]}"""
        ))
        assertEquals("world-v2026.1", tree.packVersion)
        assertEquals("Okaloosa County", tree.place.name)
        assertEquals(5, tree.ancestors.size)
        assertEquals("Earth", tree.ancestors.first().name)
        assertEquals(2, tree.children.size)
        assertEquals("first light", tree.children[0].light)
        assertEquals(1, tree.children[0].memberCount)
    }

    @Test fun pathStonesRunRootFirstAndEndWhereIStand() {
        val tree = PlacesWire.parseTree(JSONObject(
            """{"pack_version":"world-v2026.1",
              "place":{"id":"$crestview","name":"Crestview","level":5,"retired":false},
              "state":"dark","light":"dark","member_count":0,
              "ancestors":$chain,"children":[]}"""
        ))
        val stones = PlacesWords.pathStones(tree.ancestors, tree.place)
        assertEquals(
            listOf("Earth", "North America", "United States", "Florida", "Okaloosa County", "Crestview"),
            stones.map { it.name },
        )
    }

    @Test fun darkChildReadsNoOneYetNeverALock() {
        val child = PlaceChild(PlaceDoor("pl:X", "Nowhere", 5), "dark", "dark", 0)
        assertEquals("No one yet.", PlacesWords.childLine(child))
    }

    @Test fun litChildReadsItsLightWordAndCountAsANumber() {
        val one = PlaceChild(PlaceDoor("pl:X", "Crestview", 5), "lit", "first light", 1)
        assertEquals("First light. 1 member.", PlacesWords.childLine(one))
        val many = PlaceChild(PlaceDoor("pl:Y", "Big Town", 5), "lit", "village", 12)
        assertEquals("Village. 12 members.", PlacesWords.childLine(many))
    }

    @Test fun onLitPathAndDormantLinesArePlain() {
        val path = PlaceChild(PlaceDoor("pl:X", "Florida", 3), "lit", "on a lit path", 0)
        assertEquals("On a lit path. No one here yet.", PlacesWords.childLine(path))
        val dormant = PlaceChild(PlaceDoor("pl:Y", "Old Town", 5), "dormant", "dormant", 0)
        assertEquals("It was lit once. No one is here now.", PlacesWords.childLine(dormant))
    }

    @Test fun tierWordsMatchTheCore() {
        assertEquals("dark", PlacesWords.tierWord(0))
        assertEquals("first light", PlacesWords.tierWord(1))
        assertEquals("hearth", PlacesWords.tierWord(2))
        assertEquals("hearth", PlacesWords.tierWord(8))
        assertEquals("village", PlacesWords.tierWord(9))
        assertEquals("village", PlacesWords.tierWord(32))
        assertEquals("chapter", PlacesWords.tierWord(33))
        assertEquals("chapter", PlacesWords.tierWord(332))
        assertEquals("city in full", PlacesWords.tierWord(333))
    }

    @Test fun roomParsesPeopleAsCountOnlyAndBenevolence() {
        val room = PlacesWire.parseRoom(JSONObject(
            """{"place":{"id":"$crestview","name":"Crestview","level":5,"retired":false},
              "ancestors":$chain,"state":"lit","light":"first light","member_count":1,
              "people":{"count":1,"listed":[]},
              "woken_at":1796000000,"dormant":false,
              "furniture":{"place_board":{"kind":"place","address":"$crestview","topic_id":"t-1"},
                "benevolence":"Crestview","table_chapter":"held in trust by the founding Table",
                "topic_boards":[],"ledger_window":{"entries":0}},
              "benevolence":"Crestview"}"""
        ))
        assertEquals("Crestview", room.place.name)
        assertEquals(1, room.peopleCount)
        assertTrue(room.listed.isEmpty())
        assertEquals("Crestview", room.benevolence)
        assertEquals("t-1", room.boardTopicId)
        assertEquals(1796000000L, room.wokenAt)
        assertFalse(room.dormant)
    }

    @Test fun roomParsesDarkPlaceWithNoBenevolence() {
        val room = PlacesWire.parseRoom(JSONObject(
            """{"place":{"id":"pl:AD:03:3038832","name":"Vila","level":5,"retired":false},
              "ancestors":[],"state":"dark","light":"dark","member_count":0,
              "people":{"count":0,"listed":[]},
              "woken_at":null,"dormant":false,
              "furniture":{"place_board":{"kind":"place","address":"pl:AD:03:3038832","topic_id":null},
                "benevolence":null,"table_chapter":"held in trust by the founding Table",
                "topic_boards":[],"ledger_window":{"entries":0}},
              "benevolence":null}"""
        ))
        assertNull(room.benevolence)
        assertNull(room.boardTopicId)
        assertNull(room.wokenAt)
        assertEquals("No one yet.", PlacesWords.roomLine(room))
    }

    @Test fun mineParsesDeclaredPlacesAndLeaf() {
        val mine = PlacesWire.parseMine(JSONObject(
            """{"member":"maxwell","home":"$crestview","roots":[],"road":[],
              "leaf":"$crestview/@maxwell","declared_at":1796000000}"""
        ))
        assertEquals(crestview, mine.home)
        assertTrue(mine.isHome(crestview))
        assertTrue(mine.isDeclared(crestview))
        assertEquals("$crestview/@maxwell", mine.leaf)
    }

    @Test fun mineParsesTheEmptyAnswer() {
        val mine = PlacesWire.parseMine(JSONObject(
            """{"member":"maxwell","home":null,"roots":[],"road":[],"leaf":null,"declared_at":null}"""
        ))
        assertNull(mine.home)
        assertNull(mine.leaf)
        assertTrue(mine.declared.isEmpty())
    }

    @Test fun startPlaceIsHomeOrEarth() {
        val withHome = MyPlaces("maxwell", crestview, emptyList(), emptyList(), "$crestview/@maxwell", 1L)
        assertEquals(crestview, PlacesWords.startPlace(withHome))
        val noHome = MyPlaces("maxwell", null, emptyList(), emptyList(), null, null)
        assertEquals("pl:EARTH", PlacesWords.startPlace(noHome))
        assertEquals("pl:EARTH", PlacesWords.startPlace(null))
    }

    @Test fun leafLineNamesThePlaceAndTheMember() {
        val mine = MyPlaces("maxwell", crestview, emptyList(), emptyList(), "$crestview/@maxwell", 1L)
        assertEquals("Your leaf: Crestview / @maxwell", PlacesWords.leafLine(mine, "Crestview"))
        val noLeaf = MyPlaces("maxwell", null, emptyList(), emptyList(), null, null)
        assertEquals(PlacesWords.NO_LEAF, PlacesWords.leafLine(noLeaf, null))
    }

    @Test fun declareBodyIsHomeOnlyInThisSlice() {
        val body = PlacesWire.buildDeclareBody(crestview)
        assertEquals(crestview, body.getString("home"))
        assertFalse(body.has("roots"))
        assertFalse(body.has("road"))
        val full = PlacesWire.buildDeclareBody(crestview, listOf("pl:AD"), emptyList())
        assertEquals(1, full.getJSONArray("roots").length())
        assertEquals(0, full.getJSONArray("road").length())
    }

    @Test fun declareAnswerParsesLeafAndWaking() {
        val answer = PlacesWire.parseDeclareAnswer(JSONObject(
            """{"member":"maxwell","home":"$crestview","roots":[],"road":[],
              "leaf":"$crestview/@maxwell","newly_woken":["$crestview"],"went_dormant":[]}"""
        ))
        assertEquals("$crestview/@maxwell", answer.leaf)
        assertEquals(listOf(crestview), answer.newlyWoken)
    }

    @Test fun boardParsesPostsAndTheDarkBoardIsHonestEmpty() {
        val board = PlacesWire.parseBoard(JSONObject(
            """{"place_id":"$crestview","kind":"place","topic_id":"t-1","posts":[
              {"post_id":"p-1","author":"maxwell","body":"Crestview woke today: a first neighbour declared this place, and its light is lit.","created_at_unix":1796000000,"held":false}
            ]}"""
        ))
        assertEquals(1, board.posts.size)
        assertEquals("maxwell", board.posts[0].author)
        val dark = PlacesWire.parseBoard(JSONObject(
            """{"place_id":"pl:AD:03:3038832","kind":"place","topic_id":null,"posts":[]}"""
        ))
        assertNull(dark.topicId)
        assertTrue(dark.posts.isEmpty())
        assertEquals("No one has spoken here yet.", PlacesWords.BOARD_EMPTY)
    }

    @Test fun boardPostBodyCarriesTheWords() {
        assertEquals("Hello, neighbours.", PlacesWire.buildBoardPostBody("Hello, neighbours.").getString("body"))
    }

    @Test fun declarableOnlyAtTownOrCityLevel() {
        assertFalse(PlacesWords.isDeclarable(0))
        assertFalse(PlacesWords.isDeclarable(2))
        assertFalse(PlacesWords.isDeclarable(4))
        assertTrue(PlacesWords.isDeclarable(5))
        assertTrue(PlacesWords.isDeclarable(6))
    }

    @Test fun fakeDeclareWakesThePlaceAndLightsThePath() = runBlocking {
        val fake = FakePlacesRepository()
        assertEquals("pl:EARTH", PlacesWords.startPlace(fake.mine()))
        val answer = fake.declareHome(crestview)
        assertEquals("$crestview/@maxwell", answer.leaf)
        assertTrue(answer.newlyWoken.contains(crestview))
        val room = fake.room(crestview)
        assertEquals("lit", room.state)
        assertEquals("first light", room.light)
        assertEquals(1, room.peopleCount)
        assertEquals("Crestview", room.benevolence)
        val county = fake.tree("pl:US:FL:Okaloosa")
        val crestviewChild = county.children.first { it.door.id == crestview }
        assertEquals("First light. 1 member.", PlacesWords.childLine(crestviewChild))
        val nicevilleChild = county.children.first { it.door.name == "Niceville" }
        assertEquals("No one yet.", PlacesWords.childLine(nicevilleChild))
        val florida = fake.room("pl:US:FL")
        assertEquals("on a lit path", florida.light)
        assertEquals(0, florida.peopleCount)
        assertEquals(crestview, PlacesWords.startPlace(fake.mine()))
    }

    @Test fun fakeBoardWakingStoneThenBelongingSpeech() = runBlocking {
        val fake = FakePlacesRepository()
        fake.declareHome(crestview)
        val board = fake.board(crestview)
        assertEquals(1, board.posts.size)
        assertTrue(board.posts[0].body.startsWith("Crestview woke today"))
        val post = fake.postToBoard(crestview, "Hello, neighbours.")
        assertEquals("Hello, neighbours.", post.body)
        assertEquals(2, fake.board(crestview).posts.size)
        // The county board is mine to speak on too: I belong
        // there because my home stands under it.
        fake.postToBoard("pl:US:FL:Okaloosa", "From Crestview.")
        // A far place refuses in the Core's own words, whole.
        try {
            fake.postToBoard("pl:AD:03:3038832", "Far away.")
            fail("posting to a place I do not belong to must refuse")
        } catch (expected: IOException) {
            assertEquals(PlacesWords.BOARD_BELONG_SENTENCE, expected.message)
        }
        // A dark place's board reads honest-empty for anyone.
        assertTrue(fake.board("pl:AD:03:3038832").posts.isEmpty())
    }

    @Test fun fakeFamilyDeclareRefusesWithTheFamilySentenceWhole() = runBlocking {
        val fake = FakePlacesRepository(family = true)
        try {
            fake.declareHome(crestview)
            fail("a family account must be refused at declare")
        } catch (expected: IOException) {
            assertEquals(PlacesWords.FAMILY_SENTENCE, expected.message)
        }
        assertNull(fake.mine().home)
    }

    @Test fun commonsDoorStandsOnlyForGrownUps() {
        assertTrue(CommonsDoor.stands(isKid = false, familyKnownNotFamily = true))
        assertFalse(CommonsDoor.stands(isKid = true, familyKnownNotFamily = true))
        assertFalse(CommonsDoor.stands(isKid = false, familyKnownNotFamily = false))
    }

    @Test fun familyModePlazaStaysAbsentSoTheDoorNeverStandsThere() {
        // The family grid's space rendering is unchanged by
        // this slice: the Plaza (14) and the Commons (15)
        // stand absent in family mode, so the Plaza panel —
        // and the Commons door on it — never stands for a
        // family account at all.
        assertTrue(14 in FamilyMode.ABSENT)
        assertTrue(15 in FamilyMode.ABSENT)
    }

    // ---- Slice 2: petitions + raised hands ----

    private val crestviewId = "pl:US:FL:Okaloosa:4152311"

    @Test fun petitionParsesFull() {
        val petition = PlacesWire.parsePetition(JSONObject(
            """{"id":1,"name":"Wrights","parent_id":"$crestviewId","parent_name":"Crestview",
              "by":"ada","proposed_at":1730000000,"status":"placed","decided_by":"cara",
              "decided_at":1730000100,"decision_words":"It stands by the school.",
              "place_id":"$crestviewId:local:wrights","mine":false,"decidable":false}"""
        ))
        assertEquals(1L, petition.id)
        assertEquals("Wrights", petition.name)
        assertEquals(crestviewId, petition.parentId)
        assertEquals("Crestview", petition.parentName)
        assertEquals("ada", petition.by)
        assertEquals(1730000000L, petition.proposedAt)
        assertEquals("placed", petition.status)
        assertEquals("cara", petition.decidedBy)
        assertEquals(1730000100L, petition.decidedAt)
        assertEquals("It stands by the school.", petition.decisionWords)
        assertEquals("$crestviewId:local:wrights", petition.placeId)
        assertFalse(petition.mine)
        assertFalse(petition.decidable)
    }

    @Test fun petitionParsesNulls() {
        val petition = PlacesWire.parsePetition(JSONObject(
            """{"id":2,"name":"Wrights","parent_id":"$crestviewId","parent_name":"Crestview",
              "by":"ada","proposed_at":1730000000,"status":"open","decided_by":null,
              "decided_at":null,"decision_words":null,"place_id":null,"mine":true,"decidable":false}"""
        ))
        assertNull(petition.decidedBy)
        assertNull(petition.decidedAt)
        assertNull(petition.decisionWords)
        assertNull(petition.placeId)
        assertTrue(petition.mine)
    }

    @Test fun petitionsListParses() {
        val list = PlacesWire.parsePetitions(JSONObject(
            """{"petitions":[
              {"id":1,"name":"Wrights","parent_id":"$crestviewId","parent_name":"Crestview","by":"ada","proposed_at":1,"status":"open","decided_by":null,"decided_at":null,"decision_words":null,"place_id":null,"mine":false,"decidable":true},
              {"id":2,"name":"Old Mill","parent_id":"$crestviewId","parent_name":"Crestview","by":"maxwell","proposed_at":2,"status":"declined","decided_by":"cara","decided_at":3,"decision_words":"Not a place.","place_id":null,"mine":true,"decidable":false}
            ]}"""
        ))
        assertEquals(2, list.size)
        assertTrue(list[0].decidable)
        assertEquals("declined", list[1].status)
    }

    @Test fun handsParseOnRoomAndChildrenPresentAndAbsent() {
        val tree = PlacesWire.parseTree(JSONObject(
            """{"pack_version":"world-v2026.1",
              "place":{"id":"pl:US:FL:Okaloosa","name":"Okaloosa County","level":4,"retired":false},
              "state":"lit","light":"on a lit path","member_count":0,"hands_raised":3,
              "ancestors":$chain,
              "children":[
                {"id":"$crestviewId","name":"Crestview","level":5,"retired":false,"state":"lit","light":"first light","member_count":1,"hands_raised":2},
                {"id":"pl:US:FL:Okaloosa:4152758","name":"Niceville","level":5,"retired":false,"state":"dark","light":"dark","member_count":0}
              ]}"""
        ))
        assertEquals(3, tree.handsRaised)
        assertEquals(2, tree.children[0].handsRaised)
        assertEquals(0, tree.children[1].handsRaised)
        val room = PlacesWire.parseRoom(JSONObject(
            """{"place":{"id":"$crestviewId","name":"Crestview","level":5,"retired":false},
              "ancestors":$chain,"state":"lit","light":"first light","member_count":1,"hands_raised":1,
              "people":{"count":1,"listed":[]},"woken_at":null,"dormant":false,
              "furniture":{"place_board":{"kind":"place","address":"$crestviewId","topic_id":null},
                "benevolence":null,"table_chapter":"held in trust by the founding Table",
                "topic_boards":[],"ledger_window":{"entries":0}},"benevolence":null}"""
        ))
        assertEquals(1, room.handsRaised)
        val roomAbsent = PlacesWire.parseRoom(JSONObject(
            """{"place":{"id":"$crestviewId","name":"Crestview","level":5,"retired":false},
              "ancestors":$chain,"state":"dark","light":"dark","member_count":0,
              "people":{"count":0,"listed":[]},"woken_at":null,"dormant":false,
              "furniture":{"place_board":{"kind":"place","address":"$crestviewId","topic_id":null},
                "benevolence":null,"table_chapter":"held in trust by the founding Table",
                "topic_boards":[],"ledger_window":{"entries":0}},"benevolence":null}"""
        ))
        assertEquals(0, roomAbsent.handsRaised)
    }

    @Test fun handsLinesAtZeroOneAndTwo() {
        assertEquals("", PlacesWords.handsLine(0))
        assertEquals("A hand is raised here.", PlacesWords.handsLine(1))
        assertEquals("2 hands are raised here.", PlacesWords.handsLine(2))
    }

    @Test fun petitionStateLinesArePlain() {
        val open = Petition(1, "Wrights", crestviewId, "Crestview", "ada", 1L, "open")
        assertEquals("Waiting for the founding Table.", PlacesWords.petitionStateLine(open))
        val placed = open.copy(status = "placed", decidedBy = "cara")
        assertEquals("Placed on the tree by cara.", PlacesWords.petitionStateLine(placed))
        val declined = open.copy(status = "declined", decidedBy = "cara")
        assertEquals("The founding Table declined this place.", PlacesWords.petitionStateLine(declined))
        val declinedWords = declined.copy(decisionWords = "It is a road, not a place.")
        assertEquals(
            "The founding Table declined this place. It is a road, not a place.",
            PlacesWords.petitionStateLine(declinedWords),
        )
        // A chapter's ask names its court (Slice 3).
        val chapterOpen = open.copy(courtKind = "chapter", courtPlaceName = "Crestview")
        assertEquals(
            "Waiting for the chapter of Crestview.",
            PlacesWords.petitionStateLine(chapterOpen),
        )
        val chapterDeclined = chapterOpen.copy(status = "declined", decidedBy = "c01")
        assertEquals(
            "The chapter of Crestview declined this place.",
            PlacesWords.petitionStateLine(chapterDeclined),
        )
    }

    @Test fun proposeAndDecideBodiesCarryTheContract() {
        val propose = PlacesWire.buildProposeBody("Wrights", crestviewId)
        assertEquals("Wrights", propose.getString("name"))
        assertEquals(crestviewId, propose.getString("parent_id"))
        val place = PlacesWire.buildDecideBody(7L, true, "Stand it.")
        assertEquals(7L, place.getLong("id"))
        assertEquals("place", place.getString("decision"))
        assertEquals("Stand it.", place.getString("words"))
        val decline = PlacesWire.buildDecideBody(7L, false, "No.")
        assertEquals("decline", decline.getString("decision"))
    }

    @Test fun petitionSlugFoldsLikeTheCore() {
        assertEquals("wrights", PlacesWords.petitionSlug("Wrights", 1L))
        assertEquals("old-mill-road", PlacesWords.petitionSlug("Old Mill  Road!", 2L))
        assertEquals("place-9", PlacesWords.petitionSlug("!!!", 9L))
    }

    @Test fun fakeProposeListsOpenMineAndNotDecidableUnseated() = runBlocking {
        val fake = FakePlacesRepository()
        val petition = fake.propose("Wrights", crestviewId)
        assertEquals("open", petition.status)
        assertTrue(petition.mine)
        assertFalse(petition.decidable)
        val listed = fake.petitions()
        assertEquals(1, listed.size)
        assertEquals("Wrights", listed[0].name)
        assertEquals("Crestview", listed[0].parentName)
        assertTrue(listed[0].mine)
        assertFalse(listed[0].decidable)
    }

    @Test fun fakeSeatedDecidesAnothersButNeverMyOwn() = runBlocking {
        val fake = FakePlacesRepository()
        val mine = fake.propose("Wrights", crestviewId)
        val theirs = fake.seedPetition("Old Mill", crestviewId, "ada")
        fake.seated = true
        val listed = fake.petitions()
        assertFalse(listed.first { it.id == mine.id }.decidable)
        assertTrue(listed.first { it.id == theirs.id }.decidable)
        try {
            fake.decide(mine.id, true, "")
            fail("a member must not decide their own petition")
        } catch (expected: IOException) {
            assertEquals(PlacesWords.PETITION_OWN_SENTENCE, expected.message)
        }
        val unseated = FakePlacesRepository()
        val other = unseated.seedPetition("Old Mill", crestviewId, "ada")
        try {
            unseated.decide(other.id, true, "")
            fail("an unseated member must not decide")
        } catch (expected: IOException) {
            assertEquals(PlacesWords.PETITION_SEAT_SENTENCE, expected.message)
        }
    }

    @Test fun fakePlaceItPlantsTheChildInTheTreeWalk() = runBlocking {
        val fake = FakePlacesRepository(seated = true)
        val theirs = fake.seedPetition("Wrights", crestviewId, "ada")
        val decided = fake.decide(theirs.id, true, "It stands by the school.")
        assertEquals("placed", decided.status)
        assertEquals("maxwell", decided.decidedBy)
        assertEquals("$crestviewId:local:wrights", decided.placeId)
        val walk = fake.tree(crestviewId)
        val planted = walk.children.firstOrNull { it.door.id == "$crestviewId:local:wrights" }
        assertEquals("Wrights", planted?.door?.name)
        assertEquals("Placed on the tree by maxwell.", PlacesWords.petitionStateLine(decided))
        // Open petitions list before decided ones.
        fake.propose("New Ask", crestviewId)
        assertEquals("open", fake.petitions().first().status)
    }

    @Test fun fakeDeclineStampsTheTablesWords() = runBlocking {
        val fake = FakePlacesRepository(seated = true)
        val theirs = fake.seedPetition("Old Mill", crestviewId, "ada")
        val decided = fake.decide(theirs.id, false, "It is a road, not a place.")
        assertEquals("declined", decided.status)
        assertEquals("It is a road, not a place.", decided.decisionWords)
        assertNull(decided.placeId)
        assertTrue(fake.tree(crestviewId).children.none { it.door.name == "Old Mill" })
    }

    @Test fun fakeDuplicateOpenAndSiblingRefuseWhole() = runBlocking {
        val fake = FakePlacesRepository()
        fake.propose("Wrights", crestviewId)
        try {
            fake.propose("Wrights", crestviewId)
            fail("a duplicate open petition must refuse")
        } catch (expected: IOException) {
            assertEquals(
                "That place is already asked for under Crestview. Its petition stands open before the Table.",
                expected.message,
            )
        }
        try {
            fake.propose("Niceville", "pl:US:FL:Okaloosa")
            fail("a place that already stands must refuse")
        } catch (expected: IOException) {
            assertEquals(
                "That place already stands under Okaloosa County. It is not missing.",
                expected.message,
            )
        }
        try {
            fake.propose("   ", crestviewId)
            fail("an empty name must refuse")
        } catch (expected: IOException) {
            assertEquals(PlacesWords.PETITION_EMPTY_SENTENCE, expected.message)
        }
    }

    @Test fun fakeFamilyProposeRefusesWithTheFamilySentenceWhole() = runBlocking {
        val fake = FakePlacesRepository(family = true)
        try {
            fake.propose("Wrights", crestviewId)
            fail("a family account must be refused at propose")
        } catch (expected: IOException) {
            assertEquals(PlacesWords.FAMILY_SENTENCE, expected.message)
        }
    }

    // ----- Slice 3: chapters and stewards -----

    private val robesoniaId = "pl:US:PA:Berks:5209065"
    private val nicevilleId = "pl:US:FL:Okaloosa:4152758"

    @Test fun chapterParsesFromTheRoomWhole() {
        val room = PlacesWire.parseRoom(JSONObject(
            """{"place":{"id":"$crestview","name":"Crestview","level":5,"retired":false},
              "ancestors":$chain,"state":"lit","light":"chapter","member_count":33,
              "people":{"count":33,"listed":[]},
              "benevolence":"Crestview","dormant":false,"woken_at":1700000000,
              "furniture":{"place_board":{"kind":"place","address":"$crestview","topic_id":"t1"},
                "benevolence":"Crestview",
                "table_chapter":"Its own chapter of the Round Table sits here.",
                "topic_boards":[],"ledger_window":{"entries":2}},
              "chapter":{"place_id":"$crestview","tier":"chapter","member_count":33,
                "court":"its own chapter sits","chapter_stands":true,
                "steward":"c07","steward_since":1700000100,
                "council":[],"seats":["c01","c02","c03"],"pool":["c01","c02","c03","c04"],
                "sortition":null,"duty_holders":[],"welcome_words":"Welcome in.",
                "pins":["post-9"],
                "you":{"declared_here":true,"in_pool":true,"seated":true,"stewardship":false,"duty":false}},
              "ledger_window":{"entries":[
                {"seq":4,"at":1700000200,"kind":"case_opened","case_id":2,"actor":"c05","verdict":null,"appeal_verdict":null,"court":"this place's chapter"},
                {"seq":9,"at":1700000300,"kind":"carried","case_id":3,"actor":"c07","verdict":null,"appeal_verdict":null,"court":"carried to the founding Table"}
              ]},
              "hands_raised":0}"""))
        val chapter = room.chapter
        assertTrue("the chapter rides the room", chapter != null)
        chapter!!
        assertEquals("chapter", chapter.tier)
        assertTrue(chapter.chapterStands)
        assertEquals("c07", chapter.steward)
        assertEquals(listOf("c01", "c02", "c03"), chapter.seats)
        assertEquals(4, chapter.pool.size)
        assertNull(chapter.sortitionBasis)
        assertEquals("Welcome in.", chapter.welcomeWords)
        assertEquals(listOf("post-9"), chapter.pins)
        assertTrue(chapter.you.seated)
        assertEquals(2, room.ledgerWindow.size)
        assertEquals("carried", room.ledgerWindow[1].kind)
        assertEquals("carried to the founding Table", room.ledgerWindow[1].court)
        assertEquals(
            "4 · Case 2 opened · this place's chapter.",
            PlacesWords.ledgerWindowLine(room.ledgerWindow[0]),
        )
        assertEquals(
            "9 · Case 3 carried up · carried to the founding Table.",
            PlacesWords.ledgerWindowLine(room.ledgerWindow[1]),
        )
    }

    @Test fun chapterBodiesCarryTheContract() {
        assertEquals(true, PlacesWire.buildStandBody(true).getBoolean("stand"))
        assertEquals("Words.", PlacesWire.buildWelcomeBody("Words.").getString("words"))
        val pin = PlacesWire.buildPinBody("post-1", true)
        assertEquals("post-1", pin.getString("post_id"))
        assertEquals(true, pin.getBoolean("pinned"))
        val duty = PlacesWire.buildDutyBody("ada", false)
        assertEquals("ada", duty.getString("member"))
        assertEquals(false, duty.getBoolean("seat"))
    }

    @Test fun chapterLinesArePlainWords() {
        val village = PlaceChapter(
            placeId = robesoniaId, tier = "village", memberCount = 12,
            court = "held in trust by the founding Table", chapterStands = false,
            steward = "r01", council = emptyList(), seats = emptyList(),
            pool = listOf("r02"), sortitionBasis = null, sortitionPoolSize = null,
            dutyHolders = emptyList(), welcomeWords = null, pins = emptyList(),
        )
        assertEquals(
            "The founding Table holds this place's cases in trust.",
            PlacesWords.chapterCourtLine(village),
        )
        assertEquals("Steward: r01.", PlacesWords.stewardLine(village))
        assertEquals(
            "1 stand in the pool. The chapter seats three.",
            PlacesWords.seatsLine(village),
        )
        val city = village.copy(
            tier = "city in full", memberCount = 340, chapterStands = true,
            steward = null, council = listOf("m007", "m001", "m002"),
            seats = listOf("m003", "m004", "m005"),
            sortitionBasis = "chapter-lot|place:x|pool:m001", sortitionPoolSize = 9,
            dutyHolders = listOf("m050"),
        )
        assertEquals(
            "Its own chapter of the Round Table sits here.",
            PlacesWords.chapterCourtLine(city),
        )
        assertEquals(
            "The council: m007, m001, m002 — the steward grown into three.",
            PlacesWords.stewardLine(city),
        )
        assertTrue(PlacesWords.seatsLine(city).contains("drawn by lot from the pool of 9"))
        assertEquals("Its Hunt duty-holders: m050.", PlacesWords.dutyLine(city))
    }

    @Test fun petitionParsesItsCourt() {
        val petition = PlacesWire.parsePetition(JSONObject(
            """{"id":7,"name":"Newtown","parent_id":"$crestview","parent_name":"Crestview",
              "by":"c08","proposed_at":1700000000,"status":"open","decided_by":null,
              "decided_at":null,"decision_words":null,"place_id":null,"mine":false,
              "decidable":true,
              "court":{"kind":"chapter","place_id":"$crestview","place_name":"Crestview"}}"""))
        assertEquals("chapter", petition.courtKind)
        assertEquals("Crestview", petition.courtPlaceName)
        assertTrue(petition.decidable)
    }

    @Test fun fakeVillageStewardWelcomesAndPins() = runBlocking {
        val neighbours = (1..8).map { "r0$it" }
        val fake = FakePlacesRepository(
            me = "r09",
            neighbours = mapOf(nicevilleId to neighbours),
        )
        fake.declareHome(nicevilleId)
        // Nine members: the steward may stand.
        val chapter = fake.standAsSteward(nicevilleId, true)
        assertEquals("r09", chapter.steward)
        assertEquals("village", chapter.tier)
        assertFalse(chapter.chapterStands)
        val welcomed = fake.setWelcome(nicevilleId, "Welcome to Niceville.")
        assertEquals("Welcome to Niceville.", welcomed.welcomeWords)
        // A post of the board, pinned by the steward's hand.
        val post = fake.postToBoard(nicevilleId, "The spring cleanup is Saturday.")
        val pinned = fake.pinPost(nicevilleId, post.postId, true)
        assertEquals(listOf(post.postId), pinned.pins)
        val room = fake.room(nicevilleId)
        assertEquals("r09", room.chapter?.steward)
        assertEquals(listOf(post.postId), room.chapter?.pins)
    }

    @Test fun fakeStewardIsRefusedBelowNineAndForStrangers() = runBlocking {
        val fake = FakePlacesRepository(
            me = "maxwell",
            neighbours = mapOf(nicevilleId to (1..7).map { "r0$it" }),
        )
        fake.declareHome(nicevilleId)
        try {
            fake.standAsSteward(nicevilleId, true)
            fail("eight members seat no steward")
        } catch (expected: IOException) {
            assertEquals(PlacesWords.CHAPTER_STEWARD_TIER_SENTENCE, expected.message)
        }
        try {
            fake.volunteer(crestviewId, true)
            fail("a stranger to the place cannot stand for its chapter")
        } catch (expected: IOException) {
            assertEquals(PlacesWords.CHAPTER_POOL_SENTENCE, expected.message)
        }
    }

    @Test fun fakeChapterDecidesPetitionsUnderItself() = runBlocking {
        val neighbours = (1..32).map { "c%02d".format(it) }
        val fake = FakePlacesRepository(
            me = "c33",
            neighbours = mapOf(crestviewId to neighbours),
        )
        fake.declareHome(crestviewId)
        fake.seedPool(crestviewId, listOf("c01", "c02"))
        val chapter = fake.volunteer(crestviewId, true)
        assertTrue(chapter.chapterStands)
        assertEquals(listOf("c01", "c02", "c33"), chapter.seats)
        // An ask under Crestview is the chapter's to decide —
        // and I sit on it, though I hold no founding seat.
        val petition = fake.seedPetition("Newtown", crestviewId, "c08")
        val listed = fake.petitions().first { it.id == petition.id }
        assertEquals("chapter", listed.courtKind)
        assertEquals("Crestview", listed.courtPlaceName)
        assertTrue(listed.decidable)
        val decided = fake.decide(petition.id, true, "")
        assertEquals("placed", decided.status)
        assertEquals("c33", decided.decidedBy)
    }

    @Test fun fakeCityCouncilSeatsDuty() = runBlocking {
        val neighbours = (1..332).map { "city%03d".format(it) }
        val fake = FakePlacesRepository(
            me = "maxwell",
            neighbours = mapOf(crestviewId to neighbours),
        )
        fake.declareHome(crestviewId)
        fake.seedPool(crestviewId, listOf("city001", "city002"))
        val chapter = fake.volunteer(crestviewId, true)
        assertEquals("city in full", chapter.tier)
        assertTrue(chapter.chapterStands)
        assertTrue(chapter.sortitionBasis?.startsWith("chapter-lot|") == true)
        // I stand on the council (the pool's three, no steward
        // standing), and the council seats duty.
        assertTrue("maxwell" in chapter.council)
        val seated = fake.seatDuty(crestviewId, "city050", true)
        assertEquals(listOf("city050"), seated.dutyHolders)
        val lifted = fake.seatDuty(crestviewId, "city050", false)
        assertTrue(lifted.dutyHolders.isEmpty())
    }
}

