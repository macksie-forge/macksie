package com.macksie.app.teddy

import kotlinx.coroutines.runBlocking
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test

/**
 * TEDDY QUEST wire (TEDDY-QUEST.md §8, slice 1): the shelf
 * answer and the specimen answers exactly as the Core
 * speaks them, the portrait standings (none, queued with
 * its time, ready with its path/maker/count, held with the
 * house's words, and a re-making's line), the four request
 * bodies in the Core's wire names,
 * the pinned plain words verbatim, the fake walked end to
 * end (catalog → shelf carries it → portrait queues → edit
 * renames → drop empties), and a refusal carried whole.
 * Lab names only — no real account, no real photo.
 */
class TeddyWireTest {

    private fun specimenJson(
        id: String = "t1",
        owner: String = "ada",
        portraitState: String = "none",
        queuedAt: String = "null",
        catalogedAt: Long = 1796400000,
    ): JSONObject = JSONObject(
        """
        {"id":"$id","owner":"$owner","name":"Button the Bear",
         "story":"Found at the beach house in 2019.",
         "photo_path":"Inbox/2026-11/button.jpg",
         "cataloged_at":$catalogedAt,
         "portrait":{"state":"$portraitState","queued_at":$queuedAt}}
        """.trimIndent(),
    )

    @Test fun specimenParsesWholeWithNoPortrait() {
        val specimen = TeddyWire.parseSpecimen(specimenJson())
        assertEquals("t1", specimen.id)
        assertEquals("ada", specimen.owner)
        assertEquals("Button the Bear", specimen.name)
        assertEquals("Found at the beach house in 2019.", specimen.story)
        assertEquals("Inbox/2026-11/button.jpg", specimen.photoPath)
        assertEquals(1796400000L, specimen.catalogedAt)
        assertEquals("none", specimen.portrait.state)
        assertNull(specimen.portrait.queuedAt)
        assertEquals("No card yet.", TeddyWords.portraitLine(specimen.portrait))
    }

    @Test fun specimenParsesQueuedPortraitWithItsTime() {
        val specimen = TeddyWire.parseSpecimen(
            specimenJson(portraitState = "queued", queuedAt = "1796500000"),
        )
        assertEquals("queued", specimen.portrait.state)
        assertEquals(1796500000L, specimen.portrait.queuedAt)
        assertTrue(specimen.portrait.isQueued)
        assertEquals(
            "Its card is in line. It arrives when the house makes it.",
            TeddyWords.portraitLine(specimen.portrait),
        )
    }

    @Test fun specimenParsesMadePortraitWhole() {
        val specimen = TeddyWire.parseSpecimen(
            JSONObject(
                """
                {"id":"t7","owner":"ada","name":"Button the Bear",
                 "story":"s","photo_path":"Inbox/2026-11/button.jpg",
                 "cataloged_at":1796400000,
                 "portrait":{"state":"ready","queued_at":1796500000,
                   "path":"Portraits/portrait-t7.png","made_at":1796600000,
                   "maker":"the portrait hand","makes":2,
                   "held_reason":"","label":"generated portrait"}}
                """.trimIndent(),
            ),
        )
        val portrait = specimen.portrait
        assertEquals("ready", portrait.state)
        assertTrue(portrait.isReady)
        assertEquals("Portraits/portrait-t7.png", portrait.path)
        assertEquals(1796600000L, portrait.madeAt)
        assertEquals("the portrait hand", portrait.maker)
        assertEquals(2, portrait.makes)
        assertEquals(
            "Its generated portrait stands below, beside its photo.",
            TeddyWords.portraitLine(portrait),
        )
        assertEquals("GENERATED PORTRAIT", TeddyWords.PORTRAIT_LABEL)
    }

    @Test fun specimenParsesHeldPortraitWithTheHousesWords() {
        val specimen = TeddyWire.parseSpecimen(
            JSONObject(
                """
                {"id":"t8","owner":"ada","name":"Button the Bear",
                 "story":"s","photo_path":"Inbox/2026-11/button.jpg",
                 "cataloged_at":1796400000,
                 "portrait":{"state":"held","queued_at":1796500000,
                   "path":null,"made_at":null,"maker":null,"makes":0,
                   "held_reason":"A person may be in this photograph.",
                   "label":"generated portrait"}}
                """.trimIndent(),
            ),
        )
        val portrait = specimen.portrait
        assertTrue(portrait.isHeld)
        assertNull(portrait.path)
        assertEquals(
            "A person may be in this photograph.",
            TeddyWords.portraitLine(portrait),
        )
    }

    @Test fun queuedRemakingKeepsTheStandingPortraitInItsLine() {
        val portrait = Portrait(
            state = "queued",
            queuedAt = 1796500000,
            path = "Portraits/portrait-t7.png",
            madeAt = 1796400000,
            maker = "the portrait hand",
            makes = 1,
        )
        assertEquals(
            "A new card is in line. This one stands until the new one lands.",
            TeddyWords.portraitLine(portrait),
        )
    }

    @Test fun shelfAnswerParsesOwnAndFamilyNewestFirstAsSent() {
        val root = JSONObject()
            .put(
                "specimens",
                org.json.JSONArray(
                    listOf(
                        specimenJson(id = "new", owner = "ada", catalogedAt = 300),
                        specimenJson(id = "old", owner = "bob", catalogedAt = 100),
                    ),
                ),
            )
        val shelf = TeddyWire.parseShelf(root)
        assertEquals(2, shelf.size)
        assertEquals(listOf("new", "old"), shelf.map { it.id })
        assertEquals(listOf("ada", "bob"), shelf.map { it.owner })
    }

    @Test fun specimenAnswerParsesUnderItsKey() {
        val answer = JSONObject().put("specimen", specimenJson(id = "t9"))
        val specimen = TeddyWire.parseSpecimenAnswer(answer)
        assertEquals("t9", specimen.id)
        assertEquals("Button the Bear", specimen.name)
    }

    @Test fun bodiesUseTheCoresWireNamesExactly() {
        val catalog = TeddyWire.buildCatalogBody("Inbox/x.jpg", "Button", "A story.")
        assertEquals("Inbox/x.jpg", catalog.getString("photo_path"))
        assertEquals("Button", catalog.getString("name"))
        assertEquals("A story.", catalog.getString("story"))
        assertEquals(3, catalog.length())

        val edit = TeddyWire.buildEditBody("t1", "Buttons", "")
        assertEquals("t1", edit.getString("id"))
        assertEquals("Buttons", edit.getString("name"))
        assertEquals("", edit.getString("story"))
        assertEquals(3, edit.length())

        val portrait = TeddyWire.buildPortraitBody("t1")
        assertEquals("t1", portrait.getString("id"))
        assertEquals(1, portrait.length())

        val drop = TeddyWire.buildDropBody("t1")
        assertEquals("t1", drop.getString("id"))
        assertEquals(1, drop.length())
    }

    @Test fun pinnedWordsVerbatim() {
        assertEquals(
            "Teddy Quest is your collection of real things. Photograph a thing, give it its name and its story, and it stands on your shelf. Only your family can see your shelf.",
            TeddyWords.HEAD_SENTENCE,
        )
        assertEquals(
            "The catalog of things. Photograph a thing and put it on your shelf.",
            TeddyWords.DOOR_LINE,
        )
        assertEquals("No card yet.", TeddyWords.PORTRAIT_NONE)
        assertEquals(
            "Its card is in line. It arrives when the house makes it.",
            TeddyWords.PORTRAIT_QUEUED,
        )
        assertEquals(
            "Take it down from your shelf? The thing leaves your shelf. Its photo stays in the Photos room.",
            TeddyWords.DROP_CONFIRM,
        )
        assertEquals(
            "Take Button the Bear down from your shelf? The thing leaves your shelf. Its photo stays in the Photos room.",
            TeddyWords.dropConfirmWords("Button the Bear"),
        )
        assertEquals(
            "Your shelf is empty. Photograph a thing you love and put it here.",
            TeddyWords.EMPTY_MINE,
        )
        assertEquals(
            "No one in your family has put a thing on their shelf yet.",
            TeddyWords.EMPTY_FAMILY,
        )
    }

    @Test fun strippingVerdictsSpokenInPlainWords() {
        assertEquals(
            "Its location marks were stripped at the door.",
            TeddyWords.strippedWords("yes"),
        )
        assertEquals(
            "It carried no location marks.",
            TeddyWords.strippedWords("no-metadata"),
        )
        assertEquals(
            "That kind of picture carries no location marks to strip.",
            TeddyWords.strippedWords("not-applicable"),
        )
    }

    @Test fun fakeWalksTheWholeRoad() = runBlocking {
        val fake = FakeTeddyRepository(myName = "ada")
        assertTrue(fake.shelf().specimens.isEmpty())

        // Catalog: the thing stands on my shelf, no card yet.
        val stood = fake.catalog("Inbox/2026-11/button.jpg", "Button the Bear", "Found at the beach house.")
        assertEquals("ada", stood.owner)
        assertEquals("none", stood.portrait.state)
        val shelf = fake.shelf().specimens
        assertEquals(1, shelf.size)
        assertEquals(stood.id, shelf[0].id)

        // Portrait: its card goes in line, with its time.
        val queued = fake.queuePortrait(stood.id)
        assertEquals("queued", queued.portrait.state)
        assertTrue(queued.portrait.queuedAt != null)
        assertEquals("queued", fake.shelf().specimens[0].portrait.state)

        // Edit: it renames, and the story retells.
        val edited = fake.edit(stood.id, "Buttons", "Found at the lake house.")
        assertEquals("Buttons", edited.name)
        assertEquals("Found at the lake house.", edited.story)
        assertEquals("Buttons", fake.shelf().specimens[0].name)

        // Drop: the shelf empties.
        fake.drop(stood.id)
        assertTrue(fake.shelf().specimens.isEmpty())
    }

    @Test fun fakeShelfCarriesTheFamilyBesideMine() = runBlocking {
        val familyThing = Specimen(
            id = "fam1",
            owner = "bob",
            name = "Bob's Rock",
            story = "",
            photoPath = "Inbox/2026-11/rock.jpg",
            catalogedAt = 1795000000L,
            portrait = Portrait(state = "none", queuedAt = null),
        )
        val fake = FakeTeddyRepository(myName = "ada", seed = listOf(familyThing))
        fake.catalog("Inbox/2026-11/button.jpg", "Button the Bear", "")
        val shelf = fake.shelf().specimens
        assertEquals(2, shelf.size)
        // Newest first: mine (just cataloged) ahead of the family's.
        assertEquals("ada", shelf[0].owner)
        assertEquals("bob", shelf[1].owner)
    }

    // ---- Slice 2: the kind-tree ----

    private fun kindJson(
        id: String = "kind:brown-bear-stuffy",
        name: String = "Brown Bear Stuffy",
        parentId: String = "\"kind:bears\"",
        status: String = "confirmed",
    ): JSONObject = JSONObject(
        """
        {"id":"$id","name":"$name","parent_id":$parentId,
         "line":"A brown stuffed bear.","status":"$status",
         "merged_into":null,"proposed_by":null,
         "first_cataloger":"ada","created_at":1795000300,
         "confirmed_by":null,"confirmed_at":null,"specimen_count":3}
        """.trimIndent(),
    )

    @Test fun enrichedSpecimenParsesKindPhotosPlacementAndMergedNames() {
        val json = JSONObject(
            """
            {"id":"t2","owner":"ada","name":"Barnaby",
             "story":"Scarlett's bear.",
             "photo_path":"Inbox/2026-11/barnaby.jpg",
             "cataloged_at":1796400000,
             "portrait":{"state":"none","queued_at":null},
             "kind_id":"kind:brown-bear-stuffy",
             "kind":{"id":"kind:brown-bear-stuffy","name":"Brown Bear Stuffy","status":"proposed"},
             "photos":[{"path":"Inbox/2026-11/barnaby.jpg","added_at":1796400000},
                       {"path":"Inbox/2027-01/barnaby2.jpg","added_at":1830000000}],
             "placement":[{"from_kind_id":"kind:bears","from_name":"Bears",
                            "to_kind_id":"kind:brown-bear-stuffy","to_name":"Brown Bear Stuffy",
                            "by":"ada","at":1796500000}],
             "merged_names":["Old Barnaby"]}
            """.trimIndent(),
        )
        val specimen = TeddyWire.parseSpecimen(json)
        assertEquals("kind:brown-bear-stuffy", specimen.kindId)
        assertEquals("Brown Bear Stuffy", specimen.kindName)
        assertEquals("proposed", specimen.kindStatus)
        assertEquals(2, specimen.photos.size)
        assertEquals("Inbox/2026-11/barnaby.jpg", specimen.photos[0].path)
        assertEquals(1796400000L, specimen.photos[0].addedAt)
        assertEquals(1830000000L, specimen.photos[1].addedAt)
        assertEquals(1, specimen.placement.size)
        assertEquals("Bears", specimen.placement[0].fromName)
        assertEquals("Brown Bear Stuffy", specimen.placement[0].toName)
        assertEquals("ada", specimen.placement[0].by)
        assertEquals(listOf("Old Barnaby"), specimen.mergedNames)
        // The face sentences over the enriched specimen.
        assertEquals("On the shelf of Brown Bear Stuffy", TeddyWords.kindLine(specimen))
        assertEquals(
            "Moved to Brown Bear Stuffy by ada.",
            TeddyWords.placementLine(specimen.placement[0]),
        )
        assertEquals("2 photos · 2026, 2027", TeddyWords.photosLine(specimen.photos))
        assertEquals("Also once called: Old Barnaby", TeddyWords.mergedNamesLine(specimen.mergedNames))
    }

    @Test fun shelfAnswerParsesYouStanding() {
        val root = JSONObject()
            .put("specimens", org.json.JSONArray(listOf(specimenJson())))
            .put("you", JSONObject().put("keeper", true).put("founder", false))
        val answer = TeddyWire.parseShelfAnswer(root)
        assertEquals(1, answer.specimens.size)
        assertTrue(answer.keeper)
        assertTrue(!answer.founder)
        // A slice-1-shaped answer (no "you") reads as neither.
        val plain = TeddyWire.parseShelfAnswer(JSONObject().put("specimens", org.json.JSONArray()))
        assertTrue(!plain.keeper && !plain.founder)
    }

    @Test fun treeAnswerParsesKindsAndKeeper() {
        val root = JSONObject()
            .put("kinds", org.json.JSONArray(listOf(kindJson(), kindJson(id = "kind:made-things", name = "Made Things", parentId = "null"))))
            .put("keeper", true)
        val tree = TeddyWire.parseTreeAnswer(root)
        assertTrue(tree.keeper)
        assertEquals(2, tree.kinds.size)
        assertEquals("kind:bears", tree.kinds[0].parentId)
        assertNull(tree.kinds[1].parentId)
        assertEquals("ada", tree.kinds[0].firstCataloger)
        assertEquals(3, tree.kinds[0].specimenCount)
        assertTrue(tree.kinds[0].isConfirmed)
    }

    @Test fun kindPageAndProposalsParse() {
        val page = TeddyWire.parseKindPage(
            JSONObject()
                .put("kind", kindJson())
                .put("children", org.json.JSONArray(listOf(kindJson(id = "kind:grizzly-stuffy", name = "Grizzly Stuffy"))))
                .put("specimens", org.json.JSONArray(listOf(specimenJson()))),
        )
        assertEquals("Brown Bear Stuffy", page.kind?.name)
        assertEquals(1, page.children.size)
        assertEquals(1, page.specimens.size)

        val proposals = TeddyWire.parseProposals(
            JSONObject().put(
                "proposals",
                org.json.JSONArray(listOf(kindJson(status = "proposed"))),
            ),
        )
        assertEquals(1, proposals.size)
        assertTrue(proposals[0].isProposed)
    }

    @Test fun slice2BodiesUseTheCoresWireNamesExactly() {
        val catalog = TeddyWire.buildCatalogBody(
            "Inbox/x.jpg", "Barnaby", "A story.",
            kindId = "kind:bears", newKind = null,
        )
        assertEquals("kind:bears", catalog.getString("kind_id"))
        assertTrue(!catalog.has("new_kind"))

        val proposing = TeddyWire.buildCatalogBody(
            "Inbox/x.jpg", "Capy", "A story.",
            kindId = null,
            newKind = NewKind("Capybara Stuffy", "kind:stuffed-animals", "A very calm rodent."),
        )
        val newKind = proposing.getJSONObject("new_kind")
        assertEquals("Capybara Stuffy", newKind.getString("name"))
        assertEquals("kind:stuffed-animals", newKind.getString("parent_id"))
        assertEquals("A very calm rodent.", newKind.getString("line"))

        val place = TeddyWire.buildPlaceBody("t1", "kind:bears")
        assertEquals("t1", place.getString("id"))
        assertEquals("kind:bears", place.getString("kind_id"))

        val addPhoto = TeddyWire.buildAddPhotoBody("t1", "Inbox/y.jpg")
        assertEquals("Inbox/y.jpg", addPhoto.getString("photo_path"))

        val merge = TeddyWire.buildMergeBody("t1", "t2")
        assertEquals("t2", merge.getString("into_id"))

        val confirm = TeddyWire.buildConfirmKindBody("kind:x", null, null)
        assertEquals(1, confirm.length())
        val renamed = TeddyWire.buildConfirmKindBody("kind:x", "New Name", "kind:bears")
        assertEquals("New Name", renamed.getString("name"))
        assertEquals("kind:bears", renamed.getString("parent_id"))

        val mergeKinds = TeddyWire.buildMergeKindsBody("kind:a", "kind:b")
        assertEquals("kind:a", mergeKinds.getString("from_id"))
        assertEquals("kind:b", mergeKinds.getString("into_id"))

        val keeper = TeddyWire.buildSetKeeperBody("bob", true)
        assertEquals("bob", keeper.getString("member"))
        assertTrue(keeper.getBoolean("grant"))
    }

    @Test fun slice2PinnedWordsVerbatim() {
        assertEquals("THE TREE OF THINGS", TeddyWords.TREE_SECTION)
        assertEquals("THE KIND QUEUE", TeddyWords.KIND_QUEUE_SECTION)
        assertEquals(
            "Its shelf is new and waits for a keeper to confirm it.",
            TeddyWords.KIND_UNCONFIRMED,
        )
        assertEquals("First cataloged by ada.", TeddyWords.firstCatalogerLine("ada"))
        assertEquals("PUT IT ON A SHELF", TeddyWords.PUT_ON_SHELF)
        assertEquals("ADD A PHOTO OF IT", TeddyWords.ADD_PHOTO)
        assertEquals("MERGE INTO ANOTHER OF MY THINGS", TeddyWords.MERGE_INTO)
        assertEquals("CONFIRM THIS SHELF", TeddyWords.CONFIRM_SHELF)
        assertEquals("Not on a shelf yet", TeddyWords.kindLine(
            Specimen("x", "ada", "N", "", "p.jpg", 0L, Portrait("none", null)),
        ))
    }

    @Test fun fakeSeedTreeHasTheSeedShape() = runBlocking {
        val fake = FakeTeddyRepository(myName = "ada")
        val tree = fake.tree()
        val byId = tree.kinds.associateBy { it.id }
        assertTrue(byId.containsKey("kind:made-things"))
        assertTrue(byId.containsKey("kind:grown-things"))
        assertTrue(byId.containsKey("kind:found-things"))
        assertNull(byId.getValue("kind:made-things").parentId)
        assertEquals("kind:made-things", byId.getValue("kind:stuffed-animals").parentId)
        assertEquals("kind:stuffed-animals", byId.getValue("kind:bears").parentId)
        assertEquals("kind:bears", byId.getValue("kind:brown-bear-stuffy").parentId)
        val page = fake.kind("kind:bears")
        assertEquals(listOf("kind:brown-bear-stuffy"), page.children.map { it.id })
    }

    @Test fun fakeProposeThenKeeperConfirms() = runBlocking {
        val fake = FakeTeddyRepository(myName = "ada", amKeeper = true)
        val stood = fake.catalog(
            "Inbox/2026-11/capy.jpg", "Capy", "A calm friend.",
            newKind = NewKind("Capybara Stuffy", "kind:stuffed-animals", "A very calm rodent."),
        )
        assertEquals("kind:capybara-stuffy", stood.kindId)
        assertEquals("proposed", stood.kindStatus)
        val queue = fake.proposals()
        assertEquals(1, queue.size)
        assertEquals(1, queue[0].specimenCount)
        val confirmed = fake.confirmKind(queue[0].id, null, null)
        assertEquals("confirmed", confirmed.status)
        assertEquals("ada", confirmed.confirmedBy)
        assertTrue(fake.proposals().isEmpty())
        assertEquals("confirmed", fake.shelf().specimens[0].kindStatus)
    }

    @Test fun fakePlaceAddPhotoAndMergeSpecimens() = runBlocking {
        val fake = FakeTeddyRepository(myName = "ada")
        val bear = fake.catalog("Inbox/2026-11/b1.jpg", "Barnaby", "")
        val placed = fake.place(bear.id, "kind:brown-bear-stuffy")
        assertEquals("Brown Bear Stuffy", placed.kindName)
        assertEquals(1, placed.placement.size)
        assertEquals("Brown Bear Stuffy", placed.placement[0].toName)

        val grown = fake.addPhoto(bear.id, "Inbox/2027-01/b2.jpg")
        assertEquals(2, grown.photos.size)

        val other = fake.catalog("Inbox/2026-11/b3.jpg", "Barnaby Two", "")
        val survivor = fake.merge(other.id, bear.id)
        assertEquals(3, survivor.photos.size)
        assertEquals(listOf("Barnaby Two"), survivor.mergedNames)
        assertEquals(1, fake.shelf().specimens.size)
    }

    @Test fun fakeAddPhotoRefusalWordsCarried() = runBlocking {
        val fake = FakeTeddyRepository(myName = "ada")
        val bear = fake.catalog("Inbox/2026-11/b1.jpg", "Barnaby", "")
        try {
            fake.addPhoto(bear.id, " ")
            fail("A blank photo path must refuse.")
        } catch (e: TeddyFailure) {
            assertEquals("That photo does not stand on the pictures shelf.", e.message)
        }
        try {
            fake.proposals()
            fail("The queue is a keeper's road.")
        } catch (e: TeddyFailure) {
            assertEquals("Only a keeper can see the kind queue.", e.message)
        }
    }

    @Test fun fakeMergeKindsMovesSpecimensAndKeeperGrants() = runBlocking {
        val fake = FakeTeddyRepository(
            myName = "ada", amKeeper = true, amFounder = true,
        )
        val stood = fake.catalog(
            "Inbox/2026-11/griz.jpg", "Grizz", "",
            newKind = NewKind("Grizzly Stuffy", "kind:bears", "A grizzly-pattern bear."),
        )
        val survivor = fake.mergeKinds("kind:grizzly-stuffy", "kind:bears")
        assertEquals("kind:bears", survivor.id)
        val moved = fake.shelf().specimens.first { it.id == stood.id }
        assertEquals("kind:bears", moved.kindId)
        assertEquals(1, moved.placement.size)
        assertTrue(fake.tree().kinds.none { it.id == "kind:grizzly-stuffy" })

        assertEquals(listOf("bob"), fake.setKeeper("bob", true))
        assertEquals(emptyList<String>(), fake.setKeeper("bob", false))
    }

    @Test fun refusalIsCarriedWhole() = runBlocking {
        val fake = FakeTeddyRepository(myName = "ada")
        try {
            fake.drop("no-such-thing")
            fail("The drop of a thing that does not stand must refuse.")
        } catch (e: TeddyFailure) {
            assertEquals("No such thing stands on a shelf.", e.message)
        }
        try {
            fake.catalog("Inbox/2026-11/button.jpg", "  ", "")
            fail("A thing with no name must refuse.")
        } catch (e: TeddyFailure) {
            assertEquals("A thing needs its name.", e.message)
        }
    }

    // ---- Slice 3: the public gate (§4) ----

    private fun gatedSpecimenJson(): JSONObject = JSONObject(
        """
        {"id":"t3","owner":"ada","name":"Barnaby","story":"A bear.",
         "photo_path":"Inbox/2026-11/barnaby.jpg","cataloged_at":1796400000,
         "portrait":{"state":"none","queued_at":null},
         "photos":[{"path":"Inbox/2026-11/barnaby.jpg","added_at":1796400000},
                   {"path":"Inbox/2027-01/barnaby-person.jpg","added_at":1830000000}],
         "publications":[
           {"path":"Inbox/2026-11/barnaby.jpg","state":"public",
            "asked_by":"ada","asked_at":1796500000,"case_id":41,
            "decided_by":"dame","decided_at":1796600000,"reason":"",
            "flags":[],"flagged_by":null},
           {"path":"Inbox/2027-01/barnaby-person.jpg","state":"held",
            "asked_by":"ada","asked_at":1796500000,"case_id":"42",
            "decided_by":"knight","decided_at":1796600000,
            "reason":"A person can be seen in this photo. Public photos show only the thing.",
            "flags":["A person may be in this photo."],"flagged_by":null}]}
        """.trimIndent(),
    )

    @Test fun publicationsParseWholeAndGateLinesSpeak() {
        val specimen = TeddyWire.parseSpecimen(gatedSpecimenJson())
        assertEquals(2, specimen.publications.size)
        val cleared = specimen.publicationFor("Inbox/2026-11/barnaby.jpg")!!
        assertTrue(cleared.isPublic)
        assertEquals(41L, cleared.caseId)
        assertEquals("dame", cleared.decidedBy)
        val held = specimen.publicationFor("Inbox/2027-01/barnaby-person.jpg")!!
        assertTrue(held.isHeld)
        // A case id riding as a string reads the same.
        assertEquals(42L, held.caseId)
        assertEquals(listOf("A person may be in this photo."), held.flags)
        assertEquals("public", specimen.gateState("Inbox/2026-11/barnaby.jpg"))
        assertEquals("held", specimen.gateState("Inbox/2027-01/barnaby-person.jpg"))
        // A photo with no record stands private.
        assertEquals("private", specimen.gateState("Inbox/no-record.jpg"))
        assertNull(specimen.publicationFor("Inbox/no-record.jpg"))
        // The cleared set is exactly the public photo.
        assertEquals(
            listOf("Inbox/2026-11/barnaby.jpg"),
            specimen.clearedPhotos().map { it.path },
        )
        assertEquals(
            "PUBLIC — anyone can see this photo on the public shelf.",
            TeddyWords.gateLine(cleared),
        )
        assertEquals(
            "HELD BACK — A person can be seen in this photo. Public photos show only the thing.",
            TeddyWords.gateLine(held),
        )
        assertEquals(
            "PRIVATE — only you and your family can see this photo.",
            TeddyWords.gateLine(null),
        )
        assertEquals("BEFORE THE TABLE", TeddyWords.gateWord("waiting"))
        assertEquals("HELD BACK", TeddyWords.gateWord("held"))
        assertEquals("PRIVATE", TeddyWords.gateWord("anything-else"))
    }

    @Test fun slice3BodiesUseTheCoresWireNamesExactly() {
        val ask = TeddyWire.buildAskBody("t1", "Inbox/x.jpg")
        assertEquals("t1", ask.getString("id"))
        assertEquals("Inbox/x.jpg", ask.getString("photo_path"))
        assertEquals(2, ask.length())

        val narrow = TeddyWire.buildNarrowBody("t1", "Inbox/x.jpg")
        assertEquals("t1", narrow.getString("id"))
        assertEquals("Inbox/x.jpg", narrow.getString("photo_path"))
        assertEquals(2, narrow.length())

        val flag = TeddyWire.buildFlagBody("t1", "Inbox/x.jpg", true)
        assertEquals("t1", flag.getString("id"))
        assertEquals("Inbox/x.jpg", flag.getString("photo_path"))
        assertTrue(flag.getBoolean("child_identifiable"))
        assertEquals(3, flag.length())
        val plainFlag = TeddyWire.buildFlagBody("t1", "Inbox/x.jpg", false)
        assertTrue(!plainFlag.getBoolean("child_identifiable"))
    }

    @Test fun publicShelfParsesAndShelfAnswerNamesTheParentLink() {
        val root = JSONObject()
            .put("specimens", org.json.JSONArray(listOf(gatedSpecimenJson())))
        val public = TeddyWire.parsePublicShelf(root)
        assertEquals(1, public.size)
        assertEquals("Barnaby", public[0].name)

        val answer = TeddyWire.parseShelfAnswer(
            JSONObject()
                .put("specimens", org.json.JSONArray())
                .put(
                    "you",
                    JSONObject()
                        .put("keeper", false)
                        .put("founder", false)
                        .put("parent_of", org.json.JSONArray(listOf("pip"))),
                ),
        )
        assertEquals(listOf("pip"), answer.parentOf)
        assertTrue(answer.parentInfoKnown)
        val childs = Specimen("c1", "pip", "Pip's Bear", "", "p.jpg", 1L, Portrait("none", null))
        val others = Specimen("o1", "bob", "Bob's Rock", "", "r.jpg", 1L, Portrait("none", null))
        assertTrue(answer.canGate(childs, "ada"))
        assertTrue(!answer.canGate(others, "ada"))
        // When the Core names no link, the road is the judge.
        val unnamed = TeddyWire.parseShelfAnswer(JSONObject().put("specimens", org.json.JSONArray()))
        assertTrue(!unnamed.parentInfoKnown)
        assertTrue(unnamed.canGate(others, "ada"))
    }

    @Test fun slice3PinnedWordsVerbatim() {
        assertEquals("THE PUBLIC SHELF", TeddyWords.PUBLIC_SHELF_SECTION)
        assertEquals("ASK FOR THE PUBLIC SHELF", TeddyWords.ASK_PUBLIC)
        assertEquals("NARROW BACK TO PRIVATE", TeddyWords.NARROW_PRIVATE)
        assertEquals("FLAG THIS PHOTO", TeddyWords.FLAG_PHOTO)
        assertEquals("A person can be seen", TeddyWords.FLAG_PERSON)
        assertEquals("A child could be known from this", TeddyWords.FLAG_CHILD)
        assertEquals(
            "The house's first look: A person may be in this photo.",
            TeddyWords.flagsLine(listOf("A person may be in this photo.")),
        )
    }

    @Test fun fakeGateWalkAskTablePublicFlag() = runBlocking {
        val fake = FakeTeddyRepository(myName = "ada")
        val bear = fake.catalog("Inbox/2026-11/barnaby.jpg", "Barnaby", "A bear.")
        // No record: the photo stands private, off the public shelf.
        assertEquals("private", bear.gateState(bear.photoPath))
        assertTrue(fake.publicShelf().isEmpty())

        // Ask: it stands before the Table, with a case.
        val asked = fake.ask(bear.id, bear.photoPath)
        val waiting = asked.publicationFor(bear.photoPath)!!
        assertTrue(waiting.isWaiting)
        assertEquals("ada", waiting.askedBy)
        assertTrue(waiting.caseId != null)
        assertEquals(
            "BEFORE THE TABLE — the Table is looking at this photo. Only an object can go public.",
            TeddyWords.gateLine(waiting),
        )

        // Narrow: private again at once.
        val narrowed = fake.narrow(bear.id, bear.photoPath)
        assertEquals("private", narrowed.gateState(bear.photoPath))

        // Ask again; the Table says YES — it stands public,
        // and the public shelf carries only the cleared photo.
        fake.ask(bear.id, bear.photoPath)
        val cleared = fake.tableDecides(bear.id, bear.photoPath, keep = true)
        assertEquals("public", cleared.gateState(bear.photoPath))
        val shelf = fake.publicShelf()
        assertEquals(1, shelf.size)
        assertEquals(listOf(bear.photoPath), shelf[0].photos.map { it.path })

        // A flag takes it off the public shelf at once, into
        // a fresh Table look: the record stands waiting.
        val flagged = fake.flag(bear.id, bear.photoPath, childIdentifiable = false)
        assertEquals("waiting", flagged.gateState(bear.photoPath))
        assertEquals("ada", flagged.publicationFor(bear.photoPath)?.flaggedBy)
        assertTrue(fake.publicShelf().isEmpty())

        // The Table clears it again; then a flag that says a
        // child could be known rides the Hunt lane and the
        // record stands private.
        fake.tableDecides(bear.id, bear.photoPath, keep = true)
        assertEquals(1, fake.publicShelf().size)
        val hunted = fake.flag(bear.id, bear.photoPath, childIdentifiable = true)
        assertEquals("private", hunted.gateState(bear.photoPath))
        assertTrue(fake.publicShelf().isEmpty())
    }

    @Test fun fakeGateHeldBackCarriesTheSoftReasonAndScreenFlags() = runBlocking {
        val fake = FakeTeddyRepository(myName = "ada")
        val bear = fake.catalog("Inbox/2026-11/bear-person.jpg", "Barnaby", "")
        val asked = fake.ask(bear.id, bear.photoPath)
        // The screen's first look flags a person-shaped path.
        assertEquals(
            listOf("A person may be in this photo."),
            asked.publicationFor(bear.photoPath)?.flags,
        )
        val held = fake.tableDecides(
            bear.id, bear.photoPath, keep = false,
            reason = "A person can be seen in this photo. Public photos show only the thing. Try again with just the thing.",
        )
        val record = held.publicationFor(bear.photoPath)!!
        assertTrue(record.isHeld)
        assertEquals(
            "HELD BACK — A person can be seen in this photo. Public photos show only the thing. Try again with just the thing.",
            TeddyWords.gateLine(record),
        )
        assertTrue(fake.publicShelf().isEmpty())
        // A held photo may be asked for again.
        assertTrue(fake.ask(bear.id, bear.photoPath).publicationFor(bear.photoPath)!!.isWaiting)
    }

    @Test fun fakeGateLinkedParentAndStranger() = runBlocking {
        val childs = Specimen(
            id = "c1", owner = "pip", name = "Pip's Bear", story = "",
            photoPath = "Inbox/2026-11/pip.jpg", catalogedAt = 1795000000L,
            portrait = Portrait("none", null),
            photos = listOf(SpecimenPhoto("Inbox/2026-11/pip.jpg", 1795000000L)),
        )
        val parent = FakeTeddyRepository(myName = "ada", seed = listOf(childs), familyOf = setOf("pip"))
        val asked = parent.ask("c1", "Inbox/2026-11/pip.jpg")
        assertTrue(asked.publicationFor("Inbox/2026-11/pip.jpg")!!.isWaiting)
        assertEquals("private", parent.narrow("c1", "Inbox/2026-11/pip.jpg").gateState("Inbox/2026-11/pip.jpg"))

        val stranger = FakeTeddyRepository(myName = "ada", seed = listOf(childs))
        try {
            stranger.ask("c1", "Inbox/2026-11/pip.jpg")
            fail("A hand that is neither owner nor linked parent must refuse at the gate.")
        } catch (e: TeddyFailure) {
            assertEquals("That thing is not yours to take to the gate.", e.message)
        }
        try {
            stranger.flag("c1", "Inbox/2026-11/pip.jpg", false)
            fail("Only a public photo can be flagged.")
        } catch (e: TeddyFailure) {
            assertEquals("That photo does not stand on the public shelf.", e.message)
        }
    }

    // ---- Slice 4: the game layer (§1, §5) ----

    private fun questJson(
        id: String = "quest:older-than-you",
        text: String = "Find something older than you.",
        offeredBy: String = "null",
        offeredTo: String = "null",
        answered: String = "null",
    ): JSONObject = JSONObject(
        """
        {"id":"$id","text":"$text","offered_by":$offeredBy,
         "offered_to":$offeredTo,"created_at":1795000400,
         "answered":$answered}
        """.trimIndent(),
    )

    @Test fun questsAnswerParsesStandingAndOffered() {
        val answered = """{"specimen_id":"t1","specimen_name":"Button the Bear","at":1796600000}"""
        val root = JSONObject()
            .put(
                "quests",
                org.json.JSONArray(
                    listOf(
                        questJson(),
                        questJson(
                            id = "quest:softest-thing",
                            text = "Find the softest thing in your house.",
                            offeredBy = "\"dame\"",
                            offeredTo = "\"ada\"",
                            answered = answered,
                        ),
                    ),
                ),
            )
            .put(
                "offered",
                org.json.JSONArray(
                    listOf(questJson(id = "quest:mine", text = "Find a shiny stone.", offeredBy = "\"ada\"")),
                ),
            )
        val answer = TeddyWire.parseQuestsAnswer(root)
        assertEquals(2, answer.quests.size)
        val house = answer.quests[0]
        assertNull(house.offeredBy)
        assertNull(house.offeredTo)
        assertNull(house.answered)
        assertEquals("From the house.", TeddyWords.questSourceLine(house, "ada"))
        val forMe = answer.quests[1]
        assertEquals("dame", forMe.offeredBy)
        assertEquals("ada", forMe.offeredTo)
        assertEquals("For you, from dame.", TeddyWords.questSourceLine(forMe, "ada"))
        assertEquals("From dame.", TeddyWords.questSourceLine(forMe, "bob"))
        val done = forMe.answered!!
        assertEquals("t1", done.specimenId)
        assertEquals("Button the Bear", done.specimenName)
        assertEquals(1796600000L, done.at)
        assertEquals(
            "Answered — Button the Bear carries its mark.",
            TeddyWords.questAnsweredLine(done),
        )
        assertEquals(1, answer.offered.size)
        assertEquals("Find a shiny stone.", answer.offered[0].text)
    }

    @Test fun specimenParsesItsQuestMarks() {
        val json = JSONObject(
            """
            {"id":"t4","owner":"ada","name":"Old Coin","story":"",
             "photo_path":"Inbox/2026-11/coin.jpg","cataloged_at":1796400000,
             "portrait":{"state":"none","queued_at":null},
             "quests":[{"id":"quest:older-than-you","text":"Find something older than you.","offered_by":null},
                       {"id":"quest:gift","text":"Find a thing that was a gift.","offered_by":"dame"}]}
            """.trimIndent(),
        )
        val specimen = TeddyWire.parseSpecimen(json)
        assertEquals(2, specimen.quests.size)
        assertNull(specimen.quests[0].offeredBy)
        assertEquals("dame", specimen.quests[1].offeredBy)
        assertEquals(
            "Answers the quest: Find something older than you.",
            TeddyWords.questMarkLine(specimen.quests[0].text),
        )
    }

    @Test fun slice4BodiesUseTheCoresWireNamesExactly() {
        val open = TeddyWire.buildOfferBody("Find a shiny stone.", null)
        assertEquals("Find a shiny stone.", open.getString("text"))
        assertEquals(1, open.length())
        val blankFor = TeddyWire.buildOfferBody("Find a shiny stone.", "  ")
        assertEquals(1, blankFor.length())
        val addressed = TeddyWire.buildOfferBody("Find a shiny stone.", "pip")
        assertEquals("pip", addressed.getString("to"))
        assertEquals(2, addressed.length())

        val answer = TeddyWire.buildAnswerQuestBody("quest:older-than-you", "t1")
        assertEquals("quest:older-than-you", answer.getString("quest_id"))
        assertEquals("t1", answer.getString("specimen_id"))
        assertEquals(2, answer.length())

        val outcome = TeddyWire.parseQuestAnswerOutcome(
            JSONObject()
                .put("specimen", specimenJson(id = "t1"))
                .put("quest", questJson(answered = """{"specimen_id":"t1","specimen_name":"Button the Bear","at":1796600000}""")),
        )
        assertEquals("t1", outcome.specimen.id)
        assertEquals("Button the Bear", outcome.quest?.answered?.specimenName)
    }

    @Test fun shelvesAnswerParsesMineAndFamily() {
        fun shelf(name: String, holes: String): JSONObject = JSONObject(
            """{"kind_id":"kind:x","name":"$name","holes":[$holes]}""",
        )
        val root = JSONObject()
            .put(
                "mine",
                org.json.JSONArray(
                    listOf(
                        shelf(
                            "Stuffed Animals",
                            """{"kind_id":"kind:bears","name":"Bears","lit":true},
                               {"kind_id":"kind:bunnies","name":"Bunnies","lit":false}""",
                        ),
                    ),
                ),
            )
            .put("family", org.json.JSONArray())
        val answer = TeddyWire.parseShelvesAnswer(root)
        assertEquals(1, answer.mine.size)
        assertTrue(answer.family.isEmpty())
        val bears = answer.mine[0]
        assertEquals("Stuffed Animals", bears.name)
        assertEquals(2, bears.holes.size)
        assertTrue(bears.holes[0].lit)
        assertTrue(!bears.holes[1].lit)
        assertEquals(1, bears.litCount)
        assertEquals("1 of 2 shelves lit", TeddyWords.shelfCaption(bears.litCount, bears.holes.size))
        assertEquals("0 of 0 shelves lit", TeddyWords.shelfCaption(0, 0))
    }

    @Test fun kindPagePileReadsNumberNullAndAbsent() {
        fun page(pile: String): JSONObject {
            val root = JSONObject()
                .put("kind", kindJson())
                .put("children", org.json.JSONArray())
                .put("specimens", org.json.JSONArray())
            if (pile != "absent") {
                root.put("pile", if (pile == "null") JSONObject.NULL else pile.toInt())
            }
            return root
        }
        assertEquals(12, TeddyWire.parseKindPage(page("12")).pile)
        assertEquals(0, TeddyWire.parseKindPage(page("0")).pile)
        assertNull(TeddyWire.parseKindPage(page("null")).pile)
        assertNull(TeddyWire.parseKindPage(page("absent")).pile)
        // The pile spoken as marks, in clusters of five.
        assertEquals("●●●●● ●●●●● ●●", TeddyWords.pileMarks(12))
        assertEquals("●●●●●", TeddyWords.pileMarks(5))
        assertEquals("●", TeddyWords.pileMarks(1))
        assertEquals("", TeddyWords.pileMarks(0))
        assertEquals("On the public shelf:", TeddyWords.PILE_HEAD)
    }

    @Test fun slice4PinnedWordsVerbatim() {
        assertEquals("QUESTS", TeddyWords.QUESTS_SECTION)
        assertEquals("OFFER A QUEST", TeddyWords.OFFER_QUEST)
        assertEquals("ANSWER A QUEST", TeddyWords.ANSWER_QUEST)
        assertEquals("THE FAMILY SHELVES", TeddyWords.SHELVES_SECTION)
        assertEquals("MY SHELVES", TeddyWords.MY_SHELVES)
        assertEquals("MY FAMILY'S SHELVES", TeddyWords.FAMILY_SHELVES)
        assertEquals("For pip.", TeddyWords.offeredForLine("pip"))
    }

    @Test fun fakeFoundingQuestsStandVerbatim() = runBlocking {
        val fake = FakeTeddyRepository(myName = "ada")
        val answer = fake.quests()
        assertEquals(
            listOf(
                "Find something older than you.",
                "Find a red thing that rolls.",
                "Find a thing that was a gift.",
                "Find the softest thing in your house.",
            ),
            answer.quests.map { it.text },
        )
        assertTrue(answer.quests.all { it.offeredBy == null && it.offeredTo == null && !it.isAnswered })
        assertTrue(answer.offered.isEmpty())
        assertEquals("From the house.", TeddyWords.questSourceLine(answer.quests[0], "ada"))
    }

    @Test fun fakeOfferAnswerAndDuplicateRefusal() = runBlocking {
        val fake = FakeTeddyRepository(myName = "ada")
        // Offer: it stands in my offered list, and for its
        // named member in theirs — here, offered openly.
        val offered = fake.offerQuest("Find a shiny stone.", null)
        assertEquals("ada", offered.offeredBy)
        assertNull(offered.offeredTo)
        assertEquals(listOf(offered.id), fake.quests().offered.map { it.id })

        val addressed = fake.offerQuest("Find a leaf.", "pip")
        assertEquals("pip", addressed.offeredTo)
        // A quest for someone else does not stand for me.
        assertTrue(fake.quests().quests.none { it.id == addressed.id })

        try {
            fake.offerQuest("   ", null)
            fail("A quest with no words must refuse.")
        } catch (e: TeddyFailure) {
            assertEquals("A quest needs its words.", e.message)
        }

        // Answer: the founding quest takes the specimen's
        // mark, and the specimen carries the quest.
        val coin = fake.catalog("Inbox/2026-11/coin.jpg", "Old Coin", "Older than everyone.")
        val outcome = fake.answerQuest("quest:older-than-you", coin.id)
        assertEquals(coin.id, outcome.specimen.id)
        assertEquals(
            listOf("Find something older than you."),
            outcome.specimen.quests.map { it.text },
        )
        assertEquals(coin.id, outcome.quest?.answered?.specimenId)
        assertEquals(coin.name, outcome.quest?.answered?.specimenName)
        val standing = fake.quests().quests.first { it.id == "quest:older-than-you" }
        assertTrue(standing.isAnswered)
        assertEquals(
            "Answered — Old Coin carries its mark.",
            TeddyWords.questAnsweredLine(standing.answered!!),
        )
        // The shelf's specimen carries the mark too.
        assertEquals(
            listOf("quest:older-than-you"),
            fake.shelf().specimens.first { it.id == coin.id }.quests.map { it.id },
        )

        // A second answer to the same quest refuses whole.
        val stone = fake.catalog("Inbox/2026-11/stone.jpg", "Old Stone", "")
        try {
            fake.answerQuest("quest:older-than-you", stone.id)
            fail("A quest already answered must refuse a second answer.")
        } catch (e: TeddyFailure) {
            assertEquals("You have answered this quest — Old Coin carries its mark.", e.message)
        }
        // Someone else's thing cannot answer for me.
        try {
            fake.answerQuest("quest:red-thing-that-rolls", "no-such-thing")
            fail("A thing that does not stand must refuse.")
        } catch (e: TeddyFailure) {
            assertEquals("No such thing stands on a shelf.", e.message)
        }
        try {
            fake.answerQuest("quest:no-such-quest", coin.id)
            fail("A quest that does not stand must refuse.")
        } catch (e: TeddyFailure) {
            assertEquals("No such quest stands.", e.message)
        }
    }

    @Test fun fakeShelvesLightMineAndFamilyApart() = runBlocking {
        val familyThing = Specimen(
            id = "fam1",
            owner = "bob",
            name = "Bob's Bunny",
            story = "",
            photoPath = "Inbox/2026-11/bunny.jpg",
            catalogedAt = 1795000000L,
            portrait = Portrait(state = "none", queuedAt = null),
            kindId = "kind:bears",
            kindName = "Bears",
            kindStatus = "confirmed",
        )
        val fake = FakeTeddyRepository(myName = "ada", seed = listOf(familyThing))
        fake.catalog(
            "Inbox/2026-11/barnaby.jpg", "Barnaby", "",
            kindId = "kind:brown-bear-stuffy",
        )
        val shelves = fake.shelves()
        fun holeLit(scope: List<com.macksie.app.teddy.TeddyShelf>, shelfName: String, holeName: String): Boolean =
            scope.first { it.name == shelfName }.holes.first { it.name == holeName }.lit
        // My brown bear lights my Bears hole (its kind
        // stands under Bears) and my Stuffed Animals hole
        // on the Made Things shelf; the family's bear
        // lights only the family's side.
        assertTrue(holeLit(shelves.mine, "Stuffed Animals", "Bears"))
        assertTrue(holeLit(shelves.mine, "Made Things", "Stuffed Animals"))
        assertTrue(holeLit(shelves.family, "Stuffed Animals", "Bears"))
        assertTrue(!holeLit(shelves.family, "Bears", "Brown Bear Stuffy"))
        val stuffed = shelves.mine.first { it.name == "Stuffed Animals" }
        assertEquals("1 of 1 shelves lit", TeddyWords.shelfCaption(stuffed.litCount, stuffed.holes.size))
    }

    @Test fun fakePileStandsForAdultsAndIsWithheldFromFamilyAccounts() = runBlocking {
        val fake = FakeTeddyRepository(myName = "ada")
        fake.catalog("Inbox/2026-11/b1.jpg", "Barnaby", "", kindId = "kind:brown-bear-stuffy")
        fake.catalog("Inbox/2026-11/b2.jpg", "Bruno", "", kindId = "kind:brown-bear-stuffy")
        assertEquals(2, fake.kind("kind:brown-bear-stuffy").pile)
        assertEquals(0, fake.kind("kind:bears").pile)

        val kid = FakeTeddyRepository(myName = "pip", familyAccount = true)
        kid.catalog("Inbox/2026-11/b1.jpg", "Pip's Bear", "", kindId = "kind:brown-bear-stuffy")
        assertNull(kid.kind("kind:brown-bear-stuffy").pile)
    }
}
