package com.macksie.app.herald

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** The Herald's feed reading, pinned to the website's herald.html
 *  loadFeed: RSS items and Atom entries read whole, the source is
 *  the feed's own title, thumbnails in feedImage's order, and a
 *  document that is not a feed is UNREAD — null, not empty. */
class NewsParserTest {

    private val rss = """
        <?xml version="1.0" encoding="UTF-8"?>
        <rss version="2.0">
          <channel>
            <title>The Morning Stone</title>
            <link>https://example.com/</link>
            <item>
              <title>Older &amp; Wiser</title>
              <link>https://example.com/older</link>
              <pubDate>Tue, 24 Nov 2026 09:30:00 GMT</pubDate>
            </item>
            <item>
              <title><![CDATA[Newer: A Tale <Uncut>]]></title>
              <link>https://example.com/newer</link>
              <pubDate>Sat, 28 Nov 2026 18:00:00 +0000</pubDate>
            </item>
          </channel>
        </rss>
    """.trimIndent()

    @Test
    fun rssItemsReadWholeWithVerbatimHeadlines() {
        val stories = NewsParser.parse(rss, "Shelf Name")
        assertTrue(stories != null)
        assertEquals(2, stories!!.size)
        // The channel's own title is the source, not the shelf name.
        assertEquals("The Morning Stone", stories[0].source)
        assertEquals("The Morning Stone", stories[1].source)
        // CDATA unwrapped, byte-verbatim inside.
        assertEquals("Newer: A Tale <Uncut>", stories[1].title)
        assertEquals("https://example.com/newer", stories[1].link)
        // Entities unescaped.
        assertEquals("Older & Wiser", stories[0].title)
        assertEquals("https://example.com/older", stories[0].link)
        assertTrue(stories[0].dateMs != null)
        assertTrue(stories[1].dateMs!! > stories[0].dateMs!!)
    }

    @Test
    fun sourceFallsBackToTheShelfName() {
        val noTitle = """
            <rss version="2.0">
              <channel>
                <item>
                  <title>A Word</title>
                  <link>https://example.com/a</link>
                </item>
              </channel>
            </rss>
        """.trimIndent()
        val stories = NewsParser.parse(noTitle, "The Shelf's Name")
        assertEquals("The Shelf's Name", stories!![0].source)
    }

    private val atom = """
        <?xml version="1.0" encoding="utf-8"?>
        <feed xmlns="http://www.w3.org/2005/Atom">
          <title>Atom Dispatches</title>
          <entry>
            <title>An Entry</title>
            <link rel="self" href="https://example.com/feed.atom"/>
            <link rel="alternate" href="https://example.com/post"/>
            <published>2026-11-20T10:00:00Z</published>
          </entry>
          <entry>
            <title>Plain Entry</title>
            <link href="https://example.com/plain"/>
            <updated>2026-11-25T10:00:00Z</updated>
          </entry>
        </feed>
    """.trimIndent()

    @Test
    fun atomEntriesChooseTheAlternateLink() {
        val stories = NewsParser.parse(atom, "Shelf Name")
        assertTrue(stories != null)
        assertEquals(2, stories!!.size)
        assertEquals("Atom Dispatches", stories[0].source)
        // The alternate link, not the feed's self link.
        assertEquals("https://example.com/post", stories[0].link)
        assertTrue(stories[0].dateMs != null)
        // A link with no rel stands as the entry's link; the
        // updated date stands in for a published one.
        assertEquals("https://example.com/plain", stories[1].link)
        assertTrue(stories[1].dateMs!! > stories[0].dateMs!!)
    }

    private fun rssWith(itemBody: String): String = """
        <rss version="2.0" xmlns:media="http://search.yahoo.com/mrss/">
          <channel>
            <title>Pictures</title>
            <item>
              <title>Shown</title>
              <link>https://example.com/shown</link>
              $itemBody
            </item>
          </channel>
        </rss>
    """.trimIndent()

    @Test
    fun thumbnailBeatsAnImageEnclosure() {
        val stories = NewsParser.parse(
            rssWith(
                """
                <media:thumbnail url="https://example.com/thumb.jpg"/>
                <enclosure url="https://example.com/full.jpg" type="image/jpeg"/>
                """.trimIndent(),
            ),
            "Shelf",
        )
        assertEquals("https://example.com/thumb.jpg", stories!![0].imageUrl)
    }

    @Test
    fun nonImageMediaContentIsPassedOverForAnImageEnclosure() {
        val stories = NewsParser.parse(
            rssWith(
                """
                <media:content url="https://example.com/clip.mp4" type="video/mp4"/>
                <enclosure url="https://example.com/still.jpg" type="image/jpeg"/>
                """.trimIndent(),
            ),
            "Shelf",
        )
        assertEquals("https://example.com/still.jpg", stories!![0].imageUrl)
    }

    @Test
    fun imageElementUrlIsTheLastResort() {
        val stories = NewsParser.parse(
            rssWith(
                """
                <image><url>https://example.com/badge.png</url></image>
                """.trimIndent(),
            ),
            "Shelf",
        )
        assertEquals("https://example.com/badge.png", stories!![0].imageUrl)
    }

    @Test
    fun undatedItemCarriesNoDate() {
        val stories = NewsParser.parse(rssWith(""), "Shelf")
        assertNull(stories!![0].dateMs)
        assertNull(stories[0].imageUrl)
    }

    @Test
    fun mergeIsNewestFirstWithTheUndatedLast() {
        val a = listOf(
            NewsStory("old", "", 1_000L, null, "A"),
            NewsStory("undated", "", null, null, "A"),
        )
        val b = listOf(
            NewsStory("new", "", 3_000L, null, "B"),
            NewsStory("mid", "", 2_000L, null, "B"),
        )
        val merged = NewsParser.merge(listOf(a, b))
        assertEquals(listOf("new", "mid", "old", "undated"), merged.map { it.title })
    }

    @Test
    fun mergeHonoursTheHundredCap() {
        fun feed(source: String, base: Long): List<NewsStory> =
            (1..60).map { i ->
                NewsStory("$source-$i", "", base + i * 1_000L, null, source)
            }
        val merged = NewsParser.merge(listOf(feed("A", 0L), feed("B", 500L)))
        assertEquals(100, merged.size)
        // The newest story of all stands first.
        assertEquals("B-60", merged.first().title)
        assertEquals(60_500L, merged.first().dateMs)
        // And the cap keeps the newest hundred, in order.
        assertTrue(merged.zipWithNext().all { (x, y) -> x.dateMs!! >= y.dateMs!! })
    }

    @Test
    fun aNonFeedDocumentParsesToNull() {
        assertNull(NewsParser.parse("<html><body>no</body></html>", "Shelf"))
        assertNull(NewsParser.parse("just some words", "Shelf"))
        assertNull(NewsParser.parse("", "Shelf"))
    }
}
