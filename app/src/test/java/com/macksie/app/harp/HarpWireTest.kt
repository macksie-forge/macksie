package com.macksie.app.harp

import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * Harp wire + logic pins (Run #4, Lane 2): the Core's own shapes
 * (core/src/harp.rs, core/src/routes/harp.rs) parsed the way the
 * repository will meet them, the desktop's resume rule, the Core's
 * speed bounds, download progress and trickle-cap words, playlist
 * reorder rules, and the Vault reference a music track carries.
 */
class HarpWireTest {

    private fun trackJson(id: String, title: String) = JSONObject(
        """
        {"protocol_version":1,"track_id":"$id","title":"$title","audio_ref":"vault/file-$id",
         "kind":"music","duration_seconds":180,"creator_identity":"knight.macksie.local",
         "value_block_id":null,"created_at_unix":1800000000,"signature":"sig"}
        """.trimIndent(),
    )

    @Test
    fun trackParsesTheCoresShape() {
        val track = HarpTrack.parse(trackJson("t1", "Golden Hour"))
        assertEquals("t1", track.trackId)
        assertEquals("Golden Hour", track.title)
        assertEquals("vault/file-t1", track.audioRef)
        assertEquals(180L, track.durationSeconds)
        assertNull(track.valueBlockId)
    }

    @Test
    fun playlistParsesWithResolvedTracks() {
        val tracks = JSONArray().put(trackJson("t2", "B")).put(trackJson("t1", "A"))
        val json = JSONObject()
            .put("playlist_id", "p1")
            .put("owner_identity", "knight.macksie.local")
            .put("name", "Evening")
            .put("track_ids", JSONArray(listOf("t2", "t1")))
            .put("tracks", tracks)
            .put("unresolved_track_ids", JSONArray())
            .put("created_at_unix", 10)
            .put("updated_at_unix", 11)
        val playlist = HarpPlaylist.parse(json)
        assertEquals("Evening", playlist.name)
        assertEquals(listOf("t2", "t1"), playlist.trackIds)
        assertEquals(listOf("B", "A"), playlist.tracks.map { it.title })
    }

    @Test
    fun feedAndEpisodeParseThePodcastIndexShapes() {
        val feed = HarpFeed.parse(
            JSONObject(
                """{"id":42,"title":"Show","author":"Ana","description":"d","artwork":"https://x/a.png","image":null,"url":"https://x/feed","episodeCount":7}""",
            ),
        )
        assertEquals(42L, feed.id)
        assertEquals("https://x/a.png", feed.image)
        assertEquals(7L, feed.episodeCount)
        val episode = HarpEpisode.parse(
            JSONObject(
                """{"id":9,"title":"Ep 9","description":"d","enclosureUrl":"https://x/e.mp3","datePublished":1800000000,"duration":600}""",
            ),
        )
        assertEquals("https://x/e.mp3", episode.enclosureUrl)
        assertEquals(600L, episode.durationSeconds)
    }

    @Test
    fun playbackParsesAndNullMeansNothingSaved() {
        assertNull(HarpPlayback.parseOrNull("null"))
        assertNull(HarpPlayback.parseOrNull(""))
        val saved = HarpPlayback.parseOrNull(
            """{"owner_identity":"k","episode_key":"pi:1:2","position_seconds":42,"duration_seconds":200,"finished":false,"speed_milli":1500,"updated_at_unix":5}""",
        )!!
        assertEquals(42L, saved.positionSeconds)
        assertEquals(1500, saved.speedMilli)
    }

    @Test
    fun resumeFollowsTheDesktopsRule() {
        fun playback(position: Long, finished: Boolean) =
            HarpPlayback("k", position, 200, finished, 1000)
        assertEquals(0L, HarpLogic.resumeSeconds(null))
        assertEquals(0L, HarpLogic.resumeSeconds(playback(300, finished = true)))
        assertEquals(0L, HarpLogic.resumeSeconds(playback(5, finished = false)))
        assertEquals(42L, HarpLogic.resumeSeconds(playback(42, finished = false)))
    }

    @Test
    fun speedClampsToTheCoresBounds() {
        assertEquals(1000, HarpLogic.speedMilli(1f))
        assertEquals(250, HarpLogic.speedMilli(0.1f))
        assertEquals(4000, HarpLogic.speedMilli(9f))
        assertEquals(1.5f, HarpLogic.speedFloat(1500))
    }

    @Test
    fun episodeKeyMatchesTheDesktopShape() {
        assertEquals("pi:42:9", HarpLogic.episodeKey(42, 9))
    }

    @Test
    fun downloadProgressAndTrickleWords() {
        val half = HarpDownload("d1", "pi:1:2", "Ep", "downloading", 50, 100, null)
        assertEquals(50, HarpLogic.downloadPercent(half))
        assertEquals("Downloading — 50%", HarpLogic.downloadLine(half))
        val unknown = HarpDownload("d2", "pi:1:2", "Ep", "downloading", 50, null, null)
        assertNull(HarpLogic.downloadPercent(unknown))
        assertTrue(HarpLogic.isTrickleCapMessage("Today's download pacing limit is reached."))
        assertFalse(HarpLogic.isTrickleCapMessage("The Core answered 500."))
        assertFalse(HarpLogic.isTrickleCapMessage(null))
    }

    @Test
    fun reorderMustNameExactlyTheSameTracks() {
        assertTrue(HarpLogic.isTrueReorder(listOf("a", "b"), listOf("b", "a")))
        assertFalse(HarpLogic.isTrueReorder(listOf("a", "b"), listOf("a")))
        assertFalse(HarpLogic.isTrueReorder(listOf("a", "b"), listOf("a", "c")))
        assertEquals(listOf("b", "a"), HarpLogic.moved(listOf("a", "b"), 0, 1))
        assertEquals(listOf("a", "b"), HarpLogic.moved(listOf("a", "b"), 0, -1))
    }

    @Test
    fun vaultFileIdReadsOnlyVaultReferences() {
        assertEquals("file-1", HarpLogic.vaultFileId("vault/file-1"))
        assertNull(HarpLogic.vaultFileId("https://example.com/song.mp3"))
        assertNull(HarpLogic.vaultFileId("vault/"))
    }
}
