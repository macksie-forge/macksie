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
 *
 * Run #5 pins the track rename: the PATCH body and road the
 * repository sends, the Core's title limits checked before the
 * ask, the re-signed answer parsed back, and the rename standing
 * in every piece of screen state that showed the old title —
 * the shelf, the playlists already loaded, and now-playing.
 *
 * Run #6 pins podcast creation: the my-shows roads and bodies in
 * the Core's own field names, the created show and episode and
 * Vault file answers parsed back, the Core's own limits for a
 * show's words checked before the ask (title, author,
 * description, language, categories), the Vault upload body and
 * its 50 MiB limit, the feed address of a created show, and what
 * counts as an audio file.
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
    fun updateTrackBodyCarriesOnlyTheCleanedTitle() {
        val body = HarpLogic.buildUpdateTrackBody("  Golden Hour (remaster)  ")
        assertEquals(1, body.length())
        assertEquals("Golden Hour (remaster)", body.optString("title"))
        assertFalse(body.has("audio_ref"))
        assertFalse(body.has("kind"))
        assertFalse(body.has("duration_seconds"))
        assertFalse(body.has("value_block_id"))
    }

    @Test
    fun updateTrackPathIsTheCoresTrackRoad() {
        assertEquals("/api/v1/harp/tracks/t1", HarpLogic.trackPath("t1"))
        assertEquals("/api/v1/harp/tracks/t+1", HarpLogic.trackPath("t 1"))
    }

    @Test
    fun cleanedTrackTitleFollowsTheCoresLimits() {
        assertEquals("New Title", HarpLogic.cleanedTrackTitle("  New Title  "))
        assertNull(HarpLogic.cleanedTrackTitle(""))
        assertNull(HarpLogic.cleanedTrackTitle("   "))
        // The Core counts bytes: 256 pass, 257 are refused, and a
        // two-byte letter fills the limit twice as fast.
        assertEquals("a".repeat(256), HarpLogic.cleanedTrackTitle("a".repeat(256)))
        assertNull(HarpLogic.cleanedTrackTitle("a".repeat(257)))
        assertEquals("é".repeat(128), HarpLogic.cleanedTrackTitle("é".repeat(128)))
        assertNull(HarpLogic.cleanedTrackTitle("é".repeat(129)))
    }

    @Test
    fun editedTrackAnswerParsesWithItsNewTitle() {
        val updated = HarpTrack.parse(trackJson("t1", "Golden Hour (remaster)"))
        assertEquals("t1", updated.trackId)
        assertEquals("Golden Hour (remaster)", updated.title)
        assertEquals("vault/file-t1", updated.audioRef)
    }

    @Test
    fun renameStandsOnTheShelfInThePlaylistsAndInNowPlaying() {
        val before = HarpTrack.parse(trackJson("t1", "Golden Hour"))
        val other = HarpTrack.parse(trackJson("t2", "Second Song"))
        val updated = HarpTrack.parse(trackJson("t1", "Golden Hour (remaster)"))

        val shelf = HarpLogic.withRenamedTrack(listOf(before, other), updated)
        assertEquals(listOf("Golden Hour (remaster)", "Second Song"), shelf.map { it.title })
        assertEquals(listOf("t1", "t2"), shelf.map { it.trackId })

        fun playlist(id: String, tracks: List<HarpTrack>) = HarpPlaylist(
            playlistId = id,
            ownerIdentity = "knight.macksie.local",
            name = id,
            trackIds = tracks.map { it.trackId },
            tracks = tracks,
            unresolvedTrackIds = emptyList(),
            createdAtUnix = 10,
            updatedAtUnix = 11,
        )
        val playlists = HarpLogic.withRenamedTrackInPlaylists(
            listOf(playlist("with", listOf(other, before)), playlist("without", listOf(other))),
            updated,
        )
        assertEquals(listOf("Second Song", "Golden Hour (remaster)"), playlists[0].tracks.map { it.title })
        assertEquals(listOf("Second Song"), playlists[1].tracks.map { it.title })

        // Now-playing follows only when the renamed track is the one playing.
        assertEquals(
            "Golden Hour (remaster)",
            HarpLogic.renamedPlayingTitle("t1", "Golden Hour", updated),
        )
        assertEquals("Some Episode", HarpLogic.renamedPlayingTitle("pi:42:9", "Some Episode", updated))
        assertNull(HarpLogic.renamedPlayingTitle(null, null, updated))
    }

    @Test
    fun renameOfATrackNotOnTheShelfChangesNothing() {
        val before = HarpTrack.parse(trackJson("t1", "Golden Hour"))
        val stranger = HarpTrack.parse(trackJson("t9", "Not Mine"))
        assertEquals(listOf(before), HarpLogic.withRenamedTrack(listOf(before), stranger))
        assertEquals(
            "Golden Hour",
            HarpLogic.renamedPlayingTitle("t1", "Golden Hour", stranger),
        )
    }

    private fun createdShowJson(id: String, title: String) = JSONObject(
        """
        {"protocol_version":1,"show_id":"$id","title":"$title",
         "description":"A show about the garden.","author":"Knight",
         "language":"en","categories":["comedy","garden"],
         "artwork_file_id":null,"creator_identity":"knight.macksie.local",
         "created_at_unix":1800000000,"signature":"sig"}
        """.trimIndent(),
    )

    @Test
    fun createdShowParsesTheCoresShape() {
        val show = HarpCreatedShow.parse(createdShowJson("s1", "Garden Radio"))
        assertEquals("s1", show.showId)
        assertEquals("Garden Radio", show.title)
        assertEquals("A show about the garden.", show.description)
        assertEquals("Knight", show.author)
        assertEquals("en", show.language)
        assertEquals(listOf("comedy", "garden"), show.categories)
        assertNull(show.artworkFileId)
        assertEquals("knight.macksie.local", show.creatorIdentity)
        val listed = HarpCreatedShow.parseList(
            JSONArray().put(createdShowJson("s1", "A")).put(createdShowJson("s2", "B")),
        )
        assertEquals(listOf("A", "B"), listed.map { it.title })
    }

    @Test
    fun createdEpisodeAndVaultFileParseTheCoresShapes() {
        val episode = HarpCreatedEpisode.parse(
            JSONObject(
                """
                {"episode_id":"e1","show_id":"s1","title":"First Words",
                 "description":"hello","audio_file_id":"f1",
                 "audio_content_type":"audio/mpeg","size_bytes":12345,
                 "duration_seconds":600,"published_at_unix":1800000000}
                """.trimIndent(),
            ),
        )
        assertEquals("e1", episode.episodeId)
        assertEquals("s1", episode.showId)
        assertEquals("f1", episode.audioFileId)
        assertEquals("audio/mpeg", episode.audioContentType)
        assertEquals(12345L, episode.sizeBytes)
        assertEquals(600L, episode.durationSeconds)
        val stored = HarpVaultFile.parse(
            JSONObject(
                """
                {"file_id":"f1","file_name":"ep1.mp3","content_type":"audio/mpeg",
                 "size_bytes":12345,"content_hash":"h","visibility":"private",
                 "uploaded_by_device_id":"d1","uploaded_at_unix":1800000000,
                 "is_encrypted":true}
                """.trimIndent(),
            ),
        )
        assertEquals("f1", stored.fileId)
        assertEquals("ep1.mp3", stored.fileName)
        assertEquals("audio/mpeg", stored.contentType)
        assertEquals(12345L, stored.sizeBytes)
    }

    @Test
    fun creationRoadsAreTheCoresOwnRoads() {
        assertEquals("/api/v1/harp/my-shows", HarpLogic.MY_SHOWS_PATH)
        assertEquals("/api/v1/harp/my-shows/s1/episodes", HarpLogic.myShowEpisodesPath("s1"))
        assertEquals("/api/v1/harp/my-shows/s+1/episodes", HarpLogic.myShowEpisodesPath("s 1"))
        assertEquals("/api/v1/harp/shows/s1/feed.xml", HarpLogic.showFeedPath("s1"))
        assertEquals("/api/v1/files", HarpLogic.VAULT_FILES_PATH)
    }

    @Test
    fun createShowBodyCarriesTheCoresFields() {
        val body = HarpLogic.buildCreateShowBody(
            "Garden Radio", "A show about the garden.", "Knight", "en",
            listOf("comedy", "garden"),
        )
        assertEquals("Garden Radio", body.optString("title"))
        assertEquals("A show about the garden.", body.optString("description"))
        assertEquals("Knight", body.optString("author"))
        assertEquals("en", body.optString("language"))
        val categories = body.optJSONArray("categories")!!
        assertEquals(2, categories.length())
        assertEquals("comedy", categories.optString(0))
        assertEquals("garden", categories.optString(1))
        // No artwork is invented: the field rides as an explicit null.
        assertTrue(body.isNull("artwork_file_id"))
    }

    @Test
    fun addEpisodeBodyNamesTheVaultFile() {
        val body = HarpLogic.buildAddEpisodeBody("First Words", "", "f1", 600)
        assertEquals(4, body.length())
        assertEquals("First Words", body.optString("title"))
        assertEquals("", body.optString("description"))
        assertEquals("f1", body.optString("audio_file_id"))
        assertEquals(600L, body.optLong("duration_seconds"))
    }

    @Test
    fun vaultUploadBodyCarriesNameTypeAndBytes() {
        val body = HarpLogic.buildVaultUploadBody("ep1.mp3", "audio/mpeg", "QUJD")
        assertEquals(3, body.length())
        assertEquals("ep1.mp3", body.optString("file_name"))
        assertEquals("audio/mpeg", body.optString("content_type"))
        assertEquals("QUJD", body.optString("content_base64"))
    }

    @Test
    fun showWordsFollowTheCoresLimits() {
        // Title and author share the track title's 256-byte rule.
        assertEquals("Garden Radio", HarpLogic.cleanedShowTitle("  Garden Radio  "))
        assertNull(HarpLogic.cleanedShowTitle("   "))
        assertNull(HarpLogic.cleanedShowTitle("a".repeat(257)))
        assertEquals("Knight", HarpLogic.cleanedShowAuthor(" Knight "))
        assertNull(HarpLogic.cleanedShowAuthor(""))
        // A show's description must say something, up to 4000 bytes.
        assertEquals("About the garden.", HarpLogic.cleanedShowDescription(" About the garden. "))
        assertNull(HarpLogic.cleanedShowDescription("   "))
        assertEquals("a".repeat(4000), HarpLogic.cleanedShowDescription("a".repeat(4000)))
        assertNull(HarpLogic.cleanedShowDescription("a".repeat(4001)))
        // An episode's description may be empty but not longer.
        assertEquals("", HarpLogic.cleanedEpisodeDescription("   "))
        assertEquals("notes", HarpLogic.cleanedEpisodeDescription(" notes "))
        assertNull(HarpLogic.cleanedEpisodeDescription("a".repeat(4001)))
        assertEquals("First Words", HarpLogic.cleanedEpisodeTitle(" First Words "))
        assertNull(HarpLogic.cleanedEpisodeTitle(""))
    }

    @Test
    fun showLanguageDefaultsToEnAndStaysAShortTag() {
        assertEquals("en", HarpLogic.cleanedShowLanguage(""))
        assertEquals("en", HarpLogic.cleanedShowLanguage("   "))
        assertEquals("en-us", HarpLogic.cleanedShowLanguage(" en-us "))
        assertNull(HarpLogic.cleanedShowLanguage("a".repeat(36)))
    }

    @Test
    fun showCategoriesParseCommaSeparatedAndTheCapIsTen() {
        assertEquals(
            listOf("comedy", "garden"),
            HarpLogic.parsedShowCategories(" comedy, garden ,"),
        )
        assertEquals(emptyList<String>(), HarpLogic.parsedShowCategories(" , ,"))
        assertEquals(10, HarpLogic.MAX_SHOW_CATEGORIES)
        assertEquals(
            11,
            HarpLogic.parsedShowCategories("a,b,c,d,e,f,g,h,i,j,k").size,
        )
    }

    @Test
    fun episodeAudioSizeFollowsTheVaultLimit() {
        assertEquals(50L * 1024 * 1024, HarpLogic.MAX_VAULT_FILE_BYTES)
        assertFalse(HarpLogic.episodeAudioTooLarge(HarpLogic.MAX_VAULT_FILE_BYTES))
        assertTrue(HarpLogic.episodeAudioTooLarge(HarpLogic.MAX_VAULT_FILE_BYTES + 1))
        // An unknown size (-1 from the phone's books) is not "too
        // large" here — the Core's own check still guards the road.
        assertFalse(HarpLogic.episodeAudioTooLarge(-1))
        assertTrue(HarpLogic.EPISODE_AUDIO_TOO_LARGE_WORDS.contains("50 MB"))
    }

    @Test
    fun episodeContentTypeTrustsAudioAndReadsEndings() {
        assertEquals("audio/mpeg", HarpLogic.episodeContentType("audio/mpeg", "ep.bin"))
        assertEquals("audio/mp4", HarpLogic.episodeContentType(null, "ep.m4a"))
        assertEquals("audio/mpeg", HarpLogic.episodeContentType(null, "EP.MP3"))
        assertEquals("audio/ogg", HarpLogic.episodeContentType("application/octet-stream", "ep.ogg"))
        assertNull(HarpLogic.episodeContentType(null, "notes.txt"))
        assertNull(HarpLogic.episodeContentType("video/mp4", "clip.mp4"))
        assertNull(HarpLogic.episodeContentType(null, "noending"))
    }

    @Test
    fun episodeDurationCountsWholeSeconds() {
        assertEquals(600L, HarpLogic.durationSeconds(600_499))
        assertEquals(0L, HarpLogic.durationSeconds(0))
        assertEquals(0L, HarpLogic.durationSeconds(-5))
    }

    @Test
    fun vaultFileIdReadsOnlyVaultReferences() {
        assertEquals("file-1", HarpLogic.vaultFileId("vault/file-1"))
        assertNull(HarpLogic.vaultFileId("https://example.com/song.mp3"))
        assertNull(HarpLogic.vaultFileId("vault/"))
    }

    // -- Run #9, Lane C: episode lists for created shows, and art --

    @Test
    fun createdEpisodeListParsesTheCoresShape() {
        val episodes = HarpCreatedEpisode.parseList(
            JSONArray(
                """
                [{"episode_id":"e1","show_id":"s1","title":"First Words",
                  "description":"hello","audio_file_id":"f1",
                  "audio_content_type":"audio/mpeg","size_bytes":12345,
                  "duration_seconds":600,"published_at_unix":1800000000},
                 {"episode_id":"e2","show_id":"s1","title":"Second Words",
                  "description":"","audio_file_id":"f2",
                  "audio_content_type":"audio/ogg","size_bytes":222,
                  "duration_seconds":30,"published_at_unix":1800000100}]
                """.trimIndent(),
            ),
        )
        assertEquals(2, episodes.size)
        assertEquals("e1", episodes[0].episodeId)
        assertEquals("Second Words", episodes[1].title)
        assertEquals("f2", episodes[1].audioFileId)
    }

    @Test
    fun createdEpisodeKeyAndAudioRoadAreTheCoresOwn() {
        assertEquals("own:s1:e1", HarpLogic.createdEpisodeKey("s1", "e1"))
        assertEquals(
            "/api/v1/harp/shows/s1/episodes/e1/audio",
            HarpLogic.showEpisodeAudioPath("s1", "e1"),
        )
        // A created episode's key never collides with a Podcast
        // Index episode's key for the same numbers.
        assertEquals("pi:1:2", HarpLogic.episodeKey(1, 2))
        assertFalse(HarpLogic.createdEpisodeKey("1", "2") == HarpLogic.episodeKey(1, 2))
    }

    @Test
    fun episodeArtParsesAndFallsBackToTheShowsArt() {
        val withArt = HarpEpisode.parse(
            JSONObject(
                """
                {"id":9,"title":"Artful","description":"","enclosureUrl":"https://x.test/a.mp3",
                 "datePublished":1800000000,"duration":60,"image":"https://x.test/ep.png"}
                """.trimIndent(),
            ),
        )
        assertEquals("https://x.test/ep.png", withArt.image)
        val bare = HarpEpisode.parse(
            JSONObject(
                """
                {"id":10,"title":"Bare","description":"","enclosureUrl":"https://x.test/b.mp3",
                 "datePublished":1800000000,"duration":60}
                """.trimIndent(),
            ),
        )
        assertNull(bare.image)
        assertEquals("https://x.test/ep.png", HarpLogic.episodeArtwork(withArt, "https://x.test/show.png"))
        assertEquals("https://x.test/show.png", HarpLogic.episodeArtwork(bare, "https://x.test/show.png"))
        assertNull(HarpLogic.episodeArtwork(bare, null))
    }
}
