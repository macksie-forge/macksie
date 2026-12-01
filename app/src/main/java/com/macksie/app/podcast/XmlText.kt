package com.macksie.app.podcast

/**
 * Small XML text helpers for the Podcast Room's tolerant feed
 * reading. Feeds in the wild are not well-formed documents so much
 * as habits; these helpers take text out of them without ever
 * throwing — a feed that yields nothing is an empty shelf, not a
 * crash. Pure Kotlin: the same code runs in the app and in the
 * unit suites.
 */
object XmlText {

    private val CDATA = Regex("<!\\[CDATA\\[(.*?)]]>", RegexOption.DOT_MATCHES_ALL)
    private val TAG = Regex("<[^>]*>")

    /** The text of the first `<tag …>…</tag>` in [block], CDATA
     *  unwrapped and entities unescaped; "" when absent. */
    fun tagText(block: String, tag: String): String {
        val match = Regex(
            "<" + Regex.escape(tag) + "(?:\\s[^>]*)?>(.*?)</" + Regex.escape(tag) + ">",
            RegexOption.DOT_MATCHES_ALL,
        ).find(block) ?: return ""
        return unwrap(match.groupValues[1]).trim()
    }

    /** An attribute's value from a single tag's text, or null. */
    fun attr(tagText: String, name: String): String? {
        val match = Regex(
            "\\b" + Regex.escape(name) + "\\s*=\\s*\"([^\"]*)\"" +
                "|\\b" + Regex.escape(name) + "\\s*=\\s*'([^']*)'",
        ).find(tagText) ?: return null
        val raw = match.groupValues[1].ifEmpty { match.groupValues[2] }
        return unescape(raw)
    }

    /** CDATA unwrapped; anything else returned as-is. */
    fun unwrap(raw: String): String {
        val cdata = CDATA.find(raw.trim())
        return if (cdata != null) cdata.groupValues[1] else unescape(raw)
    }

    /** Tags removed, entities unescaped, whitespace folded — the
     *  way the website's room shows a feed's descriptions. */
    fun stripTags(raw: String): String =
        unescape(TAG.replace(raw, ""))
            .replace(Regex("\\s+"), " ")
            .trim()

    /** XML entities back to the characters they name. `&amp;` is
     *  undone LAST, so an escaped escape stays escaped one level. */
    fun unescape(text: String): String {
        var out = text
        out = Regex("&#x([0-9a-fA-F]+);").replace(out) { m ->
            runCatching { m.groupValues[1].toInt(16).toChar().toString() }.getOrDefault("")
        }
        out = Regex("&#(\\d+);").replace(out) { m ->
            runCatching { m.groupValues[1].toInt().toChar().toString() }.getOrDefault("")
        }
        out = out
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&quot;", "\"")
            .replace("&apos;", "'")
            .replace("&nbsp;", " ")
        return out.replace("&amp;", "&")
    }

    /** A value made safe to sit inside a double-quoted attribute. */
    fun escapeAttr(text: String): String = text
        .replace("&", "&amp;")
        .replace("<", "&lt;")
        .replace(">", "&gt;")
        .replace("\"", "&quot;")
}
