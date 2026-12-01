package com.macksie.app.herald

import com.macksie.app.podcast.FeedParser
import com.macksie.app.podcast.XmlText

/** One story on a news feed: the words are the source's own.
 *  [dateMs] is the feed's own posted time for the story, never
 *  invented; null when the feed names none. [source] is the
 *  feed's own name for itself, or the shelf's name for it. */
data class NewsStory(
    val title: String,
    val link: String,
    val dateMs: Long?,
    val imageUrl: String?,
    val source: String,
)

/**
 * The Herald's feed reading, mirroring the website's herald.html
 * loadFeed exactly: an RSS channel's items or an Atom feed's
 * entries; the source shown is the channel/feed's own title, else
 * the shelf name the caller passes as [fallbackSource]; a document
 * that is neither RSS-channel nor Atom-feed is UNREAD — [parse]
 * returns null, where the Podcast Room's reading would shrug and
 * shelve nothing. Thumbnails follow herald.html's feedImage order.
 * Pure, so the suites can pin the behaviour.
 */
object NewsParser {

    private val ITEM_OPEN = Regex("<item(?:\\s[^>]*)?>")
    private val ENTRY_OPEN = Regex("<entry(?:\\s[^>]*)?>")
    private val FEED_OPEN = Regex("<feed(?:\\s[^>]*)?>")
    private val LINK_TAG = Regex("<link\\b[^>]*>")
    private val THUMBNAIL_TAG = Regex("<media:thumbnail\\b[^>]*>")
    private val CONTENT_TAG = Regex("<media:content\\b[^>]*>")
    private val ENCLOSURE_TAG = Regex("<enclosure\\b[^>]*>")
    private val IMAGE_BLOCK = Regex(
        "<image(?:\\s[^>]*)?>(.*?)</image>",
        RegexOption.DOT_MATCHES_ALL,
    )

    /** The stories on one feed document, in the document's own
     *  order — or null when the document is not a feed at all. */
    fun parse(xml: String, fallbackSource: String): List<NewsStory>? {
        val text = xml.removePrefix("\uFEFF")
        return when {
            text.contains("<channel") -> parseRss(text, fallbackSource)
            FEED_OPEN.containsMatchIn(text) -> parseAtom(text, fallbackSource)
            else -> null
        }
    }

    private fun parseRss(text: String, fallbackSource: String): List<NewsStory> {
        val firstItem = ITEM_OPEN.find(text)?.range?.first ?: text.length
        val channelHead = text.substring(0, firstItem)
        val source = XmlText.tagText(channelHead, "title").ifBlank { fallbackSource }
        return blocks(text, ITEM_OPEN, "</item>").map { item ->
            NewsStory(
                title = XmlText.tagText(item, "title").ifBlank { "Untitled" },
                link = XmlText.tagText(item, "link"),
                dateMs = FeedParser.parseDateMs(
                    XmlText.tagText(item, "pubDate")
                        .ifBlank { XmlText.tagText(item, "dc:date") },
                ),
                imageUrl = feedImage(item),
                source = source,
            )
        }
    }

    private fun parseAtom(text: String, fallbackSource: String): List<NewsStory> {
        val firstEntry = ENTRY_OPEN.find(text)?.range?.first ?: text.length
        val feedHead = text.substring(0, firstEntry)
        val source = XmlText.tagText(feedHead, "title").ifBlank { fallbackSource }
        return blocks(text, ENTRY_OPEN, "</entry>").map { entry ->
            val links = LINK_TAG.findAll(entry).map { it.value }.toList()
            val chosen = links.firstOrNull {
                val rel = XmlText.attr(it, "rel")
                rel == null || rel.isBlank() || rel == "alternate"
            } ?: links.firstOrNull()
            NewsStory(
                title = XmlText.tagText(entry, "title").ifBlank { "Untitled" },
                link = chosen?.let { XmlText.attr(it, "href") }
                    ?.takeIf { it.isNotBlank() } ?: "",
                dateMs = FeedParser.parseDateMs(
                    XmlText.tagText(entry, "published")
                        .ifBlank { XmlText.tagText(entry, "updated") },
                ),
                imageUrl = feedImage(entry),
                source = source,
            )
        }
    }

    /** herald.html's feedImage, step for step: a media:thumbnail's
     *  address; else a media:content whose type is absent or an
     *  image's; else an enclosure with an image type; else a link
     *  rel=enclosure with an image type; else the item's own
     *  <image><url>; else none. */
    private fun feedImage(block: String): String? {
        for (match in THUMBNAIL_TAG.findAll(block)) {
            val url = XmlText.attr(match.value, "url")?.takeIf { it.isNotBlank() }
            if (url != null) return url
        }
        for (match in CONTENT_TAG.findAll(block)) {
            val url = XmlText.attr(match.value, "url")?.takeIf { it.isNotBlank() }
                ?: continue
            val type = XmlText.attr(match.value, "type")
            if (type == null || type.isBlank() || type.startsWith("image")) return url
        }
        for (match in ENCLOSURE_TAG.findAll(block)) {
            val url = XmlText.attr(match.value, "url")?.takeIf { it.isNotBlank() }
                ?: continue
            val type = XmlText.attr(match.value, "type") ?: ""
            if (type.startsWith("image")) return url
        }
        for (match in LINK_TAG.findAll(block)) {
            if (XmlText.attr(match.value, "rel") != "enclosure") continue
            val type = XmlText.attr(match.value, "type") ?: ""
            if (!type.startsWith("image")) continue
            val url = XmlText.attr(match.value, "href")?.takeIf { it.isNotBlank() }
            if (url != null) return url
        }
        val image = IMAGE_BLOCK.find(block)?.groupValues?.get(1)
        if (image != null) {
            val url = XmlText.tagText(image, "url")
            if (url.isNotBlank()) return url
        }
        return null
    }

    /** Cards merged across the whole shelf: newest first by the
     *  feeds' own posted times, the undated sinking last, capped
     *  at 100 — herald.html's renderNews ordering. */
    fun merge(perFeed: List<List<NewsStory>>): List<NewsStory> =
        perFeed.flatten()
            .sortedByDescending { it.dateMs ?: Long.MIN_VALUE }
            .take(100)

    /** The closed blocks between each [open] match and its
     *  [close] — FeedParser's own discipline, kept beside it. */
    private fun blocks(text: String, open: Regex, close: String): List<String> {
        val out = mutableListOf<String>()
        for (match in open.findAll(text)) {
            if (match.value.endsWith("/>")) continue
            val end = text.indexOf(close, match.range.last + 1)
            if (end < 0) continue
            out += text.substring(match.range.first, end + close.length)
        }
        return out
    }
}
