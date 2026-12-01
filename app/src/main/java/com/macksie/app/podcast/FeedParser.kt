package com.macksie.app.podcast

import java.time.LocalDateTime
import java.time.OffsetDateTime
import java.time.ZoneOffset
import java.time.ZonedDateTime
import java.time.format.DateTimeFormatter
import java.util.Locale

/** One episode on a feed: the words are the show's own. [dateMs]
 *  is the feed's own date for the episode, never invented; null
 *  when the feed names none. */
data class PodcastEpisode(
    val title: String,
    val dateMs: Long?,
    val description: String,
    val audioUrl: String,
)

/** A feed read whole: its own title for itself, and its episodes,
 *  newest first by the feed's own dates (an undated episode sinks
 *  below every dated one — the website room's own ordering). */
data class ParsedFeed(
    val title: String,
    val episodes: List<PodcastEpisode>,
)

/**
 * The Podcast Room's feed reading, mirroring the website room
 * (entrance public/podcast.html) exactly: an RSS channel's items
 * or an Atom feed's entries; only episodes carrying an enclosure
 * (a thing that can be heard) are shelved; descriptions are shown
 * tag-free and capped at 240 characters; Atom entries carry no
 * description, as on the website. Tolerant by design — podcast
 * feeds are habits, not contracts — and pure, so the suites can
 * pin the behaviour.
 */
object FeedParser {

    private val ITEM_OPEN = Regex("<item(?:\\s[^>]*)?>")
    private val ENTRY_OPEN = Regex("<entry(?:\\s[^>]*)?>")
    private val LINK_TAG = Regex("<link\\b[^>]*>")
    private val ENCLOSURE_TAG = Regex("<enclosure\\b[^>]*>")

    fun parse(xml: String): ParsedFeed {
        val text = xml.removePrefix("\uFEFF")
        return if (text.contains("<channel")) parseRss(text) else parseAtom(text)
    }

    private fun parseRss(text: String): ParsedFeed {
        val firstItem = ITEM_OPEN.find(text)?.range?.first ?: text.length
        val channelHead = text.substring(0, firstItem)
        val title = XmlText.tagText(channelHead, "title")
        val episodes = blocks(text, ITEM_OPEN, "</item>").mapNotNull { item ->
            val enclosure = ENCLOSURE_TAG.find(item)?.value ?: return@mapNotNull null
            val audio = XmlText.attr(enclosure, "url")?.takeIf { it.isNotBlank() }
                ?: return@mapNotNull null
            PodcastEpisode(
                title = XmlText.tagText(item, "title").ifBlank { "Untitled" },
                dateMs = parseDateMs(
                    XmlText.tagText(item, "pubDate").ifBlank { XmlText.tagText(item, "dc:date") },
                ),
                description = XmlText.stripTags(XmlText.tagText(item, "description")).take(240),
                audioUrl = audio,
            )
        }
        return ParsedFeed(title = title, episodes = newestFirst(episodes))
    }

    private fun parseAtom(text: String): ParsedFeed {
        val firstEntry = ENTRY_OPEN.find(text)?.range?.first ?: text.length
        val feedHead = text.substring(0, firstEntry)
        val title = XmlText.tagText(feedHead, "title")
        val episodes = blocks(text, ENTRY_OPEN, "</entry>").mapNotNull { entry ->
            val links = LINK_TAG.findAll(entry).map { it.value }.toList()
            val chosen = links.firstOrNull { XmlText.attr(it, "rel") == "enclosure" }
                ?: links.firstOrNull()
            val audio = chosen?.let { XmlText.attr(it, "href") }?.takeIf { it.isNotBlank() }
                ?: return@mapNotNull null
            PodcastEpisode(
                title = XmlText.tagText(entry, "title").ifBlank { "Untitled" },
                dateMs = parseDateMs(
                    XmlText.tagText(entry, "published")
                        .ifBlank { XmlText.tagText(entry, "updated") },
                ),
                description = "",
                audioUrl = audio,
            )
        }
        return ParsedFeed(title = title, episodes = newestFirst(episodes))
    }

    /** The closed blocks between each [open] match and its
     *  [close] — self-closed or unclosed blocks yield nothing. */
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

    private fun newestFirst(episodes: List<PodcastEpisode>): List<PodcastEpisode> =
        episodes.sortedByDescending { it.dateMs ?: 0L }

    /**
     * A feed date in any of the dialects feeds actually speak:
     * RFC 1123 (the RSS habit), ISO 8601 with an offset (the Atom
     * habit), and the common near-misses. Null when none of them
     * read it — an undated episode is honest, a guessed date is
     * not.
     */
    fun parseDateMs(raw: String): Long? {
        val s = raw.trim()
        if (s.isEmpty()) return null
        runCatching {
            return ZonedDateTime.parse(s, DateTimeFormatter.RFC_1123_DATE_TIME)
                .toInstant().toEpochMilli()
        }
        runCatching { return OffsetDateTime.parse(s).toInstant().toEpochMilli() }
        runCatching {
            return LocalDateTime.parse(s).toInstant(ZoneOffset.UTC).toEpochMilli()
        }
        val zonedPatterns = listOf(
            "EEE, dd MMM yyyy HH:mm:ss Z",
            "EEE, dd MMM yyyy HH:mm:ss z",
            "dd MMM yyyy HH:mm:ss Z",
            "EEE, dd MMM yy HH:mm:ss Z",
        )
        for (pattern in zonedPatterns) {
            runCatching {
                return ZonedDateTime.parse(s, DateTimeFormatter.ofPattern(pattern, Locale.ENGLISH))
                    .toInstant().toEpochMilli()
            }
        }
        runCatching {
            return LocalDateTime.parse(
                s,
                DateTimeFormatter.ofPattern("EEE, dd MMM yyyy HH:mm:ss", Locale.ENGLISH),
            ).toInstant(ZoneOffset.UTC).toEpochMilli()
        }
        // Some feeds name the wrong weekday; the date itself is
        // the truth they mean. Read it again with the weekday set
        // aside before giving up.
        val bare = s.replace(Regex("^[A-Za-z]{3,9},\\s*"), "")
        if (bare != s) {
            for (pattern in listOf("dd MMM yyyy HH:mm:ss Z", "dd MMM yyyy HH:mm:ss z")) {
                runCatching {
                    return ZonedDateTime.parse(
                        bare,
                        DateTimeFormatter.ofPattern(pattern, Locale.ENGLISH),
                    ).toInstant().toEpochMilli()
                }
            }
            runCatching {
                return LocalDateTime.parse(
                    bare,
                    DateTimeFormatter.ofPattern("dd MMM yyyy HH:mm:ss", Locale.ENGLISH),
                ).toInstant(ZoneOffset.UTC).toEpochMilli()
            }
        }
        return null
    }
}
