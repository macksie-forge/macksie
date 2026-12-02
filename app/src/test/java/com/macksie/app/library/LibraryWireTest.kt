package com.macksie.app.library

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The Library wire contract (PHOTOS-AND-FILES.md §2): the
 * shapes the rooms parse, taken from the spec the Core was
 * built to. The coordinator's wire proof walks the same
 * shapes against the built Core; a divergence found there
 * rewrites these fixtures, never the other way round.
 */
class LibraryWireTest {

    @Test
    fun summaryReadsBothShelvesHonestly() {
        val summary = LibraryWire.parseSummary(
            JSONObject(
                """{"pictures":{"lit":true,"count":412,"bytes":19000000000},
                    "files":{"lit":false},
                    "music":{"lit":true,"count":2616,"bytes":14000000000}}""",
            ),
        )
        assertTrue(summary.pictures.lit)
        assertEquals(412, summary.pictures.count)
        assertEquals(19_000_000_000L, summary.pictures.bytes)
        assertFalse(summary.files.lit)
        assertEquals(0, summary.files.count)
        assertTrue(summary.music.lit)
        assertEquals(2616, summary.music.count)
        assertEquals(14_000_000_000L, summary.music.bytes)
    }

    @Test
    fun summaryWithoutMusicReadsTheShelfUnlit() {
        val summary = LibraryWire.parseSummary(
            JSONObject("""{"pictures":{"lit":true,"count":1,"bytes":10},"files":{"lit":false}}"""),
        )
        assertFalse(summary.music.lit)
        assertEquals(0, summary.music.count)
    }

    @Test
    fun musicPlayabilityFollowsTheShapeAndroidCanSing() {
        fun entry(name: String, folder: Boolean = false) = LibraryEntry(
            path = name, name = name, kind = "audio", size = 100, modified = 1,
            folder = folder, labels = emptyList(),
        )
        assertTrue(LibraryWords.musicPlayable(entry("song.mp3")))
        assertTrue(LibraryWords.musicPlayable(entry("song.m4a")))
        assertTrue(LibraryWords.musicPlayable(entry("song.flac")))
        assertTrue(LibraryWords.musicPlayable(entry("song.ogg")))
        assertFalse(LibraryWords.musicPlayable(entry("old.wma")))
        assertFalse(LibraryWords.musicPlayable(entry("band", folder = true)))
        assertEquals(
            LibraryWords.MUSIC_WMA_WORDS,
            LibraryWords.musicUnplayableWords(entry("old.wma")),
        )
        assertTrue(LibraryWords.MUSIC_WMA_WORDS.contains("cannot play yet"))
        assertEquals(null, LibraryWords.musicUnplayableWords(entry("song.mp3")))
        assertEquals(null, LibraryWords.musicUnplayableWords(entry("cover.jpg")))
    }

    @Test
    fun entriesParseTimelineShape() {
        val (items, total) = LibraryWire.parseEntries(
            JSONObject(
                """{"total":2,"items":[
                   {"path":"2026/Scarlett beach.jpg","name":"Scarlett beach.jpg",
                    "kind":"image","size":2048000,"modified":1764000000,
                    "labels":["scarlett","beach"]},
                   {"path":"Inbox/2026-11/phone-picture.png","name":"phone-picture.png",
                    "kind":"image","size":512000,"modified":1764500000}]}""",
            ),
        )
        assertEquals(2, total)
        assertEquals("Scarlett beach.jpg", items[0].name)
        assertEquals("image", items[0].kind)
        assertEquals(listOf("scarlett", "beach"), items[0].labels)
        assertFalse(items[0].folder)
        assertEquals(emptyList<String>(), items[1].labels)
    }

    @Test
    fun folderEntriesParseWithTheirCount() {
        val (items, _) = LibraryWire.parseEntries(
            JSONObject(
                """{"total":1,"items":[
                   {"path":"Recordings","name":"Recordings","kind":"other",
                    "size":7,"modified":1764500000,"folder":true}]}""",
            ),
        )
        assertTrue(items[0].folder)
        assertEquals(7L, items[0].size)
    }

    @Test
    fun albumsParseWithTheirPaths() {
        val albums = LibraryWire.parseAlbums(
            JSONObject(
                """{"albums":[{"id":"a1","name":"Beach days",
                    "paths":["2026/Scarlett beach.jpg"]}]}""",
            ),
        )
        assertEquals(1, albums.size)
        assertEquals("Beach days", albums[0].name)
        assertEquals(listOf("2026/Scarlett beach.jpg"), albums[0].paths)
    }

    @Test
    fun uploadAnswerCarriesTheStrippingVerdict() {
        val answer = LibraryWire.parseUploadAnswer(
            JSONObject(
                """{"path":"Inbox/2026-11/phone-picture.jpg","size":512000,
                    "stripped":"yes"}""",
            ),
        )
        assertEquals("Inbox/2026-11/phone-picture.jpg", answer.path)
        assertEquals("yes", answer.stripped)
        assertTrue(LibraryWords.strippedWords("yes").contains("stripped"))
        assertTrue(LibraryWords.strippedWords("not-applicable").contains("does not strip"))
    }

    @Test
    fun uploadTooLargeWordsCarryTheStreamingTruth() {
        assertEquals(
            "That file is too large to go up. " +
                "A photo or a song goes up whole through the door, at home or away — " +
                "this one passed the size the house takes.",
            LibraryWords.UPLOAD_TOO_LARGE_WORDS,
        )
        assertTrue(LibraryWords.UPLOAD_TOO_LARGE_WORDS.contains("whole through the door"))
        assertTrue(LibraryWords.UPLOAD_TOO_LARGE_WORDS.contains("at home or away"))
        assertFalse(LibraryWords.UPLOAD_TOO_LARGE_WORDS.contains("home network"))
        assertFalse(LibraryWords.UPLOAD_TOO_LARGE_WORDS.contains("4 MB"))
        assertFalse(LibraryWords.UPLOAD_TOO_LARGE_WORDS.contains("4 MiB"))
    }

    @Test
    fun parsersShrugAtMissingFields() {
        val summary = LibraryWire.parseSummary(JSONObject("{}"))
        assertFalse(summary.pictures.lit)
        val (items, total) = LibraryWire.parseEntries(JSONObject("{}"))
        assertTrue(items.isEmpty())
        assertEquals(0, total)
        val entry = LibraryWire.parseEntry(JSONObject("""{"path":"a/b.txt"}"""))
        assertEquals("b.txt", entry.name)
        assertEquals("other", entry.kind)
    }
}
