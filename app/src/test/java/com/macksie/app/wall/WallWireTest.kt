package com.macksie.app.wall

import com.macksie.app.familymode.FamilyMode
import kotlinx.coroutines.runBlocking
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * THE WALL wire (Kit Wall W1): the shelf, the kits with all
 * three binding kinds, the label whole, the installed set,
 * the act bodies, and the Kart board — exactly as the Core
 * speaks them; the fake walked end to end (shelf order,
 * remove → the set loses the kit → take back restores); the
 * head and foot sentences pinned verbatim; and the family
 * pin: space 17 still ABSENT, so no kid ever reaches the
 * Wall.
 */
class WallWireTest {

    private fun kitJson(
        id: String = "road",
        binding: String = """{"kind":"space","space":28}""",
        publishedAt: Long = 1796300000,
        price: String = "Free. Kingdom kits are never sold.",
    ): JSONObject = JSONObject(
        """
        {"id":"$id","name":"The Road","one_word":"Road","sigil":"➤",
         "version":"1.2","maker":"kingdom","tier":"kingdom",
         "tier_words":"A kingdom kit. The kingdom itself made it and keeps it.",
         "open":true,"price":${JSONObject.quote(price)},
         "binding":$binding,
         "label":{"does":["Shows the way.","Works offline."],
           "permissions":[{"name":"Where you are","for":"To show the way from here."}],
           "talks":"No one. The road never phones a cloud.",
           "keeps":"The region packs on this phone.",
           "updates":"With the kingdom's own updates.",
           "uninstall":"Take it off and the Road rests."},
         "published_at":$publishedAt,"fingerprint":"ab12cd"}
        """.trimIndent(),
    )

    @Test fun kitParsesWholeWithSpaceBinding() {
        val kit = WallWire.parseKit(kitJson())
        assertEquals("road", kit.id)
        assertEquals("The Road", kit.name)
        assertEquals("Road", kit.oneWord)
        assertEquals("➤", kit.sigil)
        assertEquals("1.2", kit.version)
        assertEquals("kingdom", kit.maker)
        assertEquals("kingdom", kit.tier)
        assertEquals(
            "A kingdom kit. The kingdom itself made it and keeps it.",
            kit.tierWords,
        )
        assertTrue(kit.open)
        assertEquals("Free. Kingdom kits are never sold.", kit.price)
        assertEquals(KitBinding.Space(28), kit.binding)
        assertEquals(1796300000L, kit.publishedAt)
        assertEquals("ab12cd", kit.fingerprint)
        // The label, whole.
        assertEquals(listOf("Shows the way.", "Works offline."), kit.label.does)
        assertEquals(1, kit.label.permissions.size)
        assertEquals("Where you are", kit.label.permissions[0].name)
        assertEquals("To show the way from here.", kit.label.permissions[0].forText)
        assertEquals(
            "Where you are — To show the way from here.",
            WallWords.permissionWords(kit.label.permissions[0]),
        )
        assertEquals("No one. The road never phones a cloud.", kit.label.talks)
        assertEquals("The region packs on this phone.", kit.label.keeps)
        assertEquals("With the kingdom's own updates.", kit.label.updates)
        assertEquals("Take it off and the Road rests.", kit.label.uninstall)
        assertEquals("➤ The Road · version 1.2", WallWords.titleWords(kit))
    }

    @Test fun allThreeBindingKindsParse() {
        assertEquals(
            KitBinding.Space(27),
            WallWire.parseKit(kitJson(binding = """{"kind":"space","space":27}""")).binding,
        )
        assertEquals(
            KitBinding.ChannelsDoor,
            WallWire.parseKit(kitJson(binding = """{"kind":"channels-door"}""")).binding,
        )
        assertEquals(
            KitBinding.KartBoard,
            WallWire.parseKit(kitJson(binding = """{"kind":"kart-board"}""")).binding,
        )
    }

    @Test fun priceRidesExactlyAsWritten() {
        listOf("Free.", "a cake", "$3.33", "  spaced  ").forEach { written ->
            assertEquals(written, WallWire.parseKit(kitJson(price = written)).price)
        }
    }

    @Test fun shelfAnswerParsesKitsInstalledAndHash() {
        val root = JSONObject()
            .put("kits", JSONArray(listOf(kitJson(), kitJson(id = "sentry"))))
            .put("installed", JSONArray(listOf("road", "channels")))
            .put("index_hash", "feed42")
        val shelf = WallWire.parseWall(root)
        assertEquals(2, shelf.kits.size)
        assertEquals(setOf("road", "channels"), shelf.installed)
        assertEquals("feed42", shelf.indexHash)
        assertEquals(setOf("road", "channels"), WallWire.parseInstalled(root))
    }

    @Test fun actBodiesUseTheCoresWireNamesExactly() {
        assertEquals("road", WallWire.buildInstallBody("road").getString("kit"))
        assertEquals("kart", WallWire.buildRemoveBody("kart").getString("kit"))
        assertEquals(1, WallWire.buildInstallBody("road").length())
        assertEquals(1, WallWire.buildRemoveBody("kart").length())
    }

    @Test fun shelfOrderIsNewestFirst() {
        val older = WallWire.parseKit(kitJson(id = "old", publishedAt = 100))
        val newer = WallWire.parseKit(kitJson(id = "new", publishedAt = 300))
        val middle = WallWire.parseKit(kitJson(id = "mid", publishedAt = 200))
        assertEquals(
            listOf("new", "mid", "old"),
            WallWords.kitsNewestFirst(listOf(older, newer, middle)).map { it.id },
        )
    }

    @Test fun fakeWalksTheWholeRoad() = runBlocking {
        val fake = FakeWallRepository()
        // The standing set starts as the full kingdom set —
        // the Core's default is all-installed.
        assertEquals(
            setOf("road", "channels", "sentry", "kart"),
            fake.installedKits.value,
        )
        val shelf = fake.shelf()
        assertEquals(shelf.installed, fake.installedKits.value)
        // The shelf walks newest first at the words level.
        val ordered = WallWords.kitsNewestFirst(shelf.kits)
        assertEquals(
            ordered.map { it.publishedAt },
            ordered.map { it.publishedAt }.sortedDescending(),
        )
        assertTrue(ordered.size >= 4)
        // Remove the road: the set loses it.
        val afterRemove = fake.remove("road")
        assertFalse("road" in afterRemove)
        assertFalse("road" in fake.installedKits.value)
        // Take it back: the set is whole again.
        val afterTake = fake.install("road")
        assertTrue("road" in afterTake)
        assertEquals(setOf("road", "channels", "sentry", "kart"), afterTake)
    }

    @Test fun kartUnlitAnswerIsCheckedFirst() {
        val answer = WallWire.parseKart(
            JSONObject("""{"unlit":"Kingdom Kart has no board on this node yet.","nights":[]}"""),
        )
        assertTrue(answer is KartAnswer.Unlit)
        assertEquals(
            "Kingdom Kart has no board on this node yet.",
            (answer as KartAnswer.Unlit).sentence,
        )
    }

    @Test fun kartNightWithNullWinnerAndEmptyStandings() {
        val answer = WallWire.parseKart(
            JSONObject(
                """{"nights":[{"date":"2026-11-29","id":"n1","race_count":0,
                   "standings":[],"winner":null}],"tracks":{}}""",
            ),
        )
        assertTrue(answer is KartAnswer.Board)
        val board = answer as KartAnswer.Board
        assertEquals(1, board.nights.size)
        val night = board.nights[0]
        assertEquals("2026-11-29", night.date)
        assertEquals(0L, night.raceCount)
        assertTrue(night.standings.isEmpty())
        assertEquals(null, night.winner)
        assertEquals("No races reached the book.", WallWords.raceCountWords(night.raceCount))
        assertEquals("No winner.", WallWords.winnerWords(night.winner))
        assertTrue(WallWords.boardIsEmpty(board.nights))
    }

    @Test fun kartNightWithStandingsAndWinnerRendersItsRows() {
        val answer = WallWire.parseKart(
            JSONObject(
                """{"nights":[{"date":"2026-11-28","id":"n2","race_count":3,
                   "standings":[{"name":"ada","points":12},{"kart":"bob","score":9},
                     {"points":4}],
                   "winner":"ada"}],"tracks":{"shell":1}}""",
            ),
        )
        val board = answer as KartAnswer.Board
        val night = board.nights[0]
        assertEquals(3L, night.raceCount)
        assertEquals("3 races", WallWords.raceCountWords(night.raceCount))
        assertEquals("ada", night.winner)
        assertEquals("Won by ada", WallWords.winnerWords(night.winner))
        // The server's own rows, defensively: name then kart,
        // points then score; a row with no name renders as
        // its count line only.
        assertEquals(
            listOf("ada — 12", "bob — 9", "4"),
            night.standings.map { WallWords.standingWords(it) },
        )
        assertFalse(WallWords.boardIsEmpty(board.nights))
        assertEquals(listOf("shell"), board.trackNames)
    }

    @Test fun kartNightsStandNewestFirst() {
        val nights = listOf(
            KartNight("2026-11-27", "a", 1, emptyList(), "ada"),
            KartNight("2026-11-29", "b", 1, emptyList(), "bob"),
            KartNight("2026-11-28", "c", 1, emptyList(), null),
        )
        assertEquals(
            listOf("2026-11-29", "2026-11-28", "2026-11-27"),
            WallWords.nightsNewestFirst(nights).map { it.date },
        )
    }

    @Test fun headAndFootSentencesPinnedVerbatim() {
        assertEquals(
            "The Wall is the kingdom's own app store. These kits are the kingdom's own rooms. " +
                "Take any of them off your butterfly, and take them back when you want them.",
            WallWords.HEAD_SENTENCE,
        )
        assertEquals(
            "The kingdom vouches for the maker's identity, never for safety it did not test.",
            WallWords.FOOT_SENTENCE,
        )
        assertEquals(
            "Open. Its full source stands in the Forge for anyone to read.",
            WallWords.OPEN_SENTENCE,
        )
        assertEquals("It asks for nothing on this phone.", WallWords.ASKS_NOTHING)
        assertEquals(
            "Kingdom Kart is the kingdom's racing game. It runs on the kingdom's computers. " +
                "This is its board: every night, every race, and every winner the server saw.",
            WallWords.KART_HEAD_SENTENCE,
        )
        assertEquals(
            "No races yet. The board keeps only what the server saw at the finish line.",
            WallWords.KART_EMPTY_SENTENCE,
        )
    }

    @Test fun shelfLinesPinned() {
        assertEquals(
            "The Road rests here. It is not on your butterfly.",
            WallWords.shelfLine("Road"),
        )
        assertEquals(
            "The Sentry rests here. It is not on your butterfly.",
            WallWords.shelfLine("Sentry"),
        )
        assertEquals(
            "The Channels rest here. They are not on your butterfly.",
            WallWords.CHANNELS_SHELF_LINE,
        )
    }

    @Test fun familyVersionKeepsSpace17Absent() {
        // The Wall stands behind space 17's panel; in the
        // family version 17 is ABSENT, so no kid reaches it.
        assertEquals(FamilyMode.State.ABSENT, FamilyMode.state(17))
        assertTrue(17 in FamilyMode.ABSENT)
        // The shelves' guards' family facts: 27 ABSENT too,
        // and 28 TRANSFORMED (a kid's Road is the family
        // face and never shelves — the panel guards !isKid).
        assertEquals(FamilyMode.State.ABSENT, FamilyMode.state(27))
        assertEquals(FamilyMode.State.TRANSFORMED, FamilyMode.state(28))
    }
}
