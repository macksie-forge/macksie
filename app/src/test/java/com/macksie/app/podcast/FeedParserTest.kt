package com.macksie.app.podcast

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** The Podcast Room's feed reading, pinned to the website room's
 *  own behaviour: enclosures only, newest first by the feed's own
 *  dates, descriptions tag-free and capped, Atom without
 *  descriptions. */
class FeedParserTest {

    private val rss = """
        <?xml version="1.0" encoding="UTF-8"?>
        <rss version="2.0">
          <channel>
            <title>The Night Garden</title>
            <item>
              <title>Older &amp; Wiser</title>
              <pubDate>Tue, 24 Nov 2026 09:30:00 GMT</pubDate>
              <description>&lt;p&gt;First &lt;b&gt;word&lt;/b&gt;.&lt;/p&gt;</description>
              <enclosure url="https://example.com/older.mp3" type="audio/mpeg" length="10"/>
            </item>
            <item>
              <title><![CDATA[Newer: A Tale]]></title>
              <pubDate>Sat, 28 Nov 2026 18:00:00 +0000</pubDate>
              <description>Second word.</description>
              <enclosure url="https://example.com/newer.mp3" type="audio/mpeg"/>
            </item>
            <item>
              <title>Words Only, Nothing To Hear</title>
              <pubDate>Sun, 29 Nov 2026 08:00:00 GMT</pubDate>
              <description>No enclosure — never shelved.</description>
            </item>
          </channel>
        </rss>
    """.trimIndent()

    @Test
    fun rssReadsChannelItemsWithEnclosuresOnly() {
        val feed = FeedParser.parse(rss)
        assertEquals("The Night Garden", feed.title)
        assertEquals(2, feed.episodes.size)
        // Newest first, by the feed's own dates.
        assertEquals("Newer: A Tale", feed.episodes[0].title)
        assertEquals("https://example.com/newer.mp3", feed.episodes[0].audioUrl)
        assertEquals("Older & Wiser", feed.episodes[1].title)
    }

    @Test
    fun rssDescriptionsAreTagFree() {
        val feed = FeedParser.parse(rss)
        assertEquals("First word.", feed.episodes[1].description)
    }

    private val atom = """
        <?xml version="1.0" encoding="utf-8"?>
        <feed xmlns="http://www.w3.org/2005/Atom">
          <title>Atom Voices</title>
          <entry>
            <title>An Entry</title>
            <published>2026-11-20T10:00:00Z</published>
            <link rel="alternate" href="https://example.com/post"/>
            <link rel="enclosure" href="https://example.com/entry.mp3"/>
          </entry>
          <entry>
            <title>Link Only</title>
            <updated>2026-11-25T10:00:00Z</updated>
            <link href="https://example.com/plain.mp3"/>
          </entry>
        </feed>
    """.trimIndent()

    @Test
    fun atomPrefersTheEnclosureLink() {
        val feed = FeedParser.parse(atom)
        assertEquals("Atom Voices", feed.title)
        assertEquals(2, feed.episodes.size)
        // Updated 25th sorts above published 20th.
        assertEquals("Link Only", feed.episodes[0].title)
        assertEquals("https://example.com/plain.mp3", feed.episodes[0].audioUrl)
        assertEquals("https://example.com/entry.mp3", feed.episodes[1].audioUrl)
        // The website room gives Atom entries no description.
        assertEquals("", feed.episodes[0].description)
    }

    @Test
    fun datesReadInEveryDialect() {
        val gmt = FeedParser.parseDateMs("Tue, 24 Nov 2026 09:30:00 GMT")
        val offset = FeedParser.parseDateMs("Sat, 28 Nov 2026 18:00:00 +0000")
        val iso = FeedParser.parseDateMs("2026-11-20T10:00:00Z")
        assertTrue(gmt != null && offset != null && iso != null)
        assertTrue(offset!! > gmt!!)
        assertNull(FeedParser.parseDateMs("whenever it was"))
        assertNull(FeedParser.parseDateMs(""))
    }

    @Test
    fun aWrongWeekdayDoesNotSinkTheDate() {
        // 24 Nov 2026 was a Tuesday; a feed calling it Monday
        // still means the 24th.
        val read = FeedParser.parseDateMs("Mon, 24 Nov 2026 09:30:00 GMT")
        assertEquals(FeedParser.parseDateMs("Tue, 24 Nov 2026 09:30:00 GMT"), read)
    }

    @Test
    fun aFeedThatIsNotAFeedReadsEmpty() {
        val feed = FeedParser.parse("<html><body>no</body></html>")
        assertEquals("", feed.title)
        assertTrue(feed.episodes.isEmpty())
    }
}
