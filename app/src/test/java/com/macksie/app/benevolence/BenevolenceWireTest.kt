package com.macksie.app.benevolence

import com.macksie.app.familymode.FamilyMode
import kotlinx.coroutines.runBlocking
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The Benevolence wire (BENEVOLENCE.md §7, slice B1): the
 * boards, cards, acts, Book and Standing shapes exactly as
 * the Core speaks them; the composer body in the Core's own
 * wire names; the accept thread id; the close answers,
 * pending and complete; the Day band's two third-key forms;
 * and the honesty pins — Standing is a record of acts, not
 * money and not a rating, and the family version's space 5
 * stays its own transformed face, untouched by this room.
 */
class BenevolenceWireTest {

    private fun cardJson(state: String = "open"): JSONObject = JSONObject(
        """
        {"id":"c1","author":"dame","board":"Crestview","kind":"ask","family":"WHEELS",
         "gift":"talent","title":"Brakes are grinding","words":"Can anyone look?",
         "band":"task","risky":false,"risk_note":null,"state":"$state",
         "accepted_act":null,"created_at":1796000000,"closed_at":null,
         "expires_at":1798851200}
        """.trimIndent(),
    )

    private fun actJson(state: String = "open", band: String = "task"): JSONObject = JSONObject(
        """
        {"id":"a1","card_id":"c1","title":"Brakes are grinding","family":"WHEELS",
         "band":"$band","answerer":"knight","helper":"knight","receiver":"dame",
         "state":"$state","close_pending_by":null,"close_keys":[],
         "witness":null,"third_key_form":null,"talk_thread_id":null,
         "created_at":1796000100,"closed_at":null}
        """.trimIndent(),
    )

    @Test fun boardsAnswerCarriesPlacesAndCounts() {
        val places = BenevolenceWire.parsePlaces(
            JSONObject("""{"places":[{"place":"Crestview","open":2,"cards":5}]}"""),
        )
        assertEquals(1, places.size)
        assertEquals("Crestview", places[0].place)
        assertEquals(2, places[0].open)
        assertEquals(5, places[0].cards)
    }

    @Test fun boardAnswerCarriesThePrintedWordsAndEmergencyLine() {
        val board = BenevolenceWire.parseBoard(
            JSONObject(
                """
                {"place":"Crestview",
                 "words":"Benevolence records and witnesses help between people. It does not employ, insure, certify, or guarantee anyone. Neighbors are neighbors; the kingdom just remembers.",
                 "emergency":"This board is neighbors, not rescue. If someone is in danger, call emergency services first.",
                 "cards":[${cardJson()}]}
                """.trimIndent(),
            ),
        )
        assertEquals("Crestview", board.place)
        assertTrue(board.words.startsWith("Benevolence records and witnesses help"))
        assertTrue(board.words.contains("does not employ, insure, certify, or guarantee anyone"))
        assertEquals(BenevolenceWords.EMERGENCY_WORDS, board.emergency)
        assertEquals(1, board.cards.size)
        assertEquals("WHEELS", board.cards[0].family)
        assertEquals("task", board.cards[0].band)
    }

    @Test fun riskyCardCarriesTheNeverCertifiesNoteWhole() {
        val json = cardJson()
        json.put("risky", true)
        json.put(
            "risk_note",
            "Risky work: this card names work that can hurt someone. Benevolence shows the " +
                "helper's witnessed history and never certifies anyone. A helper may state " +
                "their qualifications on the card — stated is not certified.",
        )
        val card = BenevolenceWire.parseCard(json)
        assertTrue(card.risky)
        assertTrue(card.riskNote!!.contains("never certifies anyone"))
        assertTrue(card.riskNote!!.contains("stated is not certified"))
    }

    @Test fun composerBodyUsesTheCoresWireNamesExactly() {
        val body = BenevolenceWire.buildCreateBody(
            kind = "offer", family = "ROOF & WALLS", gift = "talent",
            title = "I can hang a door", words = "Saturday mornings.", band = "day",
        )
        assertEquals("offer", body.getString("kind"))
        assertEquals("ROOF & WALLS", body.getString("family"))
        assertEquals("talent", body.getString("gift"))
        assertEquals("I can hang a door", body.getString("title"))
        assertEquals("Saturday mornings.", body.getString("words"))
        assertEquals("day", body.getString("band"))
        // The families the picker offers are exactly the
        // heads the Core takes, OTHER included.
        assertEquals(
            listOf(
                "WHEELS", "ROAD", "ROOF & WALLS", "YARD & LAND", "HEAVY THINGS", "TABLE",
                "SHIFTS", "STREET", "WIRE", "KIN", "TEACHING", "OTHER",
            ),
            BenevolenceWords.FAMILIES.map { it.first },
        )
        BenevolenceWords.FAMILIES.forEach { (_, gloss) ->
            assertTrue(gloss.isNotBlank())
        }
    }

    @Test fun acceptAnswerCarriesTheTalkThreadId() {
        val act = actJson()
        act.put("talk_thread_id", "dame:knight")
        val answer = BenevolenceWire.parseAcceptAnswer(
            JSONObject().put("act", act).put("talk_thread_id", "dame:knight").put("thread_opened", true),
        )
        assertEquals("dame:knight", answer.talkThreadId)
        assertTrue(answer.threadOpened)
        assertEquals("knight", BenevolenceWords.talkPartner(answer.talkThreadId, "dame"))
        assertEquals("dame", BenevolenceWords.talkPartner(answer.talkThreadId, "knight"))
        assertNull(BenevolenceWords.talkPartner(null, "dame"))
    }

    @Test fun closeAnswerPendingMintsNothing() {
        val act = actJson(state = "close_pending")
        act.put("close_pending_by", "dame")
        act.put("close_keys", org.json.JSONArray(listOf("dame")))
        val answer = BenevolenceWire.parseCloseAnswer(
            JSONObject().put("act", act).put("minted", org.json.JSONArray()).put("close_pending", true),
        )
        assertTrue(answer.closePending)
        assertTrue(answer.minted.isEmpty())
        assertEquals("dame", answer.act.closePendingBy)
        assertEquals(listOf("dame"), answer.act.closeKeys)
    }

    @Test fun closeBodyCarriesAWitnessOnlyWhenNamed() {
        assertFalse(BenevolenceWire.buildCloseBody(null).has("witness"))
        assertFalse(BenevolenceWire.buildCloseBody("  ").has("witness"))
        assertEquals("maxwell", BenevolenceWire.buildCloseBody(" maxwell ").getString("witness"))
        assertFalse(BenevolenceWire.buildAcceptBody(null).has("act_id"))
        assertEquals("a9", BenevolenceWire.buildAcceptBody("a9").getString("act_id"))
    }

    @Test fun dayThirdKeyFormsAreLabelledInPlainWords() {
        val pair = BenevolenceWire.parseAct(actJson(band = "day").put("third_key_form", "pair"))
        assertEquals(
            "The third key was the two people together — no third person was there.",
            BenevolenceWords.thirdKeyWords(pair),
        )
        val named = BenevolenceWire.parseAct(
            actJson(band = "day").put("third_key_form", "named_witness").put("witness", "maxwell"),
        )
        assertEquals(
            "The third key was a witness who was there: maxwell.",
            BenevolenceWords.thirdKeyWords(named),
        )
        assertEquals("", BenevolenceWords.thirdKeyWords(BenevolenceWire.parseAct(actJson())))
    }

    @Test fun bookAnswerCarriesStandingOnlyOnMyOwnReading() {
        val mine = BenevolenceWire.parseBook(
            JSONObject().put("member", "knight").put("acts", org.json.JSONArray()).put("standing", 12),
        )
        assertEquals(12L, mine.standing)
        val theirs = BenevolenceWire.parseBook(
            JSONObject().put("member", "dame").put("acts", org.json.JSONArray()),
        )
        assertNull(theirs.standing)
    }

    @Test fun standingParserIgnoresMoneyAndRatingShapedFields() {
        // A line carrying money-shaped and rating-shaped
        // fields beside the ledger's own: the parser reads
        // the record of the act and nothing else.
        val line = JSONObject(
            """
            {"id":"s1","act_id":"a1","member":"knight","amount":9,"band":"task",
             "role":"helper","witnesses":["knight","dame"],"source":"benevolence",
             "closed_at":1796000200,"amount_dollars":900,"price":"9 dollars",
             "balance":42,"rating":5,"stars":4,"score":100}
            """.trimIndent(),
        )
        val parsed = BenevolenceWire.parseStandingLine(line)
        assertEquals(9L, parsed.amount)
        assertEquals("helper", parsed.role)
        assertEquals(listOf("knight", "dame"), parsed.witnesses)
        val standing = BenevolenceWire.parseStanding(
            JSONObject()
                .put("member", "knight").put("total", 12)
                .put("lines", org.json.JSONArray(listOf(line)))
                .put("balance_dollars", 1200).put("rating", 5),
        )
        assertEquals(12L, standing.total)
        assertEquals(1, standing.lines.size)
        assertEquals(
            "Standing is a record of acts. It is not money and it is not a rating.",
            BenevolenceWords.STANDING_TRUTH,
        )
    }

    @Test fun stonesLightOnePerPointInRowsOfNine() {
        assertEquals("", BenevolenceWords.stones(0))
        assertEquals("● ● ●", BenevolenceWords.stones(3))
        val twelve = BenevolenceWords.stones(12).split("\n")
        assertEquals(2, twelve.size)
        assertEquals(9, twelve[0].split(" ").size)
        assertEquals(3, twelve[1].split(" ").size)
    }

    @Test fun plainWordsForKindsBandsAndStates() {
        assertEquals("OFFER — I have this to give", BenevolenceWords.kindWords("offer"))
        assertEquals("ASK — I need this help", BenevolenceWords.kindWords("ask"))
        assertEquals("A small job", BenevolenceWords.bandWords("errand"))
        assertEquals("A good piece of work", BenevolenceWords.bandWords("task"))
        assertEquals("A day's work", BenevolenceWords.bandWords("day"))
        assertEquals(
            "Both people close it. One key alone finishes nothing.",
            BenevolenceWords.CLOSE_TRUTH,
        )
        assertEquals(
            "Neighbours helping neighbours. Offers and asks stand on the board. Nothing is sold here.",
            BenevolenceWords.HOME_SENTENCE,
        )
    }

    @Test fun myHandAssemblesFromCardsAndKnownActs() {
        val card = BenevolenceWire.parseCard(
            cardJson(state = "accepted").put("author", "knight").put("accepted_act", "a7"),
        )
        val hand = BenevolenceWords.myHand(listOf(card), emptyList(), "knight")
        assertEquals(1, hand.size)
        assertEquals("a7", hand[0].id)
        assertEquals("knight", hand[0].receiver) // an ASK: the author receives
        // A closed act rests in the Book, not in the hand.
        val closed = BenevolenceWire.parseAct(actJson(state = "closed"))
        assertTrue(BenevolenceWords.myHand(emptyList(), listOf(closed), "knight").isEmpty())
        // A known act wins over the card's bare link.
        val known = BenevolenceWire.parseAct(actJson().put("id", "a7"))
        val merged = BenevolenceWords.myHand(listOf(card), listOf(known), "knight")
        assertEquals(1, merged.size)
        assertEquals("dame", merged[0].receiver)
    }

    @Test fun fakeWalksTheLifecycleToTheFirstKey() = runBlocking {
        val fake = FakeBenevolenceRepository(me = "knight")
        // My own card cannot be answered by me.
        val mine = fake.createCard("offer", "WHEELS", "talent", "Brakes, batteries", "", "task")
        assertEquals("knight", mine.author)
        val ownRefused = runCatching { fake.answer(mine.id) }.exceptionOrNull()
        assertEquals("You cannot answer your own card.", ownRefused?.message)
        // The seeded card from dame: an ASK, so the answerer
        // helps the author — helper and receiver derived.
        val seeded = fake.board("Crestview").cards.first { it.author == "dame" }
        val act = fake.answer(seeded.id)
        assertEquals("knight", act.helper)
        assertEquals("dame", act.receiver)
        // Two keys: mine first mints nothing…
        val first = fake.close(act.id)
        assertTrue(first.closePending)
        assertTrue(first.minted.isEmpty())
        assertEquals(0L, fake.standing("knight").total)
        // …and the same key again finishes nothing. (The
        // fake speaks for one member, so the second key —
        // the other person's — is refused in plain words,
        // the Core's shape. The completed close and its
        // mint are the Core's proven road.)
        val refused = runCatching { fake.close(act.id) }.exceptionOrNull()
        assertTrue(refused != null)
        assertEquals(0L, fake.standing("knight").total)
        assertTrue(fake.book("knight").acts.isEmpty())
        // The boards answer carries the one place + counts.
        val places = fake.boards()
        assertEquals("Crestview", places.single().place)
        assertTrue(places.single().cards >= 2)
    }

    @Test fun mineAnswerCarriesTheCallersOpenActsInTheCoresShape() {
        val mine = BenevolenceWire.parseMine(
            JSONObject(
                """
                {"member":"knight","acts":[
                 {"id":"a1","card_id":"c1","title":"Brakes are grinding","family":"WHEELS",
                  "kind":"ask","band":"task","other":"dame","role":"helper","state":"open",
                  "close_pending_by":null,"third_key_form":null,"witness":null,
                  "created_at":1796000100},
                 {"id":"a2","card_id":"c2","title":"A day moving house","family":"HEAVY THINGS",
                  "kind":"offer","band":"day","other":"dame","role":"receiver",
                  "state":"close_pending","close_pending_by":"dame","third_key_form":null,
                  "witness":"maxwell","created_at":1796000200}
                ]}
                """.trimIndent(),
            ),
        )
        assertEquals("knight", mine.member)
        assertEquals(2, mine.acts.size)
        assertEquals("a1", mine.acts[0].id)
        assertEquals("c1", mine.acts[0].cardId)
        assertEquals("ask", mine.acts[0].kind)
        assertEquals("dame", mine.acts[0].other)
        assertEquals("helper", mine.acts[0].role)
        assertEquals("open", mine.acts[0].state)
        assertNull(mine.acts[0].closePendingBy)
        assertNull(mine.acts[0].witness)
        assertEquals(1796000100L, mine.acts[0].createdAt)
        // The close-pending Day act: who holds the first key
        // and the witness name riding so far both stand.
        assertEquals("close_pending", mine.acts[1].state)
        assertEquals("dame", mine.acts[1].closePendingBy)
        assertEquals("maxwell", mine.acts[1].witness)
        assertEquals("receiver", mine.acts[1].role)
        assertEquals("day", mine.acts[1].band)
    }

    @Test fun myHandReadsAnActItNeverSawAnsweredThisVisit() {
        // THE RESTART CASE: nothing answered this visit, no
        // cards in hand — the mine road alone stands the act
        // in MY HAND, with its id for the close road, its
        // parties rebuilt, and the first key's holder named
        // in the face's plain words.
        val mineAct = BenevolenceWire.parseMineAct(
            JSONObject(
                """
                {"id":"a9","card_id":"c9","title":"Brakes are grinding","family":"WHEELS",
                 "kind":"ask","band":"task","other":"dame","role":"helper",
                 "state":"close_pending","close_pending_by":"dame","third_key_form":null,
                 "witness":null,"created_at":1796000100}
                """.trimIndent(),
            ),
        )
        val hand = BenevolenceWords.myHand(emptyList(), emptyList(), "knight", listOf(mineAct))
        assertEquals(1, hand.size)
        assertEquals("a9", hand[0].id)
        assertEquals("knight", hand[0].helper)
        assertEquals("dame", hand[0].receiver)
        assertEquals("close_pending", hand[0].state)
        assertEquals(
            "dame says this help is done. If it is done, close it too.",
            BenevolenceWords.actStateWords(hand[0], "knight"),
        )
        // As the receiver of an OFFER, the roles turn round.
        val asReceiver = BenevolenceWords.mineActAsAct(
            mineAct.copy(kind = "offer", role = "receiver"),
            "knight",
        )
        assertEquals("dame", asReceiver.helper)
        assertEquals("knight", asReceiver.receiver)
        assertEquals("knight", asReceiver.answerer)
        // A visit-known act lays over the mine reading by id
        // (its Talk thread survives); the mine act not known
        // this visit still stands.
        val known = BenevolenceWire.parseAct(actJson().put("id", "a9").put("talk_thread_id", "dame:knight"))
        val merged = BenevolenceWords.myHand(emptyList(), listOf(known), "knight", listOf(mineAct))
        assertEquals(1, merged.size)
        assertEquals("dame:knight", merged[0].talkThreadId)
    }

    @Test fun fakeMineListsMyOpenActsAndNamesTheFirstKey() = runBlocking {
        val fake = FakeBenevolenceRepository(me = "knight")
        assertTrue(fake.mine().acts.isEmpty())
        val seeded = fake.board("Crestview").cards.first { it.author == "dame" }
        val act = fake.answer(seeded.id)
        val mine = fake.mine()
        assertEquals("knight", mine.member)
        assertEquals(1, mine.acts.size)
        assertEquals(act.id, mine.acts[0].id)
        assertEquals(seeded.id, mine.acts[0].cardId)
        assertEquals("ask", mine.acts[0].kind)
        assertEquals("helper", mine.acts[0].role)
        assertEquals("dame", mine.acts[0].other)
        assertEquals("open", mine.acts[0].state)
        // The first key turns: the act stays in my hand,
        // close-pending, naming me as the key's holder.
        fake.close(act.id)
        val pending = fake.mine()
        assertEquals(1, pending.acts.size)
        assertEquals("close_pending", pending.acts[0].state)
        assertEquals("knight", pending.acts[0].closePendingBy)
        // And MY HAND, read from the fake's mine alone (the
        // restart shape), offers the act whole.
        val hand = BenevolenceWords.myHand(emptyList(), emptyList(), "knight", pending.acts)
        assertEquals(act.id, hand.single().id)
        assertEquals("knight", hand.single().helper)
    }

    @Test fun familyModeSpaceFiveStaysItsOwnFace() {
        // The family version's space 5 is TRANSFORMED — the
        // family-giving face — and this room never replaces
        // it: the map is pinned here so a change to the
        // family face breaks this suite, not a child.
        assertEquals(FamilyMode.State.TRANSFORMED, FamilyMode.state(5))
        assertTrue(5 in FamilyMode.TRANSFORMED)
        assertEquals(
            "A family member cannot use Benevolence. The family version has no Benevolence matching.",
            BenevolenceWords.FAMILY_SENTENCE,
        )
    }

    @Test fun actAnswerCarriesARestedPairMintNoteVerbatim() {
        val words = "This mint rested: knight and dame have already stood together this week."
        val json = actJson(state = "closed")
        json.put("mint_notes", org.json.JSONArray(listOf(
            JSONObject("""{"member":"knight","role":"helper","amount":9,"minted":0,"rest":"pair","words":"$words"}"""),
        )))
        json.put("witness_cluster_closed", false)
        val act = BenevolenceWire.parseAct(json)
        assertEquals(1, act.mintNotes.size)
        val note = act.mintNotes[0]
        assertEquals("knight", note.member)
        assertEquals("helper", note.role)
        assertEquals(9L, note.amount)
        assertEquals(0L, note.minted)
        assertEquals("pair", note.rest)
        assertEquals(words, note.words)
        assertEquals(false, act.witnessClusterClosed)
        // The helper worth showing is exactly the rested note.
        assertEquals(listOf(note), BenevolenceWords.restedMintNotes(act))
    }

    @Test fun fullWeightMintNoteParsesWithNoRest() {
        val json = actJson(state = "closed")
        json.put("mint_notes", org.json.JSONArray(listOf(
            JSONObject("""{"member":"dame","role":"receiver","amount":3,"minted":3,"rest":null,"words":""}"""),
        )))
        json.put("witness_cluster_closed", true)
        val act = BenevolenceWire.parseAct(json)
        assertEquals(1, act.mintNotes.size)
        assertNull(act.mintNotes[0].rest)
        assertEquals("", act.mintNotes[0].words)
        assertEquals(3L, act.mintNotes[0].minted)
        assertEquals(true, act.witnessClusterClosed)
        assertTrue(BenevolenceWords.restedMintNotes(act).isEmpty())
    }

    @Test fun standingAnswerCarriesAStandingSuspensionWhole() {
        val standing = BenevolenceWire.parseStanding(
            JSONObject(
                """
                {"member":"knight","total":12,"lines":[],"mint_suspended":true,
                 "suspension":{"member":"knight","by":"maxwell","reason":"Two closes need a second look.",
                  "at":1796000300,"lifted_by":null,"lifted_at":null,"standing":true}}
                """.trimIndent(),
            ),
        )
        assertTrue(standing.mintSuspended)
        val suspension = standing.suspension!!
        assertEquals("knight", suspension.member)
        assertEquals("maxwell", suspension.by)
        assertEquals("Two closes need a second look.", suspension.reason)
        assertEquals(1796000300L, suspension.at)
        assertNull(suspension.liftedBy)
        assertNull(suspension.liftedAt)
        assertTrue(suspension.standing)
        assertEquals(
            "Your mint is suspended by the Round Table, by maxwell, pending a panel: " +
                "Two closes need a second look.",
            BenevolenceWords.suspensionWords(suspension),
        )
        assertEquals(
            "The Round Table has suspended knight's mint, by maxwell, pending a panel.",
            BenevolenceWords.suspensionWordsFor(suspension),
        )
    }

    @Test fun suspensionsAnswerReadsThePublicRecord() {
        val list = BenevolenceWire.parseSuspensions(
            JSONObject(
                """
                {"suspensions":[
                 {"member":"dame","by":"maxwell","reason":"A panel is called.",
                  "at":1796000400,"lifted_by":"linz","lifted_at":1796000500,"standing":false},
                 {"member":"knight","by":"maxwell","reason":"Two closes need a second look.",
                  "at":1796000300,"lifted_by":null,"lifted_at":null,"standing":true}
                ]}
                """.trimIndent(),
            ),
        )
        assertEquals(2, list.size)
        assertEquals("dame", list[0].member)
        assertEquals("linz", list[0].liftedBy)
        assertEquals(1796000500L, list[0].liftedAt)
        assertFalse(list[0].standing)
        assertTrue(list[1].standing)
        // A single record parses through the same shape.
        val one = BenevolenceWire.parseSuspension(
            JSONObject("""{"member":"dame","by":"maxwell","reason":"A panel is called.","at":1796000400,"lifted_by":null,"lifted_at":null,"standing":true}"""),
        )
        assertEquals("dame", one.member)
        assertTrue(one.standing)
    }

    @Test fun oldAnswersWithoutTheNewFieldsNeverCrash() {
        val act = BenevolenceWire.parseAct(actJson())
        assertTrue(act.mintNotes.isEmpty())
        assertNull(act.witnessClusterClosed)
        val standing = BenevolenceWire.parseStanding(
            JSONObject().put("member", "knight").put("total", 3).put("lines", org.json.JSONArray()),
        )
        assertFalse(standing.mintSuspended)
        assertNull(standing.suspension)
        assertTrue(BenevolenceWire.parseSuspensions(JSONObject()).isEmpty())
        // The fake's fixture standing carries no suspension.
        kotlinx.coroutines.runBlocking {
            assertFalse(FakeBenevolenceRepository(me = "knight").standing("knight").mintSuspended)
        }
    }

    @Test fun boardsAnswerCarriesUnmetNeedsPerPlace() {
        val places = BenevolenceWire.parsePlaces(
            JSONObject("""{"places":[{"place":"Crestview","open":2,"cards":5,"unmet_needs":3},{"place":"DeFuniak","open":1,"cards":1,"unmet_needs":0}]}"""),
        )
        assertEquals(2, places.size)
        assertEquals(3, places[0].unmetNeeds)
        assertEquals(0, places[1].unmetNeeds)
        assertEquals("3 needs went unmet here.", BenevolenceWords.unmetWords(3))
        assertEquals("1 need went unmet here.", BenevolenceWords.unmetWords(1))
    }

    @Test fun boardAnswerCarriesCanonicalPlaceCompostAndUnmet() {
        val composted = cardJson(state = "composted")
        val board = BenevolenceWire.parseBoard(
            JSONObject(
                """
                {"place":"Crestview","words":"w","emergency":"e",
                 "cards":[${cardJson()}],"unmet_needs":1,"composted":[$composted]}
                """.trimIndent(),
            ),
        )
        assertEquals("Crestview", board.place)
        assertEquals(1, board.unmetNeeds)
        assertEquals(1, board.cards.size)
        assertEquals(1, board.composted.size)
        assertEquals("composted", board.composted[0].state)
        assertEquals(
            "Composted. Its time ran out unfilled.",
            BenevolenceWords.cardStateWords(board.composted[0]),
        )
    }

    @Test fun cardExpiresAtParsesAndNullStaysNull() {
        val card = BenevolenceWire.parseCard(cardJson())
        assertEquals(1798851200L, card.expiresAt)
        assertTrue(BenevolenceWords.expiryWords(card).startsWith("This card stands until "))
        val legacy = cardJson()
        legacy.put("expires_at", JSONObject.NULL)
        val old = BenevolenceWire.parseCard(legacy)
        assertNull(old.expiresAt)
        assertEquals("", BenevolenceWords.expiryWords(old))
    }

    @Test fun createBodyCarriesBoardAndExpiresInDays() {
        val body = BenevolenceWire.buildCreateBody(
            kind = "offer", family = "TABLE", gift = "treasure",
            title = "A pot of soup", words = "", band = "errand",
            board = "DeFuniak", expiresInDays = 7,
        )
        assertEquals("DeFuniak", body.getString("board"))
        assertEquals(7, body.getInt("expires_in_days"))
        val plain = BenevolenceWire.buildCreateBody(
            kind = "ask", family = "WHEELS", gift = "time",
            title = "A lift", words = "", band = "errand",
        )
        assertFalse(plain.has("board"))
        assertFalse(plain.has("expires_in_days"))
    }

    private fun patternJson(): JSONObject = JSONObject(
        """
        {"id":"p1","act_id":"a1","author":"knight","title":"Brakes are grinding",
         "family":"WHEELS","band":"task","note":"Jack it up, look first, then order parts.",
         "created_at":1796000900}
        """.trimIndent(),
    )

    @Test fun patternShapesParseOnListAndBookRoads() {
        val list = BenevolenceWire.parsePatterns(
            JSONObject().put("patterns", org.json.JSONArray(listOf(patternJson()))),
        )
        assertEquals(1, list.size)
        assertEquals("knight", list[0].author)
        assertEquals("Brakes are grinding", list[0].title)
        assertEquals("WHEELS", list[0].family)
        assertEquals("task", list[0].band)
        assertTrue(list[0].note.contains("look first"))
        val book = BenevolenceWire.parseBook(
            JSONObject().put("member", "knight").put("acts", org.json.JSONArray())
                .put("patterns", org.json.JSONArray(listOf(patternJson()))),
        )
        assertEquals(1, book.patterns.size)
        assertEquals("a1", book.patterns[0].actId)
        assertEquals(
            "Jack it up, look first, then order parts.",
            BenevolenceWire.buildPatternBody("Jack it up, look first, then order parts.").getString("note"),
        )
        assertEquals(
            "How neighbours did it, written by the ones who did it — so the next town does not start from zero.",
            BenevolenceWords.PATTERNS_SENTENCE,
        )
    }

    @Test fun fakeRefusesAnAskToAnUnbornBoardWhole() = runBlocking {
        val fake = FakeBenevolenceRepository(me = "knight")
        val refused = runCatching {
            fake.createCard("ask", "WHEELS", "talent", "Fix my brakes", "", "task", board = "DeFuniak", expiresInDays = 33)
        }.exceptionOrNull()
        assertEquals(
            "A board is born giving, not begging: DeFuniak has no board yet, and a board opens with its first offer. Post an offer and the board stands.",
            refused?.message,
        )
        // Nothing was written: the place does not stand.
        assertEquals(listOf("Crestview"), fake.boards().map { it.place })
        // An offer births it, carrying board + days.
        val born = fake.createCard("offer", "TABLE", "treasure", "A pot of soup", "", "errand", board = "DeFuniak", expiresInDays = 7)
        assertEquals("DeFuniak", born.board)
        assertEquals(born.createdAt + 7L * 86_400L, born.expiresAt)
        assertEquals(listOf("Crestview", "DeFuniak"), fake.boards().map { it.place })
        // The days law, whole.
        val badDays = runCatching {
            fake.createCard("offer", "TABLE", "treasure", "Soup", "", "errand", expiresInDays = 0)
        }.exceptionOrNull()
        assertEquals("A card stands for 1 to 365 days.", badDays?.message)
    }

    @Test fun fakeBoardCarriesCompostAndUnmetCount() = runBlocking {
        val fake = FakeBenevolenceRepository(me = "knight")
        val board = fake.board("crestview")
        assertEquals("Crestview", board.place)
        assertEquals(1, board.unmetNeeds)
        assertEquals(1, board.composted.size)
        assertEquals("composted", board.composted[0].state)
        assertTrue(board.cards.none { it.state == "composted" })
        assertEquals(1, fake.boards().single().unmetNeeds)
        // A composted card refuses an answer, whole.
        val refused = runCatching { fake.answer(board.composted[0].id) }.exceptionOrNull()
        assertEquals(
            "This card has composted — its time ran out unfilled. It can be posted again, narrower.",
            refused?.message,
        )
    }

    @Test fun fakePatternRefusesAnOpenActWhole() = runBlocking {
        val fake = FakeBenevolenceRepository(me = "knight")
        val seeded = fake.board("Crestview").cards.first { it.author == "dame" }
        val act = fake.answer(seeded.id)
        val refused = runCatching { fake.markPattern(act.id, "Too soon.") }.exceptionOrNull()
        assertEquals(
            "A pattern is marked on a finished act — this one has not closed.",
            refused?.message,
        )
        assertTrue(fake.patterns().isEmpty())
        assertTrue(fake.book("knight").patterns.isEmpty())
    }

    @Test fun giftsAnswerParsesRestingAndLit() {
        val litCard = cardJson(state = "open")
        val root = JSONObject(
            """
            {"member":"knight","gifts":[
             {"gift":"time","label":"TIME","answer":"Saturday mornings, a truck, a strong back.","state":"rested","card":null,"lit_at":null},
             {"gift":"talent","label":"TALENT","answer":"Brakes, batteries, alternators.","state":"lit","card":$litCard,"lit_at":1796000600},
             {"gift":"treasure","label":"TREASURE","answer":null,"state":"rested","card":null,"lit_at":null}
            ]}
            """.trimIndent(),
        )
        val gifts = BenevolenceWire.parseGifts(root)
        assertEquals(3, gifts.size)
        assertEquals("time", gifts[0].gift)
        assertEquals("TIME", gifts[0].label)
        assertEquals("Saturday mornings, a truck, a strong back.", gifts[0].answer)
        assertEquals("rested", gifts[0].state)
        assertNull(gifts[0].card)
        assertNull(gifts[0].litAt)
        assertEquals("talent", gifts[1].gift)
        assertEquals("TALENT", gifts[1].label)
        assertEquals("lit", gifts[1].state)
        assertEquals("c1", gifts[1].card!!.id)
        assertEquals(1796000600L, gifts[1].litAt)
        assertEquals("treasure", gifts[2].gift)
        assertNull(gifts[2].answer)
        assertEquals("rested", gifts[2].state)
        // One entry parses through the same shape.
        val one = BenevolenceWire.parseGift(gifts.let { root.getJSONArray("gifts").getJSONObject(1) })
        assertEquals("lit", one.state)
        assertEquals("c1", one.card!!.id)
    }

    @Test fun lightBodyCarriesBoardAndBand() {
        val body = BenevolenceWire.buildLightBody("Niceville", "task")
        assertEquals("Niceville", body.getString("board"))
        assertEquals("task", body.getString("band"))
        val noBoard = BenevolenceWire.buildLightBody(null, "errand")
        assertFalse(noBoard.has("board"))
        assertEquals("errand", noBoard.getString("band"))
    }

    @Test fun thirdKeyWordsSpeakForATaskAct() {
        val act = BenevolenceWire.parseAct(
            actJson(band = "task").put("third_key_form", "named_witness").put("witness", "sage"),
        )
        assertEquals(
            "The third key was a witness who was there: sage.",
            BenevolenceWords.thirdKeyWords(act),
        )
    }

    private fun hearthJson(state: String = "unproven"): JSONObject = JSONObject(
        """
        {"id":"h1","place":"Crestview","name":"Crestview Food Pantry",
         "neighborhood":"Downtown","about":"Food for neighbours, no questions asked.",
         "steward":"dame","state":"$state","raised_at":1796000000,
         "proven_by":null,"proven_at":null,"fallen_by":null,"fallen_at":null,
         "fallen_reason":null}
        """.trimIndent(),
    )

    @Test fun hearthParsesInAllThreeStates() {
        val unproven = BenevolenceWire.parseHearth(hearthJson())
        assertEquals("h1", unproven.id)
        assertEquals("Crestview", unproven.place)
        assertEquals("Crestview Food Pantry", unproven.name)
        assertEquals("Downtown", unproven.neighborhood)
        assertEquals("Food for neighbours, no questions asked.", unproven.about)
        assertEquals("dame", unproven.steward)
        assertEquals("unproven", unproven.state)
        assertEquals(1796000000L, unproven.raisedAt)
        assertNull(unproven.provenBy)
        assertNull(unproven.provenAt)
        assertNull(unproven.fallenBy)
        assertNull(unproven.fallenAt)
        assertNull(unproven.fallenReason)
        assertEquals(
            "UNPROVEN. No member has witnessed a visit to this hearth yet.",
            BenevolenceWords.hearthStateWords(unproven),
        )
        val provenJson = hearthJson(state = "proven")
        provenJson.put("proven_by", "knight")
        provenJson.put("proven_at", 1796001000)
        val proven = BenevolenceWire.parseHearth(provenJson)
        assertEquals("proven", proven.state)
        assertEquals("knight", proven.provenBy)
        assertEquals(1796001000L, proven.provenAt)
        assertEquals(
            "PROVEN. knight witnessed a visit to this hearth.",
            BenevolenceWords.hearthStateWords(proven),
        )
        val fallenJson = hearthJson(state = "fallen")
        fallenJson.put("proven_by", "knight")
        fallenJson.put("proven_at", 1796001000)
        fallenJson.put("fallen_by", "maxwell")
        fallenJson.put("fallen_at", 1796002000)
        fallenJson.put("fallen_reason", "The pantry closed its doors in October.")
        val fallen = BenevolenceWire.parseHearth(fallenJson)
        assertEquals("fallen", fallen.state)
        assertEquals("maxwell", fallen.fallenBy)
        assertEquals(1796002000L, fallen.fallenAt)
        assertEquals("The pantry closed its doors in October.", fallen.fallenReason)
        assertEquals(
            "FALLEN. The pantry closed its doors in October.",
            BenevolenceWords.hearthStateWords(fallen),
        )
    }

    @Test fun hearthsAnswerKeepsTheCoresOrderStandingThenFallen() {
        val list = BenevolenceWire.parseHearths(
            JSONObject().put(
                "hearths",
                org.json.JSONArray(
                    listOf(
                        hearthJson(),
                        hearthJson(state = "proven").put("id", "h2"),
                        hearthJson(state = "fallen").put("id", "h3"),
                    ),
                ),
            ),
        )
        assertEquals(listOf("h1", "h2", "h3"), list.map { it.id })
        assertEquals(listOf("unproven", "proven", "fallen"), list.map { it.state })
        assertTrue(BenevolenceWire.parseHearths(JSONObject()).isEmpty())
    }

    @Test fun cardActAndPatternCarryTheirHearthAndNullStaysNull() {
        val card = BenevolenceWire.parseCard(
            cardJson().put("hearth", JSONObject("""{"id":"h1","name":"Crestview Food Pantry","state":"unproven"}""")),
        )
        assertEquals("h1", card.hearth!!.id)
        assertEquals("Crestview Food Pantry", card.hearth!!.name)
        assertEquals("unproven", card.hearth!!.state)
        // Acts and patterns name the hearth by id and name
        // alone — no state rides.
        val act = BenevolenceWire.parseAct(
            actJson().put("hearth", JSONObject("""{"id":"h1","name":"Crestview Food Pantry"}""")),
        )
        assertEquals("h1", act.hearth!!.id)
        assertEquals("Crestview Food Pantry", act.hearth!!.name)
        assertNull(act.hearth!!.state)
        val pattern = BenevolenceWire.parsePattern(
            patternJson().put("hearth", JSONObject("""{"id":"h1","name":"Crestview Food Pantry"}""")),
        )
        assertEquals("h1", pattern.hearth!!.id)
        assertEquals("Crestview Food Pantry", pattern.hearth!!.name)
        // The old shapes, with no hearth named, parse null.
        assertNull(BenevolenceWire.parseCard(cardJson()).hearth)
        assertNull(BenevolenceWire.parseAct(actJson()).hearth)
        assertNull(BenevolenceWire.parsePattern(patternJson()).hearth)
    }

    @Test fun hearthBodiesUseTheCoresWireNamesExactly() {
        val raise = BenevolenceWire.buildHearthBody(
            "Crestview", "Crestview Food Pantry", "Downtown", "Food for neighbours.",
        )
        assertEquals("Crestview", raise.getString("place"))
        assertEquals("Crestview Food Pantry", raise.getString("name"))
        assertEquals("Downtown", raise.getString("neighborhood"))
        assertEquals("Food for neighbours.", raise.getString("about"))
        val noPlace = BenevolenceWire.buildHearthBody(null, "The Pantry", "Downtown", "Food.")
        assertFalse(noPlace.has("place"))
        assertEquals(
            "The doors closed.",
            BenevolenceWire.buildFallBody("The doors closed.").getString("reason"),
        )
        // The composer body carries a hearth only when one
        // is chosen.
        val forHearth = BenevolenceWire.buildCreateBody(
            kind = "offer", family = "SHIFTS", gift = "time",
            title = "Saturday pantry shift", words = "", band = "task",
            board = "Crestview", hearthId = "h1",
        )
        assertEquals("h1", forHearth.getString("hearth"))
        val forMyself = BenevolenceWire.buildCreateBody(
            kind = "offer", family = "SHIFTS", gift = "time",
            title = "Saturday pantry shift", words = "", band = "task",
        )
        assertFalse(forMyself.has("hearth"))
        assertEquals(
            "A hearth is how an organisation stands on a place board: a named presence, kept by one member. A hearth holds no score.",
            BenevolenceWords.HEARTHS_SENTENCE,
        )
    }

    @Test fun fakeHearthsRaiseWitnessAndProve() = runBlocking {
        val fake = FakeBenevolenceRepository(me = "knight")
        val seeded = fake.hearths()
        assertEquals(2, seeded.size)
        val pantry = seeded.first { it.id == "fake-hearth-pantry" }
        assertEquals("dame", pantry.steward)
        assertEquals("unproven", pantry.state)
        val garage = seeded.first { it.id == "fake-hearth-garage" }
        assertEquals("knight", garage.steward)
        assertEquals("proven", garage.state)
        assertEquals("dame", garage.provenBy)
        // The place filter reads one board's hearths.
        assertEquals(2, fake.hearths("crestview").size)
        assertTrue(fake.hearths("DeFuniak").isEmpty())
        // My visit proves the pantry: I am neither its
        // steward nor dame's inviter.
        val proven = fake.witnessHearth(pantry.id)
        assertEquals("proven", proven.state)
        assertEquals("knight", proven.provenBy)
        assertTrue(proven.provenAt != null)
        // A proven hearth refuses a second witness, whole.
        val again = runCatching { fake.witnessHearth(pantry.id) }.exceptionOrNull()
        assertEquals("This hearth already stands proven.", again?.message)
        // My own hearth refuses my own witness, whole.
        val mine = fake.raiseHearth(null, "The Tool Library", "Old Town", "Tools, lent with care.")
        assertEquals("knight", mine.steward)
        assertEquals("unproven", mine.state)
        assertEquals("Crestview", mine.place)
        val own = runCatching { fake.witnessHearth(mine.id) }.exceptionOrNull()
        assertEquals(
            "A hearth is proven by another member's visit — its own steward cannot prove it.",
            own?.message,
        )
        // No such hearth, whole.
        val missing = runCatching { fake.witnessHearth("nope") }.exceptionOrNull()
        assertEquals("No such hearth.", missing?.message)
    }

    @Test fun fakeWitnessRefusesTheStewardsInviterWhole() = runBlocking {
        // I invited dame: my visit cannot prove her hearth.
        val fake = FakeBenevolenceRepository(
            me = "knight",
            inviters = mapOf("dame" to "knight", "knight" to "maxwell"),
        )
        val pantry = fake.hearths().first { it.id == "fake-hearth-pantry" }
        val refused = runCatching { fake.witnessHearth(pantry.id) }.exceptionOrNull()
        assertEquals(
            "The visit that proves a hearth comes from a member who is neither its steward nor the steward's inviter.",
            refused?.message,
        )
        assertEquals("unproven", fake.hearths().first { it.id == pantry.id }.state)
    }

    @Test fun fakeFallIsSeatGatedAndStopsTheCards() = runBlocking {
        // Unseated, the fall refuses in the Core's words.
        val unseated = FakeBenevolenceRepository(me = "knight")
        val pantry = unseated.hearths().first { it.id == "fake-hearth-pantry" }
        val seatRefused = runCatching {
            unseated.fallHearth(pantry.id, "The doors closed.")
        }.exceptionOrNull()
        assertEquals(
            "Only a seated member of the Round Table can mark a hearth fallen.",
            seatRefused?.message,
        )
        assertEquals("unproven", unseated.hearths().first { it.id == pantry.id }.state)
        // Seated: a fall with no reason refuses, whole…
        val seated = FakeBenevolenceRepository(me = "knight", roundTable = setOf("knight"))
        val noReason = runCatching { seated.fallHearth(pantry.id, "  ") }.exceptionOrNull()
        assertEquals("A hearth falls for a stated reason.", noReason?.message)
        // …and a fallen hearth's standing cards stop with it.
        val dameFake = FakeBenevolenceRepository(me = "dame", roundTable = setOf("dame"))
        val raised = dameFake.raiseHearth(null, "The Soup Kitchen", "Downtown", "A hot meal at noon.")
        val card = dameFake.createCard(
            "offer", "SHIFTS", "time", "Saturday kitchen shift", "", "task",
            hearthId = raised.id,
        )
        assertEquals("open", card.state)
        val fallen = dameFake.fallHearth(raised.id, "The kitchen closed its doors.")
        assertEquals("fallen", fallen.state)
        assertEquals("dame", fallen.fallenBy)
        assertEquals("The kitchen closed its doors.", fallen.fallenReason)
        val board = dameFake.board("Crestview")
        assertEquals("withdrawn", board.cards.first { it.id == card.id }.state)
        assertEquals("fallen", board.cards.first { it.id == card.id }.hearth!!.state)
        // Fallen reads last, and refuses what is asked of it.
        assertEquals("fallen", dameFake.hearths().last().state)
        val twice = runCatching {
            dameFake.fallHearth(raised.id, "Again.")
        }.exceptionOrNull()
        assertEquals("This hearth has already fallen.", twice?.message)
        val proveFallen = runCatching {
            dameFake.witnessHearth(raised.id)
        }.exceptionOrNull()
        assertEquals("This hearth has fallen; it cannot be proven now.", proveFallen?.message)
        val postFallen = runCatching {
            dameFake.createCard(
                "offer", "SHIFTS", "time", "One more shift", "", "task",
                hearthId = raised.id,
            )
        }.exceptionOrNull()
        assertEquals("This hearth has fallen. Its cards have stopped.", postFallen?.message)
        val missing = runCatching { dameFake.fallHearth("nope", "Gone.") }.exceptionOrNull()
        assertEquals("No such hearth.", missing?.message)
    }

    @Test fun fakeHearthCardsStandForTheStewardAlone() = runBlocking {
        val fake = FakeBenevolenceRepository(me = "knight")
        // The garage is mine and proven: its card wears the
        // hearth's name and state, on the hearth's board.
        val card = fake.createCard(
            "offer", "WHEELS", "talent", "Saturday brake checks", "", "task",
            hearthId = "fake-hearth-garage",
        )
        assertEquals("Crestview", card.board)
        assertEquals("fake-hearth-garage", card.hearth!!.id)
        assertEquals("The Fix-It Garage", card.hearth!!.name)
        assertEquals("proven", card.hearth!!.state)
        // An unproven hearth's card says so in its ref.
        val raised = fake.raiseHearth(null, "The Tool Library", "Old Town", "Tools, lent with care.")
        val unprovenCard = fake.createCard(
            "offer", "OTHER", "treasure", "A ladder, lent", "", "errand",
            hearthId = raised.id,
        )
        assertEquals("unproven", unprovenCard.hearth!!.state)
        assertEquals("The Tool Library", unprovenCard.hearth!!.name)
        // Another member's hearth refuses my posting, whole.
        val notMine = runCatching {
            fake.createCard(
                "offer", "SHIFTS", "time", "A pantry shift", "", "task",
                hearthId = "fake-hearth-pantry",
            )
        }.exceptionOrNull()
        assertEquals("Only the hearth's steward posts for the hearth.", notMine?.message)
        // A hearth's cards stand on its own board, whole.
        val wrongBoard = runCatching {
            fake.createCard(
                "offer", "WHEELS", "talent", "Brake checks", "", "task",
                board = "DeFuniak", hearthId = "fake-hearth-garage",
            )
        }.exceptionOrNull()
        assertEquals("A hearth's cards stand on its own place board.", wrongBoard?.message)
        // No such hearth, whole.
        val missing = runCatching {
            fake.createCard(
                "offer", "WHEELS", "talent", "Brake checks", "", "task",
                hearthId = "nope",
            )
        }.exceptionOrNull()
        assertEquals("No such hearth.", missing?.message)
    }

    @Test fun fakeFamilyRefusesTheHearthRoadsWhole() = runBlocking {
        val fake = FakeBenevolenceRepository(me = "knight", family = true)
        val listed = runCatching { fake.hearths() }.exceptionOrNull()
        assertEquals(BenevolenceWords.FAMILY_SENTENCE, listed?.message)
        val raised = runCatching {
            fake.raiseHearth(null, "The Pantry", "Downtown", "Food.")
        }.exceptionOrNull()
        assertEquals(BenevolenceWords.FAMILY_SENTENCE, raised?.message)
        val witnessed = runCatching { fake.witnessHearth("fake-hearth-pantry") }.exceptionOrNull()
        assertEquals(BenevolenceWords.FAMILY_SENTENCE, witnessed?.message)
        val fallen = runCatching {
            fake.fallHearth("fake-hearth-pantry", "Gone.")
        }.exceptionOrNull()
        assertEquals(BenevolenceWords.FAMILY_SENTENCE, fallen?.message)
    }

    @Test fun fakeGiftsLightRestAndRefuse() = runBlocking {
        val fake = FakeBenevolenceRepository(me = "knight")
        val gifts = fake.gifts()
        assertEquals(3, gifts.size)
        assertEquals(listOf("time", "talent", "treasure"), gifts.map { it.gift })
        assertEquals(listOf("TIME", "TALENT", "TREASURE"), gifts.map { it.label })
        assertEquals("Saturday mornings, a truck, a strong back.", gifts[0].answer)
        assertEquals("Brakes, batteries, alternators. I can look before a shop does.", gifts[1].answer)
        assertEquals("A ladder and a mower, lent with the hands attached.", gifts[2].answer)
        assertTrue(gifts.all { it.state == "rested" && it.card == null && it.litAt == null })
        val lit = fake.lightGift("talent", null, "task")
        assertEquals("lit", lit.state)
        assertEquals("talent", lit.gift)
        val board = fake.board("Crestview")
        val standing = board.cards.first { it.gift == "talent" && it.author == "knight" }
        assertEquals("OTHER", standing.family)
        assertEquals("talent", standing.gift)
        assertNull(standing.expiresAt)
        assertEquals("open", standing.state)
        assertEquals(standing.id, lit.card!!.id)
        val already = runCatching { fake.lightGift("talent", null, "task") }.exceptionOrNull()
        assertEquals("This gift already stands turned outward on the board.", already?.message)
        val rested = fake.restGift("talent")
        assertEquals("rested", rested.state)
        assertNull(rested.card)
        val after = fake.board("Crestview")
        assertEquals("withdrawn", after.cards.first { it.id == standing.id }.state)
        val notLit = runCatching { fake.restGift("talent") }.exceptionOrNull()
        assertEquals("This gift is not turned outward. It is resting.", notLit?.message)
    }
}

