package com.macksie.app.iptv

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL

/**
 * The Channels' road to the entrance's gate (iptv.js): the only
 * roads the player speaks. Codes ride in POST bodies and nowhere
 * else; the gate answers catalogues, guide pages, and — through
 * /play — an opaque token address for one stream, which is the
 * only address the player itself ever holds. A refusal arrives in
 * the gate's own words and is carried whole.
 */
class IptvRepository(private val baseUrl: String) {

    /** Ask the member's own provider a question through the gate.
     *  The provider's answer is handed back raw (its JSON shapes
     *  are the Xtream protocol's, read by the parsers below). */
    suspend fun xtream(
        source: IptvSource.Xtream,
        action: String,
        params: Map<String, String> = emptyMap(),
    ): JSONArray {
        val payload = JSONObject()
            .put("server", source.server)
            .put("username", source.username)
            .put("password", source.password)
            .put("action", action)
        for ((key, value) in params) payload.put(key, value)
        val text = post("/api/v1/iptv/xtream", payload)
        return JSONArray(text)
    }

    /** The series-opening answer is an object, not a list. */
    suspend fun xtreamObject(
        source: IptvSource.Xtream,
        action: String,
        params: Map<String, String> = emptyMap(),
    ): JSONObject {
        val payload = JSONObject()
            .put("server", source.server)
            .put("username", source.username)
            .put("password", source.password)
            .put("action", action)
        for ((key, value) in params) payload.put(key, value)
        return JSONObject(post("/api/v1/iptv/xtream", payload))
    }

    /** Fetch the member's own playlist through the gate. */
    suspend fun m3u(url: String): String =
        post("/api/v1/iptv/m3u", JSONObject().put("url", url))

    /** Mint the token address for one stream. The answer is a
     *  path on the entrance ("/api/v1/iptv/hls?t=…"); the full
     *  address is the entrance's base + that path. */
    suspend fun playAddress(streamUrl: String, origin: String?): String {
        val payload = JSONObject().put("url", streamUrl)
        if (origin != null) payload.put("origin", origin)
        val json = JSONObject(post("/api/v1/iptv/play", payload))
        val src = json.optString("src")
        if (src.isBlank()) throw IptvFailure("The gate did not open for that stream.")
        return baseUrl.trimEnd('/') + src
    }

    /* ------------------------- catalogues ------------------------- */

    suspend fun liveCategories(source: IptvSource.Xtream): List<IptvCategory> =
        parseCategories(xtream(source, "get_live_categories"))

    suspend fun liveStreams(source: IptvSource.Xtream): List<IptvChannel> {
        val rows = xtream(source, "get_live_streams")
        val origin = IptvParse.originOf(source.server)
        return (0 until rows.length()).map { index ->
            val row = rows.getJSONObject(index)
            val id = row.optString("stream_id")
            IptvChannel(
                key = "live/$id",
                name = row.optString("name").ifBlank { "·" },
                group = row.optString("category_id"),
                url = IptvParse.liveUrl(source, id),
                origin = origin,
                live = true,
                logo = row.optString("stream_icon").ifBlank { null },
            )
        }
    }

    suspend fun vodCategories(source: IptvSource.Xtream): List<IptvCategory> =
        parseCategories(xtream(source, "get_vod_categories"))

    suspend fun vodStreams(source: IptvSource.Xtream): List<IptvChannel> {
        val rows = xtream(source, "get_vod_streams")
        val origin = IptvParse.originOf(source.server)
        return (0 until rows.length()).map { index ->
            val row = rows.getJSONObject(index)
            val id = row.optString("stream_id")
            val ext = row.optString("container_extension").ifBlank { "mp4" }
            IptvChannel(
                key = "vod/$id",
                name = row.optString("name").ifBlank { "·" },
                group = row.optString("category_id"),
                url = IptvParse.vodUrl(source, id, ext),
                origin = origin,
                live = false,
                logo = row.optString("stream_icon").ifBlank { null },
            )
        }
    }

    suspend fun seriesCategories(source: IptvSource.Xtream): List<IptvCategory> =
        parseCategories(xtream(source, "get_series_categories"))

    /** The series shelf: (series_id, name, category_id). Opening
     *  one asks get_series_info for its episodes. */
    suspend fun series(source: IptvSource.Xtream): List<IptvChannel> {
        val rows = xtream(source, "get_series")
        return (0 until rows.length()).map { index ->
            val row = rows.getJSONObject(index)
            val id = row.optString("series_id")
            IptvChannel(
                key = "series/$id",
                name = row.optString("name").ifBlank { "·" },
                group = row.optString("category_id"),
                url = id,
                origin = null,
                live = false,
                logo = row.optString("cover").ifBlank { null },
            )
        }
    }

    suspend fun seriesEpisodes(
        source: IptvSource.Xtream,
        seriesId: String,
    ): List<IptvEpisode> {
        val info = xtreamObject(source, "get_series_info", mapOf("series_id" to seriesId))
        val episodes = info.optJSONObject("episodes") ?: return emptyList()
        val out = mutableListOf<IptvEpisode>()
        val seasons = episodes.keys()
        while (seasons.hasNext()) {
            val seasonRows = episodes.optJSONArray(seasons.next()) ?: continue
            for (index in 0 until seasonRows.length()) {
                val row = seasonRows.getJSONObject(index)
                out += IptvEpisode(
                    id = row.optString("id"),
                    title = row.optString("title").ifBlank { "·" },
                    season = row.optInt("season"),
                    episodeNum = row.optInt("episode_num"),
                    containerExtension = row.optString("container_extension").ifBlank { "mp4" },
                    durationSec = row.optJSONObject("info")
                        ?.optInt("duration_secs")?.takeIf { it > 0 },
                )
            }
        }
        return out.sortedWith(compareBy({ it.season }, { it.episodeNum }))
    }

    /* ----------------------------- guide ----------------------------- */

    /** One channel's guide page, newest askings first as the
     *  provider lists them; the raw start string rides along for
     *  the catch-up road (the provider's own clock). */
    suspend fun guide(
        source: IptvSource.Xtream,
        streamId: String,
        limit: Int = 12,
    ): List<Pair<EpgListing, String?>> {
        val answer = xtreamObject(
            source, "get_short_epg",
            mapOf("stream_id" to streamId, "limit" to limit.toString()),
        )
        val rows = answer.optJSONArray("epg_listings") ?: return emptyList()
        return (0 until rows.length()).map { index ->
            val row = rows.getJSONObject(index)
            val listing = EpgListing(
                title = IptvParse.unwrapWords(row.optString("title")),
                description = IptvParse.unwrapWords(row.optString("description")),
                startSec = row.optString("start_timestamp").toLongOrNull()
                    ?: row.optLong("start_timestamp"),
                endSec = row.optString("end_timestamp").toLongOrNull()
                    ?: row.optLong("end_timestamp"),
                nowPlaying = row.opt("now_playing")?.toString() == "1",
                archive = row.opt("has_archive")?.toString() == "1",
            )
            listing to row.optString("start").ifBlank { null }
        }
    }

    private fun parseCategories(rows: JSONArray): List<IptvCategory> =
        (0 until rows.length()).map { index ->
            val row = rows.getJSONObject(index)
            IptvCategory(
                id = row.optString("category_id"),
                name = row.optString("category_name").ifBlank { "·" },
            )
        }

    private suspend fun post(path: String, payload: JSONObject): String =
        withContext(Dispatchers.IO) {
            val connection = URL(baseUrl.trimEnd('/') + path)
                .openConnection() as HttpURLConnection
            try {
                connection.requestMethod = "POST"
                connection.connectTimeout = 10_000
                connection.readTimeout = 20_000
                connection.doOutput = true
                connection.setRequestProperty("Content-Type", "application/json")
                connection.setRequestProperty("Accept", "application/json, text/plain")
                connection.outputStream.use {
                    it.write(payload.toString().toByteArray(Charsets.UTF_8))
                }
                val code = connection.responseCode
                val text = (
                    if (code in 200..299) connection.inputStream else connection.errorStream
                    )?.bufferedReader()?.readText().orEmpty()
                if (code !in 200..299) {
                    val message = runCatching { JSONObject(text).optString("error") }
                        .getOrNull()?.takeIf { it.isNotBlank() }
                        ?: "The gate answered $code."
                    throw IptvFailure(message)
                }
                text
            } catch (e: IptvFailure) {
                throw e
            } catch (e: Exception) {
                throw IptvFailure("The road to the gate is closed just now.")
            } finally {
                connection.disconnect()
            }
        }

    class IptvFailure(message: String) : Exception(message)
}
