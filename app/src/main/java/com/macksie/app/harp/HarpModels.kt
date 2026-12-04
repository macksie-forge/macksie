package com.macksie.app.harp

import org.json.JSONArray
import org.json.JSONObject

/**
 * Harp's shapes, in the Core's own words (core/src/harp.rs and
 * core/src/routes/harp.rs). Tracks, saved shows, playback state,
 * downloads and playlists are snake_case on the wire; the Podcast
 * Index answers the discover/episodes roads hand back are camelCase,
 * exactly as the Core passes them through.
 */

data class HarpTrack(
    val trackId: String,
    val title: String,
    val audioRef: String,
    val kind: String,
    val durationSeconds: Long,
    val creatorIdentity: String,
    val valueBlockId: String?,
    val createdAtUnix: Long,
) {
    companion object {
        fun parse(json: JSONObject): HarpTrack = HarpTrack(
            trackId = json.optString("track_id"),
            title = json.optString("title"),
            audioRef = json.optString("audio_ref"),
            kind = json.optString("kind"),
            durationSeconds = json.optLong("duration_seconds"),
            creatorIdentity = json.optString("creator_identity"),
            valueBlockId = if (json.isNull("value_block_id")) null else json.optString("value_block_id").takeIf { it.isNotBlank() },
            createdAtUnix = json.optLong("created_at_unix"),
        )

        fun parseList(array: JSONArray): List<HarpTrack> =
            (0 until array.length()).mapNotNull { array.optJSONObject(it) }.map { parse(it) }
    }
}

data class HarpPlaylist(
    val playlistId: String,
    val ownerIdentity: String,
    val name: String,
    val trackIds: List<String>,
    val tracks: List<HarpTrack>,
    val unresolvedTrackIds: List<String>,
    val createdAtUnix: Long,
    val updatedAtUnix: Long,
) {
    companion object {
        fun parse(json: JSONObject): HarpPlaylist = HarpPlaylist(
            playlistId = json.optString("playlist_id"),
            ownerIdentity = json.optString("owner_identity"),
            name = json.optString("name"),
            trackIds = stringList(json.optJSONArray("track_ids")),
            tracks = json.optJSONArray("tracks")?.let { HarpTrack.parseList(it) } ?: emptyList(),
            unresolvedTrackIds = stringList(json.optJSONArray("unresolved_track_ids")),
            createdAtUnix = json.optLong("created_at_unix"),
            updatedAtUnix = json.optLong("updated_at_unix"),
        )

        fun parseList(array: JSONArray): List<HarpPlaylist> =
            (0 until array.length()).mapNotNull { array.optJSONObject(it) }.map { parse(it) }
    }
}

data class HarpSavedShow(
    val feedId: Long,
    val title: String,
    val author: String,
    val description: String,
    val image: String?,
    val feedUrl: String,
    val savedAtUnix: Long,
) {
    companion object {
        fun parse(json: JSONObject): HarpSavedShow = HarpSavedShow(
            feedId = json.optLong("feed_id"),
            title = json.optString("title"),
            author = json.optString("author"),
            description = json.optString("description"),
            image = if (json.isNull("image")) null else json.optString("image").takeIf { it.isNotBlank() },
            feedUrl = json.optString("feed_url"),
            savedAtUnix = json.optLong("saved_at_unix"),
        )

        fun parseList(array: JSONArray): List<HarpSavedShow> =
            (0 until array.length()).mapNotNull { array.optJSONObject(it) }.map { parse(it) }
    }
}

data class HarpPlayback(
    val episodeKey: String,
    val positionSeconds: Long,
    val durationSeconds: Long,
    val finished: Boolean,
    val speedMilli: Int,
) {
    companion object {
        /** The Core answers `null` when nothing is saved for a key. */
        fun parseOrNull(text: String): HarpPlayback? {
            val trimmed = text.trim()
            if (trimmed.isEmpty() || trimmed == "null") return null
            return parse(JSONObject(trimmed))
        }

        fun parse(json: JSONObject): HarpPlayback = HarpPlayback(
            episodeKey = json.optString("episode_key"),
            positionSeconds = json.optLong("position_seconds"),
            durationSeconds = json.optLong("duration_seconds"),
            finished = json.optBoolean("finished"),
            speedMilli = if (json.has("speed_milli")) json.optInt("speed_milli", 1000) else 1000,
        )
    }
}

data class HarpDownload(
    val downloadId: String,
    val episodeKey: String,
    val title: String,
    val state: String,
    val bytesDownloaded: Long,
    val bytesTotal: Long?,
    val error: String?,
) {
    companion object {
        fun parse(json: JSONObject): HarpDownload = HarpDownload(
            downloadId = json.optString("download_id"),
            episodeKey = json.optString("episode_key"),
            title = json.optString("title"),
            state = json.optString("state"),
            bytesDownloaded = json.optLong("bytes_downloaded"),
            bytesTotal = if (json.isNull("bytes_total")) null else json.optLong("bytes_total"),
            error = if (json.isNull("error")) null else json.optString("error").takeIf { it.isNotBlank() },
        )

        fun parseList(array: JSONArray): List<HarpDownload> =
            (0 until array.length()).mapNotNull { array.optJSONObject(it) }.map { parse(it) }
    }
}

/** A Podcast Index feed, as the Core's discover road returns it. */
data class HarpFeed(
    val id: Long,
    val title: String,
    val author: String,
    val description: String,
    val image: String?,
    val url: String,
    val episodeCount: Long,
) {
    companion object {
        fun parse(json: JSONObject): HarpFeed = HarpFeed(
            id = json.optLong("id"),
            title = json.optString("title"),
            author = json.optString("author"),
            description = json.optString("description"),
            image = listOf("artwork", "image")
                .firstNotNullOfOrNull { key ->
                    if (json.isNull(key)) null else json.optString(key).takeIf { it.isNotBlank() }
                },
            url = json.optString("url"),
            episodeCount = json.optLong("episodeCount"),
        )

        fun parseList(array: JSONArray): List<HarpFeed> =
            (0 until array.length()).mapNotNull { array.optJSONObject(it) }.map { parse(it) }
    }
}

/** A Podcast Index episode, as the Core's episodes road returns it. */
data class HarpEpisode(
    val id: Long,
    val title: String,
    val description: String,
    val enclosureUrl: String,
    val datePublished: Long,
    val durationSeconds: Long,
) {
    companion object {
        fun parse(json: JSONObject): HarpEpisode = HarpEpisode(
            id = json.optLong("id"),
            title = json.optString("title"),
            description = json.optString("description"),
            enclosureUrl = json.optString("enclosureUrl"),
            datePublished = json.optLong("datePublished"),
            durationSeconds = json.optLong("duration"),
        )

        fun parseList(array: JSONArray): List<HarpEpisode> =
            (0 until array.length()).mapNotNull { array.optJSONObject(it) }.map { parse(it) }
    }
}

internal fun stringList(array: JSONArray?): List<String> {
    if (array == null) return emptyList()
    return (0 until array.length()).mapNotNull { array.optString(it).takeIf { s -> s.isNotBlank() } }
}
