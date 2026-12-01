package com.macksie.app.herald

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test

/** The Herald shelf's law, pinned: the starter set verbatim, the
 *  file's shape round-tripping, and the four refusals in the
 *  website's own sentences. */
class HeraldShelfTest {

    @Test
    fun theStarterShelfStandsVerbatim() {
        assertEquals(
            listOf(
                NewsFeed("BBC News", "https://feeds.bbci.co.uk/news/rss.xml"),
                NewsFeed("NPR News", "https://feeds.npr.org/1001/rss.xml"),
                NewsFeed(
                    "The Guardian — World",
                    "https://www.theguardian.com/world/rss",
                ),
                NewsFeed("Al Jazeera", "https://www.aljazeera.com/xml/rss/all.xml"),
                NewsFeed(
                    "Fox News",
                    "https://moxie.foxnews.com/google-publisher/latest.xml",
                ),
                NewsFeed("The Hill", "https://thehill.com/feed/"),
            ),
            HeraldShelf.STARTER,
        )
    }

    @Test
    fun encodeDecodeRoundTrips() {
        val feeds = listOf(
            NewsFeed("One", "https://example.com/one.xml"),
            NewsFeed("https://example.com/two.xml", "https://example.com/two.xml"),
        )
        assertEquals(feeds, HeraldShelf.decode(HeraldShelf.encode(feeds)))
        assertEquals(
            emptyList<NewsFeed>(),
            HeraldShelf.decode(HeraldShelf.encode(emptyList())),
        )
        // The starter shelf itself round-trips.
        assertEquals(
            HeraldShelf.STARTER,
            HeraldShelf.decode(HeraldShelf.encode(HeraldShelf.STARTER)),
        )
    }

    private fun refusalOf(name: String, url: String): String {
        try {
            HeraldShelf.adding(HeraldShelf.STARTER, name, url)
            fail("expected a refusal")
        } catch (e: HeraldRepository.HeraldRefusal) {
            return e.message!!
        }
        throw AssertionError("unreachable")
    }

    @Test
    fun aBlankAddressIsRefused() {
        assertEquals("Give the feed its address.", refusalOf("Name", "  "))
    }

    @Test
    fun anUnparsableAddressIsRefused() {
        assertEquals("That is not an address.", refusalOf("Name", "not an address"))
    }

    @Test
    fun aNonHttpAddressIsRefused() {
        assertEquals(
            "Feeds travel by http or https only.",
            refusalOf("Name", "ftp://example.com/feed.xml"),
        )
    }

    @Test
    fun aDuplicateAddressIsRefused() {
        assertEquals(
            "That source is already on your shelf.",
            refusalOf("BBC Again", "https://feeds.bbci.co.uk/news/rss.xml"),
        )
    }

    @Test
    fun aBlankNameShelvesUnderTheAddressItself() {
        val next = HeraldShelf.adding(
            emptyList(),
            "   ",
            "https://example.com/feed.xml",
        )
        assertEquals(
            listOf(NewsFeed("https://example.com/feed.xml", "https://example.com/feed.xml")),
            next,
        )
    }

    @Test
    fun aNamedSourceShelvesByItsName() {
        val next = HeraldShelf.adding(
            HeraldShelf.STARTER,
            "My Source",
            "https://example.com/feed.xml",
        )
        assertTrue(next.size == HeraldShelf.STARTER.size + 1)
        assertEquals(NewsFeed("My Source", "https://example.com/feed.xml"), next.last())
    }
}
