package com.macksie.app.harp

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

    /** The Vault file id a music track points at, or null when the
     *  track points somewhere else (the desktop says the same: open
     *  it from its original source). */
    fun vaultFileId(audioRef: String): String? =
        audioRef.removePrefix("vault/").takeIf { it != audioRef && it.isNotBlank() }
}
