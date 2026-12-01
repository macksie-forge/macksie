package com.macksie.app.podcast

/** One voice on the Podcast Room's shelf: a feed address, and the
 *  name the feed gives itself once read (blank until then). The
 *  shelf is a file the user owns — the entrance never sees the
 *  list, only one feed address at a time (rss.js's own law). */
data class ShelfFeed(
    val url: String,
    val title: String = "",
)

/**
 * OPML in and out, in the website room's exact shape, so a shelf
 * carried from the website stands on the phone unchanged and the
 * other way around. Out: the "Macksie Podcast Shelf" document.
 * In: every outline carrying an xmlUrl, deduplicated by address.
 */
object Opml {

    fun build(feeds: List<ShelfFeed>): String {
        val rows = feeds.joinToString("\n") { feed ->
            val name = XmlText.escapeAttr(feed.title.ifBlank { feed.url })
            "    <outline type=\"rss\" text=\"$name\" title=\"$name\" " +
                "xmlUrl=\"${XmlText.escapeAttr(feed.url)}\"/>"
        }
        return "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n" +
            "<opml version=\"1.0\">\n" +
            "  <head><title>Macksie Podcast Shelf</title></head>\n" +
            "  <body>\n" +
            (if (rows.isEmpty()) "" else "$rows\n") +
            "  </body>\n" +
            "</opml>\n"
    }

    fun parse(text: String): List<ShelfFeed> {
        val out = mutableListOf<ShelfFeed>()
        val seen = mutableSetOf<String>()
        for (match in Regex("<outline\\b[^>]*>").findAll(text)) {
            val url = XmlText.attr(match.value, "xmlUrl")?.takeIf { it.isNotBlank() }
                ?: continue
            if (!seen.add(url)) continue
            val title = XmlText.attr(match.value, "text")
                ?: XmlText.attr(match.value, "title")
                ?: ""
            out += ShelfFeed(url = url, title = title)
        }
        return out
    }
}
