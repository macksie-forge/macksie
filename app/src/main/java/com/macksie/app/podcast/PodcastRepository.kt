package com.macksie.app.podcast

import com.macksie.app.porch.EntranceRepository
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.net.URL

/**
 * The Podcast Room's shelf (APP-OPEN-WORLD.md Slice 5): the
 * member's — or the stranger's — own list of podcast feeds, kept
 * in a file on this phone and nowhere else. The entrance's feed
 * road (GET /api/v1/rss, rss.js) is a gate, not a pipe: it fetches
 * one feed address at a time through its SSRF discipline and
 * remembers nothing, so the shelf never leaves the phone. Feeds
 * are fetched through that road and parsed on the phone
 * ([FeedParser]); episodes are browsed, and heard at their source
 * until the app's own player stands (Slice 6).
 *
 * The shelf's law is the website room's law, word for word: feeds
 * travel by http or https only; a voice is shelved once; a feed
 * that names itself renames its shelf entry.
 */
interface PodcastRepository {

    /** The shelf as it stands. */
    suspend fun shelf(): List<ShelfFeed>

    /** Shelve a feed by its address. Refusals carry the room's
     *  own words (see [PodcastRefusal]). */
    suspend fun shelve(url: String): List<ShelfFeed>

    /** Take a voice off the shelf. */
    suspend fun unshelve(url: String): List<ShelfFeed>

    /** Shelve every voice in an OPML document that is not already
     *  shelved; returns how many were added. */
    suspend fun importOpml(text: String): Int

    /** The shelf as an OPML document, in the website's shape. */
    suspend fun exportOpml(): String

    /** Fetch and parse one shelved feed through the entrance's
     *  road. A feed that names itself renames its shelf entry. */
    suspend fun load(feed: ShelfFeed): ParsedFeed

    /** A refusal in the room's own words — shown, never hidden. */
    class PodcastRefusal(message: String) : Exception(message)
}

class ShelfPodcastRepository(
    private val entrance: EntranceRepository,
    private val shelfFile: File,
) : PodcastRepository {

    override suspend fun shelf(): List<ShelfFeed> = withContext(Dispatchers.IO) { read() }

    override suspend fun shelve(url: String): List<ShelfFeed> {
        val address = url.trim()
        val parsed = runCatching { URL(address) }.getOrNull()
            ?: throw PodcastRepository.PodcastRefusal("That is not an address.")
        if (parsed.protocol != "http" && parsed.protocol != "https") {
            throw PodcastRepository.PodcastRefusal("Feeds travel by http or https only.")
        }
        return withContext(Dispatchers.IO) {
            val current = read()
            if (current.any { it.url == address }) {
                throw PodcastRepository.PodcastRefusal("That voice is already shelved.")
            }
            val next = current + ShelfFeed(url = address)
            write(next)
            next
        }
    }

    override suspend fun unshelve(url: String): List<ShelfFeed> =
        withContext(Dispatchers.IO) {
            val next = read().filter { it.url != url }
            write(next)
            next
        }

    override suspend fun importOpml(text: String): Int = withContext(Dispatchers.IO) {
        val current = read()
        val known = current.map { it.url }.toSet()
        val fresh = Opml.parse(text).filter { it.url !in known }
        if (fresh.isNotEmpty()) write(current + fresh)
        fresh.size
    }

    override suspend fun exportOpml(): String = Opml.build(shelf())

    override suspend fun load(feed: ShelfFeed): ParsedFeed {
        val parsed = FeedParser.parse(entrance.feed(feed.url))
        if (parsed.title.isNotBlank() && parsed.title != feed.title) {
            withContext(Dispatchers.IO) {
                val current = read()
                if (current.any { it.url == feed.url }) {
                    write(current.map {
                        if (it.url == feed.url) it.copy(title = parsed.title) else it
                    })
                }
            }
        }
        return parsed
    }

    private fun read(): List<ShelfFeed> {
        if (!shelfFile.isFile) return emptyList()
        val json = runCatching { JSONObject(shelfFile.readText()) }.getOrNull()
            ?: return emptyList()
        val feeds = json.optJSONArray("feeds") ?: return emptyList()
        return (0 until feeds.length()).mapNotNull { index ->
            val entry = feeds.getJSONObject(index)
            val url = entry.optString("url")
            if (url.isBlank()) null else ShelfFeed(url, entry.optString("title"))
        }
    }

    private fun write(feeds: List<ShelfFeed>) {
        val array = JSONArray()
        for (feed in feeds) {
            array.put(JSONObject().put("url", feed.url).put("title", feed.title))
        }
        shelfFile.parentFile?.mkdirs()
        shelfFile.writeText(JSONObject().put("feeds", array).toString())
    }
}

/**
 * Offline stand-in for UI work: one sample voice on the shelf,
 * two sample episodes. It invents no real show; it exists so the
 * room can be shaped with the road closed, the way the porch's
 * fake stands in for the shelf.
 */
class FakePodcastRepository : PodcastRepository {
    private var feeds = mutableListOf(
        ShelfFeed("https://example.invalid/voice.xml", "The Sandbox Voice"),
    )

    override suspend fun shelf(): List<ShelfFeed> = feeds.toList()

    override suspend fun shelve(url: String): List<ShelfFeed> {
        if (feeds.any { it.url == url }) {
            throw PodcastRepository.PodcastRefusal("That voice is already shelved.")
        }
        feeds += ShelfFeed(url)
        return shelf()
    }

    override suspend fun unshelve(url: String): List<ShelfFeed> {
        feeds = feeds.filter { it.url != url }.toMutableList()
        return shelf()
    }

    override suspend fun importOpml(text: String): Int {
        val known = feeds.map { it.url }.toSet()
        val fresh = Opml.parse(text).filter { it.url !in known }
        feeds += fresh
        return fresh.size
    }

    override suspend fun exportOpml(): String = Opml.build(feeds)

    override suspend fun load(feed: ShelfFeed): ParsedFeed = ParsedFeed(
        title = feed.title.ifBlank { "The Sandbox Voice" },
        episodes = listOf(
            PodcastEpisode(
                title = "A first word",
                dateMs = 1_700_000_000_000,
                description = "The sandbox speaks, briefly.",
                audioUrl = "https://example.invalid/first.mp3",
            ),
            PodcastEpisode(
                title = "A second word",
                dateMs = null,
                description = "",
                audioUrl = "https://example.invalid/second.mp3",
            ),
        ),
    )
}
