package com.macksie.app.iptv

import java.net.URI

/**
 * The DVR's reading of an HLS playlist (completion item (b)).
 * Pure and JVM-proven: the recorder polls a media playlist through
 * the gate's token address and appends each fresh segment, in
 * order, to one .ts file.
 *
 * The honesty law: a playlist whose segments are keyed
 * (#EXT-X-KEY with a real method) is a protected stream. The
 * player can watch it — the recorder cannot keep it, and says so
 * plainly rather than writing a file of noise.
 */
sealed interface HlsPlaylist {
    /** A master playlist: variant media playlists, best first as
     *  listed. The recorder takes the first it can read. */
    data class Master(val variantUrls: List<String>) : HlsPlaylist

    data class Media(
        val segments: List<String>,
        val endList: Boolean,
        val encrypted: Boolean,
        val targetDurationSec: Double,
        /** EXT-X-MEDIA-SEQUENCE of the first segment, when the
         *  playlist carries one (live television usually does):
         *  the stable identity of a segment across polls, immune
         *  to the gate re-minting a token address. */
        val mediaSequence: Long = 0,
        val hasSequence: Boolean = false,
    ) : HlsPlaylist
}

fun parseHls(text: String, baseUrl: String): HlsPlaylist {
    val base = URI(baseUrl)
    val variants = mutableListOf<String>()
    val segments = mutableListOf<String>()
    var endList = false
    var encrypted = false
    var target = 5.0
    var sequence = 0L
    var hasSequence = false
    var expectVariant = false
    for (raw in text.split(Regex("\\r?\\n"))) {
        val line = raw.trim()
        when {
            line.startsWith("#EXT-X-STREAM-INF") -> expectVariant = true
            line.startsWith("#EXT-X-TARGETDURATION:") ->
                target = line.substringAfter(':').toDoubleOrNull() ?: target
            line.startsWith("#EXT-X-MEDIA-SEQUENCE:") -> {
                sequence = line.substringAfter(':').toLongOrNull() ?: sequence
                hasSequence = true
            }
            line.startsWith("#EXT-X-KEY:") -> {
                val method = Regex("""METHOD=([^,]+)""").find(line)
                    ?.groupValues?.get(1) ?: ""
                if (method.isNotEmpty() && method != "NONE") encrypted = true
            }
            line == "#EXT-X-ENDLIST" -> endList = true
            line.isNotEmpty() && !line.startsWith("#") -> {
                val resolved = base.resolve(line).toString()
                if (expectVariant) {
                    variants += resolved
                    expectVariant = false
                } else {
                    segments += resolved
                }
            }
        }
    }
    return if (variants.isNotEmpty()) {
        HlsPlaylist.Master(variants)
    } else {
        HlsPlaylist.Media(
            segments = segments,
            endList = endList,
            encrypted = encrypted,
            targetDurationSec = target,
            mediaSequence = sequence,
            hasSequence = hasSequence,
        )
    }
}

/** Which segments of a sliding playlist are new, in order. The
 *  window slides under a live recording. Identity is the
 *  segment's sequence number when the playlist carries
 *  EXT-X-MEDIA-SEQUENCE (the gate caches its token per upstream
 *  address, but a token can age out mid-recording and be
 *  re-minted — the number does not move); without one, identity
 *  is the segment's address itself. */
class SegmentTracker(private val cap: Int = 8192) {
    private val seen = LinkedHashSet<String>()

    fun fresh(media: HlsPlaylist.Media): List<String> {
        val out = mutableListOf<String>()
        media.segments.forEachIndexed { index, segment ->
            val identity =
                if (media.hasSequence) "seq:${media.mediaSequence + index}" else segment
            if (seen.add(identity)) out += segment
        }
        while (seen.size > cap) {
            val iterator = seen.iterator()
            if (!iterator.hasNext()) break
            iterator.next()
            iterator.remove()
        }
        return out
    }
}
