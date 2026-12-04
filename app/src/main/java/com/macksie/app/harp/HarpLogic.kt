package com.macksie.app.harp

import org.json.JSONObject
import java.net.URLEncoder

/**
 * Harp's pure heart (Run #4, Lane 2): the small rules the screen and
 * the repository share with the desktop HarpPage, kept free of
 * Android so they can be pinned by plain unit tests.
 */
object HarpLogic {

    /** The stable playback/download key for a Podcast Index episode,
     *  the same shape the desktop builds: `pi:{feed_id}:{episode_id}`. */
    fun episodeKey(feedId: Long, episodeId: Long): String = "pi:$feedId:$episodeId"

    /** Where to resume, in seconds: the desktop's rule — nothing is
     *  resumed when the thing is finished, or when less than five
     *  seconds were ever heard. */
    fun resumeSeconds(playback: HarpPlayback?): Long {
        if (playback == null || playback.finished) return 0
        return if (playback.positionSeconds > 5) playback.positionSeconds else 0
    }

    /** Speed as the Core stores it: ×1000, and the Core's own bounds
     *  are 0.25× to 4× — clamp here so the app never asks for a speed
     *  the Core will refuse. */
    fun speedMilli(speed: Float): Int =
        (speed * 1000).toInt().coerceIn(250, 4000)

    fun speedFloat(speedMilli: Int): Float =
        (speedMilli.coerceIn(250, 4000)) / 1000f

    /** Download progress as a whole percent, or null when the total
     *  is not known yet (the screen then shows the state in words). */
    fun downloadPercent(download: HarpDownload): Int? {
        val total = download.bytesTotal ?: return null
        if (total <= 0) return null
        return ((download.bytesDownloaded * 100) / total).toInt().coerceIn(0, 100)
    }

    /** One line for a download, in plain words. */
    fun downloadLine(download: HarpDownload): String {
        val percent = downloadPercent(download)
        val base = when (download.state) {
            "queued" -> "Waiting to download"
            "downloading" -> if (percent != null) "Downloading — $percent%" else "Downloading"
            "done" -> "Downloaded — on this Core"
            "failed" -> "Download did not finish"
            else -> download.state
        }
        return if (download.error != null) "$base · ${download.error}" else base
    }

    /** The Core's daily pacing answer, in the plain words the screen
     *  shows. The Core refuses a download past the day's trickle cap
     *  with a 429 before anything moves; that refusal is a pacing
     *  law, not an error to hide. */
    fun isTrickleCapMessage(message: String?): Boolean =
        message != null && message.contains("pacing limit", ignoreCase = true)

    const val TRICKLE_CAP_WORDS: String =
        "Today's download pacing limit is reached. Downloads resume tomorrow — " +
            "the trickle is the kingdom's pacing law, not a tier."

    /** A playlist reorder is the same tracks in a new order — the
     *  Core refuses anything else, so the screen checks first and
     *  says so in words instead of sending a doomed ask. */
    fun isTrueReorder(current: List<String>, wanted: List<String>): Boolean =
        current.sorted() == wanted.sorted()

    /** Move one track one step in a playlist order (the screen's
     *  up/down buttons); an edge move changes nothing. */
    fun moved(trackIds: List<String>, index: Int, delta: Int): List<String> {
        val target = index + delta
        if (index !in trackIds.indices || target !in trackIds.indices) return trackIds
        val copy = trackIds.toMutableList()
        val item = copy.removeAt(index)
        copy.add(target, item)
        return copy
    }

    /** The Core's own limit for a track title: 1 to 256 bytes
     *  (core/src/harp.rs, MAX_TITLE_BYTES) — bytes, not letters, so
     *  a title in wide letters fills up sooner. */
    const val MAX_TRACK_TITLE_BYTES: Int = 256

    /** A track title cleaned the way the edit road sends it, or null
     *  when the Core would refuse it: blank, or over its byte limit.
     *  The screen checks first and says so in words instead of
     *  sending a doomed ask. */
    fun cleanedTrackTitle(raw: String): String? {
        val title = raw.trim()
        if (title.isEmpty()) return null
        if (title.toByteArray(Charsets.UTF_8).size > MAX_TRACK_TITLE_BYTES) return null
        return title
    }

    /** The PATCH body for a track edit: only the field being changed
     *  rides along — a field left out is one the Core leaves as it
     *  stands. The app edits the title. The Core's road also accepts
     *  audio_ref, kind and duration_seconds, but those are facts
     *  about the audio file, not words a member renames, and it
     *  carries no artist or album at all, so they stay out. */
    fun buildUpdateTrackBody(title: String): JSONObject =
        JSONObject().put("title", title.trim())

    /** One track's own road on the Core, its id encoded the way the
     *  repository encodes every id it sends. */
    fun trackPath(trackId: String): String =
        "/api/v1/harp/tracks/${URLEncoder.encode(trackId, "UTF-8")}"

    /** The shelf after a rename: the Core's re-signed answer stands
     *  exactly where the old track stood, and every other track is
     *  untouched. A track that is not on the shelf changes nothing. */
    fun withRenamedTrack(tracks: List<HarpTrack>, updated: HarpTrack): List<HarpTrack> =
        tracks.map { if (it.trackId == updated.trackId) updated else it }

    /** The playlists after a rename: a playlist holding the track
     *  shows its new title in the same place in its order; a
     *  playlist without it is returned as it stands. */
    fun withRenamedTrackInPlaylists(
        playlists: List<HarpPlaylist>,
        updated: HarpTrack,
    ): List<HarpPlaylist> =
        playlists.map { playlist ->
            if (playlist.tracks.any { it.trackId == updated.trackId }) {
                playlist.copy(tracks = withRenamedTrack(playlist.tracks, updated))
            } else {
                playlist
            }
        }

    /** The now-playing title after a rename: it follows the rename
     *  only when the renamed track is the one playing now. Music
     *  plays under its track id; a podcast plays under its episode
     *  key, which never equals a track id, so it is never renamed. */
    fun renamedPlayingTitle(
        playingKey: String?,
        playingTitle: String?,
        updated: HarpTrack,
    ): String? =
        if (playingKey != null && playingKey == updated.trackId) updated.title else playingTitle

    /** The Vault file id a music track points at, or null when the
     *  track points somewhere else (the desktop says the same: open
     *  it from its original source). */
    fun vaultFileId(audioRef: String): String? =
        audioRef.removePrefix("vault/").takeIf { it != audioRef && it.isNotBlank() }
}
