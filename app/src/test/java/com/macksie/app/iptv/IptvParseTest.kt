package com.macksie.app.iptv

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.util.Base64

/**
 * The Channels' pure machinery (completion item (b)): playlist
 * reading, the Xtream address shapes (the website's own), the
 * catch-up road, guide unwrapping, and the DVR's playlist
 * reading — including the protected-stream refusal.
 */
class IptvParseTest {

    private val source = IptvSource.Xtream(
        server = "http://tv.example:8080",
        username = "user name",
        password = "p@ss",
    )

    @Test
    fun m3uReadsNamesGroupsAndLogos() {
        val text = """
            #EXTM3U
            #EXTINF:-1 tvg-logo="http://x/y.png" group-title="News",Channel One
            http://tv.example/one.m3u8
            #EXTINF:-1,Second, With Comma
            http://tv.example/two.m3u8
            #EXTINF:-1 group-title="Films",Third
            relative/three.m3u8
        """.trimIndent()
        val channels = IptvParse.parseM3u(text, "http://tv.example")
        assertEquals(3, channels.size)
        assertEquals("Channel One", channels[0].name)
        assertEquals("News", channels[0].group)
        assertEquals("http://x/y.png", channels[0].logo)
        assertEquals("http://tv.example", channels[0].origin)
        // The house rule is the website's own (ivy.html): the
        // name is the words after the LAST comma. A title with a
        // comma in it reads short — the same on phone and porch,
        // until the rule is ever improved in both places at once.
        assertEquals("With Comma", channels[1].name)
        assertEquals("", channels[1].group)
        assertEquals("relative/three.m3u8", channels[2].key)
    }

    @Test
    fun xtreamAddressesFollowTheWebsitesShapes() {
        assertEquals(
            "http://tv.example:8080/live/user+name/p%40ss/42.m3u8",
            IptvParse.liveUrl(source, "42"),
        )
        assertEquals(
            "http://tv.example:8080/movie/user+name/p%40ss/7.mkv",
            IptvParse.vodUrl(source, "7", "mkv"),
        )
        assertEquals(
            "http://tv.example:8080/series/user+name/p%40ss/9.mp4",
            IptvParse.episodeUrl(source, "9", "mp4"),
        )
    }

    @Test
    fun originReadsOnlyTheEnteredHome() {
        assertEquals("http://tv.example:8080", IptvParse.originOf("http://tv.example:8080/a/b"))
        assertEquals("https://tv.example", IptvParse.originOf("https://tv.example"))
        assertNull(IptvParse.originOf("http://user@tv.example/"))
        assertNull(IptvParse.originOf("not an address"))
    }

    @Test
    fun timeshiftUsesTheListingsOwnStartWords() {
        val listing = EpgListing(
            title = "The Hour",
            description = "",
            startSec = 1_767_000_000,
            endSec = 1_767_003_600,
            nowPlaying = false,
            archive = true,
        )
        assertEquals(
            "http://tv.example:8080/timeshift/user+name/p%40ss/60/2026-11-29:14-00/42.m3u8",
            IptvParse.timeshiftUrl(source, "42", listing, "2026-11-29 14:00:00"),
        )
    }

    @Test
    fun guideWordsUnwrap() {
        val wrapped = Base64.getEncoder().encodeToString("The Night News".toByteArray())
        assertEquals("The Night News", IptvParse.unwrapWords(wrapped))
        assertEquals("plain words stay", IptvParse.unwrapWords("plain words stay"))
        assertEquals("", IptvParse.unwrapWords(""))
    }

    @Test
    fun hlsMasterNamesItsVariants() {
        val text = """
            #EXTM3U
            #EXT-X-STREAM-INF:BANDWIDTH=800000
            low/index.m3u8
            #EXT-X-STREAM-INF:BANDWIDTH=2000000
            http://cdn.example/hi/index.m3u8
        """.trimIndent()
        val parsed = parseHls(text, "http://gate.example/api/v1/iptv/hls?t=abc")
        assertTrue(parsed is HlsPlaylist.Master)
        val master = parsed as HlsPlaylist.Master
        assertEquals("http://gate.example/api/v1/iptv/low/index.m3u8", master.variantUrls[0])
        assertEquals("http://cdn.example/hi/index.m3u8", master.variantUrls[1])
    }

    @Test
    fun hlsMediaReadsSegmentsSequenceAndEnd() {
        val text = """
            #EXTM3U
            #EXT-X-TARGETDURATION:6
            #EXT-X-MEDIA-SEQUENCE:120
            #EXTINF:6.0,
            seg120.ts
            #EXTINF:6.0,
            seg121.ts
            #EXT-X-ENDLIST
        """.trimIndent()
        val parsed = parseHls(text, "http://gate.example/pl.m3u8") as HlsPlaylist.Media
        assertEquals(2, parsed.segments.size)
        assertEquals("http://gate.example/seg120.ts", parsed.segments[0])
        assertTrue(parsed.endList)
        assertFalse(parsed.encrypted)
        assertEquals(120L, parsed.mediaSequence)
        assertTrue(parsed.hasSequence)
        assertEquals(6.0, parsed.targetDurationSec, 0.01)
    }

    @Test
    fun hlsKeyedSegmentsReadAsProtected() {
        val text = """
            #EXTM3U
            #EXT-X-KEY:METHOD=AES-128,URI="key.bin"
            #EXTINF:6.0,
            seg0.ts
        """.trimIndent()
        val parsed = parseHls(text, "http://gate.example/pl.m3u8") as HlsPlaylist.Media
        assertTrue(parsed.encrypted)
        val open = """
            #EXTM3U
            #EXT-X-KEY:METHOD=NONE
            #EXTINF:6.0,
            seg0.ts
        """.trimIndent()
        val parsedOpen = parseHls(open, "http://gate.example/pl.m3u8") as HlsPlaylist.Media
        assertFalse(parsedOpen.encrypted)
    }

    @Test
    fun trackerKeepsOnlyFreshSegmentsAcrossTheSlide() {
        val tracker = SegmentTracker()
        fun media(sequence: Long, vararg names: String) = HlsPlaylist.Media(
            segments = names.map { "http://gate.example/$it" },
            endList = false,
            encrypted = false,
            targetDurationSec = 6.0,
            mediaSequence = sequence,
            hasSequence = true,
        )
        assertEquals(3, tracker.fresh(media(10, "a", "b", "c")).size)
        // The window slides: b and c stand again under new token
        // addresses in real life — the sequence numbers hold.
        val slid = tracker.fresh(media(11, "b2", "c2", "d"))
        assertEquals(listOf("http://gate.example/d"), slid)
        assertEquals(0, tracker.fresh(media(11, "b2", "c2", "d")).size)
    }

    @Test
    fun trackerFallsBackToAddressesWithoutSequence() {
        val tracker = SegmentTracker()
        fun media(vararg names: String) = HlsPlaylist.Media(
            segments = names.map { "http://gate.example/$it" },
            endList = false,
            encrypted = false,
            targetDurationSec = 6.0,
        )
        assertEquals(2, tracker.fresh(media("a", "b")).size)
        assertEquals(
            listOf("http://gate.example/c"),
            tracker.fresh(media("b", "c")),
        )
    }

    @Test
    fun keepingJsonRoundTrips() {
        val keeping = IptvKeeping(
            source = IptvSource.Xtream("http://tv.example", "u", "p"),
            favorites = setOf("live/1", "vod/2"),
        )
        val parsed = IptvStore.parseKeeping(IptvStore.keepingJson(keeping))
        assertEquals(keeping.source, parsed.source)
        assertEquals(keeping.favorites, parsed.favorites)
        val m3u = IptvKeeping(source = IptvSource.M3u("http://x/list.m3u"))
        assertEquals(m3u.source, IptvStore.parseKeeping(IptvStore.keepingJson(m3u)).source)
    }
}
