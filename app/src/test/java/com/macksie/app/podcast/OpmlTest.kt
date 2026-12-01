package com.macksie.app.podcast

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** The shelf's OPML, pinned to the website room's exact shape so
 *  a shelf travels between the website and the phone unchanged. */
class OpmlTest {

    @Test
    fun buildMatchesTheWebsiteShape() {
        val out = Opml.build(
            listOf(
                ShelfFeed("https://example.com/a.xml", "Show A"),
                ShelfFeed("https://example.com/b.xml"),
            ),
        )
        assertTrue(out.startsWith("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<opml version=\"1.0\">"))
        assertTrue(out.contains("<head><title>Macksie Podcast Shelf</title></head>"))
        assertTrue(
            out.contains(
                "<outline type=\"rss\" text=\"Show A\" title=\"Show A\" " +
                    "xmlUrl=\"https://example.com/a.xml\"/>",
            ),
        )
        // An unnamed voice is named by its address.
        assertTrue(out.contains("text=\"https://example.com/b.xml\""))
        assertTrue(out.endsWith("</opml>\n"))
    }

    @Test
    fun parseReadsOutlinesAndDedupes() {
        val doc = """
            <?xml version="1.0"?>
            <opml version="1.0"><body>
              <outline text="Folder">
                <outline type="rss" text="Nested &amp; Named" xmlUrl="https://example.com/n.xml"/>
              </outline>
              <outline type="rss" text="Dup" xmlUrl="https://example.com/n.xml"/>
              <outline type="rss" xmlUrl='https://example.com/s.xml'/>
              <outline text="No address at all"/>
            </body></opml>
        """.trimIndent()
        val feeds = Opml.parse(doc)
        assertEquals(2, feeds.size)
        assertEquals("https://example.com/n.xml", feeds[0].url)
        assertEquals("Nested & Named", feeds[0].title)
        assertEquals("https://example.com/s.xml", feeds[1].url)
    }

    @Test
    fun roundTripKeepsTheShelf() {
        val shelf = listOf(
            ShelfFeed("https://example.com/a.xml", "A & B"),
            ShelfFeed("https://example.com/c.xml", "Show C"),
        )
        assertEquals(shelf, Opml.parse(Opml.build(shelf)))
        // An unnamed voice comes back named by its address — the
        // website's own round trip does the same.
        val unnamed = Opml.parse(Opml.build(listOf(ShelfFeed("https://example.com/d.xml"))))
        assertEquals("https://example.com/d.xml", unnamed[0].title)
    }
}
