package com.macksie.app.harp

import org.json.JSONArray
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

    // -- Creating a podcast of your own (Run #6) ----------------------

    /** The Core's road for the member's own shows, list and create
     *  alike (core/src/routes/harp.rs). */
    const val MY_SHOWS_PATH: String = "/api/v1/harp/my-shows"

    /** One of the member's own shows' episode road. */
    fun myShowEpisodesPath(showId: String): String =
        "/api/v1/harp/my-shows/${URLEncoder.encode(showId, "UTF-8")}/episodes"

    /** Where a created show's hosted feed lives on this Core — the
     *  address podcast apps subscribe to. The feed road itself is
     *  public by nature (a feed only works if apps can fetch it);
     *  the screen shows this address so the member can share it. */
    fun showFeedPath(showId: String): String =
        "/api/v1/harp/shows/${URLEncoder.encode(showId, "UTF-8")}/feed.xml"

    /** The Core's own limit for a show title and a show author:
     *  the same 1 to 256 bytes as a track title
     *  (core/src/harp.rs, require_label with MAX_TITLE_BYTES). */
    fun cleanedShowTitle(raw: String): String? = cleanedTrackTitle(raw)

    fun cleanedShowAuthor(raw: String): String? = cleanedTrackTitle(raw)

    /** The Core's own limit for a show description and an episode
     *  description: at most 4000 bytes (core/src/harp.rs,
     *  create_show). A show's description must say something; an
     *  episode's may be left empty, so the two clean differently. */
    const val MAX_SHOW_DESCRIPTION_BYTES: Int = 4000

    fun cleanedShowDescription(raw: String): String? {
        val description = raw.trim()
        if (description.isEmpty()) return null
        if (description.toByteArray(Charsets.UTF_8).size > MAX_SHOW_DESCRIPTION_BYTES) return null
        return description
    }

    fun cleanedEpisodeDescription(raw: String): String? {
        val description = raw.trim()
        if (description.toByteArray(Charsets.UTF_8).size > MAX_SHOW_DESCRIPTION_BYTES) return null
        return description
    }

    /** The Core's own limit for a show's language tag: a tag like
     *  en or en-us, 1 to 35 bytes (core/src/harp.rs, create_show).
     *  A blank field means the house default, en — the desktop
     *  sends the same. */
    const val MAX_LANGUAGE_BYTES: Int = 35

    fun cleanedShowLanguage(raw: String): String? {
        val language = raw.trim()
        if (language.isEmpty()) return "en"
        if (language.toByteArray(Charsets.UTF_8).size > MAX_LANGUAGE_BYTES) return null
        return language
    }

    /** The Core allows a show at most 10 categories
     *  (core/src/harp.rs, create_show). The form takes them comma
     *  separated, the way the desktop's form does. */
    const val MAX_SHOW_CATEGORIES: Int = 10

    fun parsedShowCategories(raw: String): List<String> =
        raw.split(",").map { it.trim() }.filter { it.isNotBlank() }

    /** The create-a-show body, in the Core's own field names
     *  (core/src/routes/harp.rs, CreateShowRequest). Artwork is
     *  left out: on the desktop it names a Vault image picked from
     *  a list, and this app has no Vault image picker yet — a show
     *  without artwork is a whole show, so the field stays null
     *  rather than the app inventing one. */
    fun buildCreateShowBody(
        title: String,
        description: String,
        author: String,
        language: String,
        categories: List<String>,
    ): JSONObject = JSONObject()
        .put("title", title)
        .put("description", description)
        .put("author", author)
        .put("language", language)
        .put("categories", JSONArray(categories))
        .put("artwork_file_id", JSONObject.NULL)

    /** An episode title follows the same rule as every Harp
     *  label: 1 to 256 bytes (core/src/harp.rs,
     *  add_created_episode). */
    fun cleanedEpisodeTitle(raw: String): String? = cleanedTrackTitle(raw)

    /** The add-an-episode body, in the Core's own field names
     *  (core/src/routes/harp.rs, AddEpisodeRequest). The audio
     *  rides by Vault file id — the bytes themselves went up
     *  through the Vault's own road first. */
    fun buildAddEpisodeBody(
        title: String,
        description: String,
        audioFileId: String,
        durationSeconds: Long,
    ): JSONObject = JSONObject()
        .put("title", title)
        .put("description", description)
        .put("audio_file_id", audioFileId)
        .put("duration_seconds", durationSeconds)

    /** The Vault's own road for a file's bytes, on the local door
     *  (core/src/routes/sanctuary.rs, POST /api/v1/files): the
     *  bytes ride as base64 in a JSON body, and the answer is the
     *  stored file's catalog entry. */
    const val VAULT_FILES_PATH: String = "/api/v1/files"

    fun buildVaultUploadBody(fileName: String, contentType: String, contentBase64: String): JSONObject =
        JSONObject()
            .put("file_name", fileName)
            .put("content_type", contentType)
            .put("content_base64", contentBase64)

    /** The Vault's own size limit for one file: 50 MiB
     *  (core/src/files.rs, MAX_FILE_BYTES — "File exceeds the
     *  50 MiB Vault limit"). An episode's audio rests in the
     *  Vault, so the limit is the episode's limit too. The screen
     *  checks a picked file's size first and says so in words
     *  instead of sending an upload the Core must refuse; the
     *  Core still checks, and its refusal arrives in its own
     *  words like every other. */
    const val MAX_VAULT_FILE_BYTES: Long = 50L * 1024 * 1024

    const val EPISODE_AUDIO_TOO_LARGE_WORDS: String =
        "That audio file is bigger than the Vault's 50 MB limit for one file, " +
            "so it cannot be an episode as it stands. Pick a smaller file, " +
            "or save the recording as a smaller file first."

    fun episodeAudioTooLarge(sizeBytes: Long): Boolean =
        sizeBytes > MAX_VAULT_FILE_BYTES

    /** What kind of audio a picked file is, for the Vault and for
     *  the Core's episode road, which accepts only files whose
     *  type starts with audio/. The phone's own type for the file
     *  wins when it is an audio type; otherwise the file name's
     *  ending speaks. Null when nothing says this is audio — the
     *  screen then asks for an audio file instead of uploading
     *  something the Core would refuse. */
    fun episodeContentType(mimeType: String?, fileName: String): String? {
        if (mimeType != null && mimeType.startsWith("audio/")) return mimeType
        return when (fileName.substringAfterLast('.', "").lowercase()) {
            "mp3" -> "audio/mpeg"
            "m4a" -> "audio/mp4"
            "ogg" -> "audio/ogg"
            "opus" -> "audio/opus"
            "wav" -> "audio/wav"
            "flac" -> "audio/flac"
            "aac" -> "audio/aac"
            else -> null
        }
    }

    /** A picked file's playing length, the way the episode road
     *  counts it: whole seconds. The phone's books answer in
     *  milliseconds, and an unknown length is 0 — the Core
     *  accepts 0 for "not counted". */
    fun durationSeconds(durationMillis: Long): Long =
        if (durationMillis > 0) durationMillis / 1000 else 0

    // -- A created show's episodes, listed (Run #9, Lane C) -----------

    /** The stable playback/download key for one of the member's own
     *  shows' episodes: `own:{show_id}:{episode_id}` — its own
     *  shape, never confused with a Podcast Index episode's
     *  `pi:` key. */
    fun createdEpisodeKey(showId: String, episodeId: String): String =
        "own:$showId:$episodeId"

    /** Where a created episode's audio is served: the Core's public
     *  show-episode audio road (core/src/routes/harp.rs,
     *  /api/v1/harp/shows/{show_id}/episodes/{episode_id}/audio). */
    fun showEpisodeAudioPath(showId: String, episodeId: String): String =
        "/api/v1/harp/shows/${URLEncoder.encode(showId, "UTF-8")}" +
            "/episodes/${URLEncoder.encode(episodeId, "UTF-8")}/audio"

    /** The art an episode row shows: the episode's own art when the
     *  publisher gave it one, otherwise the show's art, otherwise
     *  nothing (the row then stands on its title alone). */
    fun episodeArtwork(episode: HarpEpisode, feedImage: String?): String? =
        episode.image ?: feedImage
}
