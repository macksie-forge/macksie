package com.macksie.app.iptv

import java.net.URLEncoder
import java.text.SimpleDateFormat
import java.util.Base64
import java.util.Date
import java.util.Locale
import java.util.TimeZone

/**
 * The player's pure machinery: playlist reading, address building,
 * guide unwrapping. No Android, no network — every function here is
 * proven on the JVM, and the addresses built here are the website's
 * own shapes (public/ivy.html), so the phone and the browser ask
 * the provider for exactly the same streams.
 */
object IptvParse {

    /* ------------------------------ M3U ------------------------------ */

    /** Read a playlist the way the website reads it: an #EXTINF
     *  line names the channel (the words after the last comma) and
     *  may carry group-title + tvg-logo; the next plain line is its
     *  address. [home] is the playlist's own origin, or null for a
     *  pasted/file playlist (whose lines must each pass the gate's
     *  public wall — the gate decides, the parser just names them). */
    fun parseM3u(text: String, home: String?): List<IptvChannel> {
        val out = mutableListOf<IptvChannel>()
        var name: String? = null
        var group = ""
        var logo: String? = null
        for (raw in text.split(Regex("\\r?\\n"))) {
            val line = raw.trim()
            when {
                line.startsWith("#EXTINF:") -> {
                    group = Regex("""group-title="([^"]*)"""").find(line)?.groupValues?.get(1) ?: ""
                    logo = Regex("""tvg-logo="([^"]*)"""").find(line)?.groupValues?.get(1)
                        ?.ifBlank { null }
                    name = line.substringAfterLast(',').trim().ifBlank { "·" }
                }
                line.isNotEmpty() && !line.startsWith("#") && name != null -> {
                    out += IptvChannel(
                        key = line,
                        name = name,
                        group = group,
                        url = line,
                        origin = home,
                        live = true,
                        logo = logo,
                    )
                    name = null
                    group = ""
                    logo = null
                }
            }
        }
        return out
    }

    /* --------------------------- Xtream shapes -------------------------- */

    private fun enc(value: String): String = URLEncoder.encode(value, "UTF-8")

    /** {server}/live/{user}/{pass}/{stream_id}.m3u8 */
    fun liveUrl(source: IptvSource.Xtream, streamId: String): String =
        "${source.server}/live/${enc(source.username)}/${enc(source.password)}/$streamId.m3u8"

    /** {server}/movie/{user}/{pass}/{stream_id}.{ext} */
    fun vodUrl(source: IptvSource.Xtream, streamId: String, containerExtension: String): String =
        "${source.server}/movie/${enc(source.username)}/${enc(source.password)}/$streamId.$containerExtension"

    /** {server}/series/{user}/{pass}/{episode_id}.{ext} */
    fun episodeUrl(source: IptvSource.Xtream, episodeId: String, containerExtension: String): String =
        "${source.server}/series/${enc(source.username)}/${enc(source.password)}/$episodeId.$containerExtension"

    /** The catch-up road: {server}/timeshift/{user}/{pass}/
     *  {duration-minutes}/{YYYY-MM-DD:HH-MM}/{stream_id}.m3u8, the
     *  provider's own format. The start is read from the listing's
     *  own start string when the provider gave one (its clock, not
     *  ours); otherwise the listing's timestamp, in UTC. */
    fun timeshiftUrl(
        source: IptvSource.Xtream,
        streamId: String,
        listing: EpgListing,
        startText: String?,
    ): String {
        val minutes = ((listing.endSec - listing.startSec) / 60).coerceAtLeast(1)
        val stamp = if (!startText.isNullOrBlank() && startText.length >= 16) {
            // "2026-11-29 14:00:00" -> "2026-11-29:14-00"
            startText.substring(0, 10) + ":" +
                startText.substring(11, 13) + "-" + startText.substring(14, 16)
        } else {
            val format = SimpleDateFormat("yyyy-MM-dd:HH-mm", Locale.US)
            format.timeZone = TimeZone.getTimeZone("UTC")
            format.format(Date(listing.startSec * 1000))
        }
        return "${source.server}/timeshift/${enc(source.username)}/${enc(source.password)}/$minutes/$stamp/$streamId.m3u8"
    }

    /** The entered server's origin (scheme + host + port), the
     *  "home" the gate trusts as entered. Null when the address
     *  does not read as one. */
    fun originOf(address: String): String? {
        val trimmed = address.trim()
        val schemeEnd = trimmed.indexOf("://")
        if (schemeEnd <= 0) return null
        val rest = trimmed.substring(schemeEnd + 3)
        val authority = rest.split('/').firstOrNull()?.ifBlank { null } ?: return null
        if (authority.contains('@')) return null
        return trimmed.substring(0, schemeEnd + 3) + authority
    }

    /* ------------------------------- Guide ------------------------------ */

    /** Xtream wraps guide words in base64; unwrap them here. A
     *  value that is not base64 (some providers send plain words)
     *  is kept as it stands. */
    fun unwrapWords(value: String): String {
        if (value.isBlank()) return ""
        return runCatching {
            String(Base64.getDecoder().decode(value), Charsets.UTF_8)
        }.getOrDefault(value)
    }
}
