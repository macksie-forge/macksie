package com.macksie.app.herald

import com.macksie.app.porch.EntranceRepository
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.net.URL

/** One source on the Herald's shelf: its name, and its address. */
data class NewsFeed(
    val name: String,
    val url: String,
)

/** One reading of the whole shelf: the merged stories, and the
 *  feeds that could not be read just now (the others still stand). */
data class NewsReading(
    val stories: List<NewsStory>,
    val failures: List<NewsFeed>,
)

/**
 * The Herald's news shelf: the reader's own list of news feeds,
 * kept in a file on this phone and nowhere else — the Podcast
 * Room's shelf-on-the-phone pattern, under the website Herald's
 * own law (herald.html): the starter shelf stands when no shelf
 * has been kept yet; feeds travel by http or https only; a source
 * is shelved once. Feeds are fetched one at a time through the
 * entrance's gated feed road and parsed on the phone
 * ([NewsParser]); a feed that fails never sinks the others.
 */
interface HeraldRepository {

    /** The shelf as it stands. */
    suspend fun shelf(): List<NewsFeed>

    /** Shelve a source by name and address (a blank name shelves
     *  it under its address). Refusals carry the Herald's own
     *  words (see [HeraldRefusal]). */
    suspend fun shelve(name: String, url: String): List<NewsFeed>

    /** Take a source off the shelf, by its address. */
    suspend fun unshelve(url: String): List<NewsFeed>

    /** Restore the starter shelf. */
    suspend fun resetShelf(): List<NewsFeed>

    /** Read the whole shelf: every feed fetched and parsed, the
     *  stories merged newest first, the failures named. */
    suspend fun loadNews(): NewsReading

    /** A refusal in the Herald's own words — shown, never hidden. */
    class HeraldRefusal(message: String) : Exception(message)
}

/** The shelf's law, pure: the starter set verbatim, the file's
 *  shape, and the one road onto the shelf, refusals included. */
object HeraldShelf {

    /** The starter shelf, verbatim, in the website's order. */
    val STARTER: List<NewsFeed> = listOf(
        NewsFeed("BBC News", "https://feeds.bbci.co.uk/news/rss.xml"),
        NewsFeed("NPR News", "https://feeds.npr.org/1001/rss.xml"),
        NewsFeed("The Guardian — World", "https://www.theguardian.com/world/rss"),
        NewsFeed("Al Jazeera", "https://www.aljazeera.com/xml/rss/all.xml"),
        NewsFeed("Fox News", "https://moxie.foxnews.com/google-publisher/latest.xml"),
        NewsFeed("The Hill", "https://thehill.com/feed/"),
    )

    /** The shelf out of its file's JSON — null when the document
     *  carries no shelf at all (a corrupt keeping, for which the
     *  starter shelf stands). Entries with no address are skipped. */
    fun decode(json: JSONObject): List<NewsFeed>? {
        val feeds = json.optJSONArray("feeds") ?: return null
        return (0 until feeds.length()).mapNotNull { index ->
            val entry = feeds.getJSONObject(index)
            val url = entry.optString("url")
            if (url.isBlank()) null else NewsFeed(entry.optString("name"), url)
        }
    }

    /** The shelf as its file's JSON: {"feeds":[{"name","url"}]}. */
    fun encode(feeds: List<NewsFeed>): JSONObject {
        val array = JSONArray()
        for (feed in feeds) {
            array.put(JSONObject().put("name", feed.name).put("url", feed.url))
        }
        return JSONObject().put("feeds", array)
    }

    /** One source onto the shelf, in the website's sentences. A
     *  blank name shelves the source under its address itself. */
    fun adding(current: List<NewsFeed>, name: String, url: String): List<NewsFeed> {
        val address = url.trim()
        if (address.isBlank()) {
            throw HeraldRepository.HeraldRefusal("Give the feed its address.")
        }
        val parsed = runCatching { URL(address) }.getOrNull()
            ?: throw HeraldRepository.HeraldRefusal("That is not an address.")
        if (parsed.protocol != "http" && parsed.protocol != "https") {
            throw HeraldRepository.HeraldRefusal("Feeds travel by http or https only.")
        }
        if (current.any { it.url == address }) {
            throw HeraldRepository.HeraldRefusal("That source is already on your shelf.")
        }
        return current + NewsFeed(name.trim().ifBlank { address }, address)
    }
}

class ShelfHeraldRepository(
    private val entrance: EntranceRepository,
    private val shelfFile: File,
) : HeraldRepository {

    override suspend fun shelf(): List<NewsFeed> = withContext(Dispatchers.IO) { read() }

    override suspend fun shelve(name: String, url: String): List<NewsFeed> =
        withContext(Dispatchers.IO) {
            val next = HeraldShelf.adding(read(), name, url)
            write(next)
            next
        }

    override suspend fun unshelve(url: String): List<NewsFeed> =
        withContext(Dispatchers.IO) {
            val next = read().filter { it.url != url }
            write(next)
            next
        }

    override suspend fun resetShelf(): List<NewsFeed> =
        withContext(Dispatchers.IO) {
            write(HeraldShelf.STARTER)
            HeraldShelf.STARTER
        }

    override suspend fun loadNews(): NewsReading {
        val feeds = shelf()
        val perFeed = mutableListOf<List<NewsStory>>()
        val failures = mutableListOf<NewsFeed>()
        for (feed in feeds) {
            val stories = runCatching {
                NewsParser.parse(
                    entrance.feed(feed.url),
                    feed.name.ifBlank { feed.url },
                )
            }.getOrNull()
            if (stories == null) failures += feed else perFeed += stories
        }
        return NewsReading(NewsParser.merge(perFeed), failures)
    }

    /** The shelf as kept: a missing or corrupt file means the
     *  starter shelf stands — and is written, as the website
     *  writes it on first load. */
    private fun read(): List<NewsFeed> {
        if (!shelfFile.isFile) {
            write(HeraldShelf.STARTER)
            return HeraldShelf.STARTER
        }
        val json = runCatching { JSONObject(shelfFile.readText()) }.getOrNull()
        val feeds = json?.let { HeraldShelf.decode(it) }
        if (feeds == null) {
            write(HeraldShelf.STARTER)
            return HeraldShelf.STARTER
        }
        return feeds
    }

    private fun write(feeds: List<NewsFeed>) {
        shelfFile.parentFile?.mkdirs()
        shelfFile.writeText(HeraldShelf.encode(feeds).toString())
    }
}

/**
 * Offline stand-in for UI work: the starter shelf in memory and
 * two sandbox stories. It invents no real source's words; it
 * exists so the room can be shaped with the road closed.
 */
class FakeHeraldRepository : HeraldRepository {
    private var feeds: List<NewsFeed> = HeraldShelf.STARTER

    override suspend fun shelf(): List<NewsFeed> = feeds

    override suspend fun shelve(name: String, url: String): List<NewsFeed> {
        feeds = HeraldShelf.adding(feeds, name, url)
        return feeds
    }

    override suspend fun unshelve(url: String): List<NewsFeed> {
        feeds = feeds.filter { it.url != url }
        return feeds
    }

    override suspend fun resetShelf(): List<NewsFeed> {
        feeds = HeraldShelf.STARTER
        return feeds
    }

    override suspend fun loadNews(): NewsReading = NewsReading(
        stories = listOf(
            NewsStory(
                title = "A first word from the sandbox",
                link = "https://example.invalid/first",
                dateMs = 1_700_000_000_000,
                imageUrl = null,
                source = "The Sandbox Voice",
            ),
            NewsStory(
                title = "A second word, undated",
                link = "https://example.invalid/second",
                dateMs = null,
                imageUrl = null,
                source = "The Sandbox Voice",
            ),
        ),
        failures = emptyList(),
    )
}
