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
                    "files":{"lit":false}}""",
            ),
        )
        assertTrue(summary.pictures.lit)
        assertEquals(412, summary.pictures.count)
        assertEquals(19_000_000_000L, summary.pictures.bytes)
        assertFalse(summary.files.lit)
        assertEquals(0, summary.files.count)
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
