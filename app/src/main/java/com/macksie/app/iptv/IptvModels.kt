package com.macksie.app.iptv

/**
 * The Channels (completion item (b)): a bring-your-own IPTV player
 * inside the Ivy, a full player by the founder's word — live,
 * films, series, the guide, catch-up, favourites, and a DVR.
 *
 * The law is the website's law, unchanged: the member brings their
 * OWN source (an Xtream login or an M3U playlist); the codes travel
 * only in POST bodies to the entrance's gate, are never stored by
 * the entrance, never logged, and never appear in a served address
 * — playback runs through the gate's short-lived tokens. The
 * founder's own catalog is never preloaded: nobody's channels are
 * here until they bring their own. What the app keeps, it keeps in
 * the member's own keeping: on this device, and — for a member —
 * mirrored to their own home Core's account record, so one login
 * finds their channels standing on every surface.
 */

/** A source the member brought. Mirrors the entrance's cleanSource
 *  shape exactly (iptv.js): xtream carries its codes in their own
 *  fields, never inside the address; m3u-text is a pasted playlist
 *  whose text lives only on the device that pasted it. */
sealed interface IptvSource {
    data class Xtream(
        val server: String,
        val username: String,
        val password: String,
    ) : IptvSource

    data class M3u(val url: String) : IptvSource

    data object M3uText : IptvSource
}

/** One playable thing. [key] is the favourite key (live/<id>,
 *  vod/<id>, series/<id>, ep/<id>, or an m3u address); [url] is the
 *  provider address the gate will be asked to token — it is built
 *  here, on the device, and travels only in a POST body. */
data class IptvChannel(
    val key: String,
    val name: String,
    val group: String,
    val url: String,
    val origin: String?,
    val live: Boolean,
    val logo: String? = null,
)

data class IptvCategory(val id: String, val name: String)

/** One programme in the guide. Titles arrive base64-wrapped in the
 *  Xtream protocol and are unwrapped on the device. [archive] is
 *  the provider's own catch-up flag. */
data class EpgListing(
    val title: String,
    val description: String,
    val startSec: Long,
    val endSec: Long,
    val nowPlaying: Boolean,
    val archive: Boolean,
)

/** A series, opened: its episodes by season. */
data class IptvEpisode(
    val id: String,
    val title: String,
    val season: Int,
    val episodeNum: Int,
    val containerExtension: String,
    val durationSec: Int?,
)

/** The whole keeping, as it stands on the device and (for members)
 *  on their Core: one source, the pasted text when the source is a
 *  paste, and the favourite keys. */
data class IptvKeeping(
    val source: IptvSource? = null,
    val pastedText: String = "",
    val favorites: Set<String> = emptySet(),
)
