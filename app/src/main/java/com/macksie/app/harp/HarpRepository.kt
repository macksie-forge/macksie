package com.macksie.app.harp

import com.macksie.app.auth.SessionManager
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder

/**
 * Harp's roads home to the member's own Core (Run #4, Lane 2), in
 * the MemberRepository pattern the Ivy and Lantern repositories
 * follow: the member's session rides each ask, and a refusal comes
 * back in the Core's own words as the thrown message.
 *
 * The roads are the desktop HarpPage's: Podcast Index search and
 * episodes, saved shows, episode downloads under the Core's daily
 * trickle cap (checked by the Core BEFORE anything moves — a 429
 * refusal surfaces here as its plain-words message), the shared
 * server-side playback state (resume + speed for podcasts AND
 * music), the music shelf and queue, and the named playlists the
 * Core gained this run.
 *
 * Podcast CREATION is not wired here: the desktop keeps the
 * create-a-show roads; this app is for listening, as the lane was
 * scoped.
 *
 * Run #5 adds the one edit the shelf was missing: renaming a music
 * track through the Core's PATCH track road (title only — that road
 * carries no artist or album).
 */
class HarpRepository(
    private val sessionManager: SessionManager,
    private val baseUrl: String = "http://127.0.0.1:7331",
) {
    private val root: String get() = baseUrl.trimEnd('/')

    /** Where a Vault audio file's bytes are served — a music track's
     *  `audio_ref` names the file; the house player rides this. */
    fun vaultContentUrl(fileId: String): String =
        "$root/api/v1/files/${URLEncoder.encode(fileId, "UTF-8")}/content"

    fun downloadContentUrl(downloadId: String): String =
        "$root/api/v1/harp/downloads/${URLEncoder.encode(downloadId, "UTF-8")}/content"

    // -- Discovery ---------------------------------------------------

    suspend fun searchPodcasts(term: String): List<HarpFeed> {
        val path = "/api/v1/harp/discover?q=${URLEncoder.encode(term.trim(), "UTF-8")}"
        return HarpFeed.parseList(JSONArray(request("GET", path, null)))
    }

    suspend fun episodes(feedId: Long): List<HarpEpisode> {
        val path = "/api/v1/harp/episodes?feed_id=$feedId"
        return HarpEpisode.parseList(JSONArray(request("GET", path, null)))
    }

    // -- Saved shows ---------------------------------------------------

    suspend fun savedShows(): List<HarpSavedShow> =
        HarpSavedShow.parseList(JSONArray(request("GET", "/api/v1/harp/saved-shows", null)))

    suspend fun saveShow(feed: HarpFeed): HarpSavedShow {
        val body = JSONObject()
            .put("feed_id", feed.id)
            .put("title", feed.title)
            .put("author", feed.author)
            .put("description", feed.description)
            .put("image", feed.image ?: JSONObject.NULL)
            .put("feed_url", feed.url)
        return HarpSavedShow.parse(JSONObject(request("POST", "/api/v1/harp/saved-shows", body.toString())))
    }

    suspend fun unsaveShow(feedId: Long) {
        request("DELETE", "/api/v1/harp/saved-shows?feed_id=$feedId", null)
    }

    // -- Playback state (shared by podcasts and music) -----------------

    suspend fun playback(key: String): HarpPlayback? =
        HarpPlayback.parseOrNull(
            request("GET", "/api/v1/harp/playback?key=${URLEncoder.encode(key, "UTF-8")}", null),
        )

    suspend fun setPlayback(
        key: String,
        positionSeconds: Long,
        durationSeconds: Long,
        finished: Boolean,
        speed: Float,
    ): HarpPlayback {
        val body = JSONObject()
            .put("episode_key", key)
            .put("position_seconds", positionSeconds)
            .put("duration_seconds", durationSeconds)
            .put("finished", finished)
            .put("speed_milli", HarpLogic.speedMilli(speed))
        return HarpPlayback.parse(JSONObject(request("POST", "/api/v1/harp/playback", body.toString())))
    }

    // -- Downloads -------------------------------------------------------

    suspend fun downloads(): List<HarpDownload> =
        HarpDownload.parseList(JSONArray(request("GET", "/api/v1/harp/downloads", null)))

    /** Ask for one episode download. The Core checks the day's
     *  trickle cap before starting; its refusal arrives as the
     *  thrown message, in its own plain words. */
    suspend fun startDownload(feedId: Long, episode: HarpEpisode): HarpDownload {
        val body = JSONObject()
            .put("episode_key", HarpLogic.episodeKey(feedId, episode.id))
            .put("title", episode.title)
            .put("enclosure_url", episode.enclosureUrl)
        return HarpDownload.parse(JSONObject(request("POST", "/api/v1/harp/downloads", body.toString())))
    }

    // -- Music shelf, queue, playlists ------------------------------------

    suspend fun tracks(): List<HarpTrack> =
        HarpTrack.parseList(JSONArray(request("GET", "/api/v1/harp/tracks", null)))

    suspend fun queueTrackIds(): List<String> {
        val root = JSONObject(request("GET", "/api/v1/harp/queue", null))
        return stringList(root.optJSONArray("track_ids"))
    }

    suspend fun appendToQueue(trackId: String) {
        val body = JSONObject().put("track_id", trackId)
        request("POST", "/api/v1/harp/queue", body.toString())
    }

    /** Rename one of this member's own tracks (Run #5): PATCH the
     *  Core's track road with the new title only, and the Core
     *  answers with the whole track, re-signed. A track that is not
     *  this member's — and one that does not exist — both answer
     *  404 "Track not found", which arrives here as the thrown
     *  message, in the Core's own plain words. */
    suspend fun updateTrack(trackId: String, title: String): HarpTrack {
        val body = HarpLogic.buildUpdateTrackBody(title)
        return HarpTrack.parse(
            JSONObject(request("PATCH", HarpLogic.trackPath(trackId), body.toString())),
        )
    }

    suspend fun deleteTrack(trackId: String) {
        val path = "/api/v1/harp/tracks/${URLEncoder.encode(trackId, "UTF-8")}"
        request("DELETE", path, null)
    }

    suspend fun playlists(): List<HarpPlaylist> =
        HarpPlaylist.parseList(JSONArray(request("GET", "/api/v1/harp/playlists", null)))

    suspend fun createPlaylist(name: String): HarpPlaylist {
        val body = JSONObject().put("name", name.trim())
        return HarpPlaylist.parse(JSONObject(request("POST", "/api/v1/harp/playlists", body.toString())))
    }

    suspend fun renamePlaylist(playlistId: String, name: String): HarpPlaylist {
        val body = JSONObject().put("name", name.trim())
        val path = "/api/v1/harp/playlists/${URLEncoder.encode(playlistId, "UTF-8")}"
        return HarpPlaylist.parse(JSONObject(request("PATCH", path, body.toString())))
    }

    suspend fun deletePlaylist(playlistId: String) {
        val path = "/api/v1/harp/playlists/${URLEncoder.encode(playlistId, "UTF-8")}"
        request("DELETE", path, null)
    }

    suspend fun addToPlaylist(playlistId: String, trackId: String): HarpPlaylist {
        val body = JSONObject().put("track_id", trackId)
        val path = "/api/v1/harp/playlists/${URLEncoder.encode(playlistId, "UTF-8")}/tracks"
        return HarpPlaylist.parse(JSONObject(request("POST", path, body.toString())))
    }

    suspend fun removeFromPlaylist(playlistId: String, trackId: String): HarpPlaylist {
        val path = "/api/v1/harp/playlists/${URLEncoder.encode(playlistId, "UTF-8")}/tracks/" +
            URLEncoder.encode(trackId, "UTF-8")
        return HarpPlaylist.parse(JSONObject(request("DELETE", path, null)))
    }

    suspend fun reorderPlaylist(playlistId: String, trackIds: List<String>): HarpPlaylist {
        val body = JSONObject().put("track_ids", JSONArray(trackIds))
        val path = "/api/v1/harp/playlists/${URLEncoder.encode(playlistId, "UTF-8")}/order"
        return HarpPlaylist.parse(JSONObject(request("POST", path, body.toString())))
    }

    // -- The road itself ---------------------------------------------------

    private suspend fun request(method: String, path: String, payload: String?): String =
        withContext(Dispatchers.IO) {
            val session = sessionManager.current()
                ?: throw IllegalStateException("No session — the door is closed.")
            val connection = (URL(root + path).openConnection() as HttpURLConnection).apply {
                requestMethod = method
                connectTimeout = 10_000
                readTimeout = 30_000
                setRequestProperty("Authorization", "Bearer ${session.tokens.accessToken}")
                if (payload != null) {
                    doOutput = true
                    setRequestProperty("Content-Type", "application/json")
                }
            }
            if (payload != null) {
                connection.outputStream.use { it.write(payload.toByteArray(Charsets.UTF_8)) }
            }
            try {
                val code = connection.responseCode
                val text = (if (code in 200..299) connection.inputStream else connection.errorStream)
                    ?.bufferedReader()?.use { it.readText() }.orEmpty()
                if (code !in 200..299) {
                    val message = runCatching { JSONObject(text).optString("error") }
                        .getOrNull()?.takeIf { it.isNotBlank() }
                        ?: "The Core answered $code."
                    throw IllegalStateException(message)
                }
                text
            } finally {
                connection.disconnect()
            }
        }
}
