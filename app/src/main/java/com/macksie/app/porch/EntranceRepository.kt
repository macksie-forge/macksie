package com.macksie.app.porch

import com.macksie.app.herald.HeraldPiece
import com.macksie.app.herald.HeraldWire
import com.macksie.app.herald.MyColumn
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.io.File
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder

/**
 * The porch: the entrance's public world, read anonymously.
 *
 * The website (macksie.com, the Node entrance on OVH) serves a set
 * of public reading rooms to anyone — no key, no account, no
 * tracking. This repository is the app's client for exactly those
 * rooms and nothing else. It is a SEPARATE client from the Core's:
 * two base URLs, two worlds, and a path must never wander across
 * them (the entrance's /api/v1/boards is the trolls' ▦ shelf; the
 * Core's /api/v1/boards is the members' seed boards — same path,
 * different houses; see APP-OPEN-WORLD.md §1).
 *
 * No session is ever attached to these requests. The one write
 * this client carries is the Herald's mask column, which attaches
 * no session because the road itself is keyless. A failure is a
 * failure: rooms render dim with their reason, never with invented
 * content. The one cache is the Library shelf — a static list,
 * cached so the shelf can be read with the road closed, and always
 * labelled as last-seen when served from the cache.
 */

/** One work on the Library shelf. Nothing is hosted by Macksie:
 *  [source] is the work's own page at its source. */
data class LibraryWork(
    val id: String,
    val kind: String,
    val title: String,
    val author: String,
    val year: Int?,
    val license: String,
    val licenseNote: String,
    val source: String,
    val sourceName: String,
)

/** The Library shelf as read: the works, and whether this reading
 *  came from the phone's cache because the road was closed. */
data class LibraryShelf(
    val works: List<LibraryWork>,
    val fromCache: Boolean,
)

/**
 * The Bank stone's public view — the same view the website serves,
 * so the app and the site can never disagree in public. While
 * [configured] is false the stone is unlit: no address, no figures,
 * and this view invents none.
 */
data class BankView(
    val configured: Boolean,
    val readable: Boolean = false,
    val address: String? = null,
    val balanceSats: Long? = null,
    val btc: Double? = null,
    val incomingSats: Long? = null,
    val gifts: Int? = null,
    val usdPrice: Double? = null,
    val usdStale: Boolean = false,
    val usdValue: Double? = null,
    val splitFraction: Double? = null,
    val multisigTrigger: Boolean = false,
    val stale: Boolean = false,
)

/** One post on a public wall (the troll board, the Plaza, the
 *  Commons, or a board's own wall). The words are the poster's. */
data class PublicPost(
    val id: String,
    val name: String,
    val text: String,
    val createdAt: String,
    val mediaKind: String?,
    val mediaUrl: String?,
    val durationSec: Int?,
    val marksTotal: Int,
    /** Per-kind tallies (blade/candle/skull), for the mark row. */
    val marksByKind: Map<String, Int> = emptyMap(),
    val placedBy: String?,
)

/** One troll-built board on the ▦ shelf. */
data class PublicBoard(
    val id: String,
    val title: String,
    val about: String,
    val host: String,
    val live: Boolean,
    val streak: Int,
    val streakGoal: Int,
    val placed: Int,
)

/** A board read with its placed posts. */
data class PublicBoardPosts(
    val board: PublicBoard,
    val posts: List<PublicPost>,
)

/** One world in the Forge window: a repository the window is
 *  allowed to look into. [head] is its current moment, null when
 *  the world stands empty. */
data class ForgeWorld(
    val slug: String,
    val head: String?,
    val empty: Boolean,
)

/** One timeline (a branch) in a Forge world. [ahead]/[behind] are
 *  its distance from the default road; null when the window does
 *  not claim to know. */
data class ForgeTimeline(
    val name: String,
    val head: String?,
    val lastCommitAt: Long,
    val current: Boolean,
    val isDefault: Boolean,
    val ahead: Int?,
    val behind: Int?,
    val diverged: Boolean?,
)

/** A world's timelines, or its honest emptiness. */
data class ForgeTimelines(
    val empty: Boolean,
    val defaultBranch: String?,
    val timelines: List<ForgeTimeline>,
)

/** One moment (a commit) in the window. The words are the maker's. */
data class ForgeMoment(
    val sha: String,
    val parents: List<String>,
    val author: String,
    val email: String,
    val authorAt: Long,
    val committerAt: Long,
    val subject: String,
    val body: String,
)

/** One page of a timeline's moments. */
data class ForgeMomentsPage(
    val moments: List<ForgeMoment>,
    val hasMore: Boolean,
    val timeline: String,
)

/** One milestone (a tag) in a world. */
data class ForgeMilestone(
    val name: String,
    val target: String,
    val createdAt: Long?,
    val note: String,
)

/** One entry in a moment's tree. */
data class ForgeTreeEntry(
    val mode: String,
    val kind: String,
    val sha: String,
    val size: Long?,
    val name: String,
)

/** A moment's tree at one path, entries trees-first (the
 *  window's own ordering). */
data class ForgeTree(
    val sha: String,
    val path: String,
    val entries: List<ForgeTreeEntry>,
)

/** A file read at a moment. A binary file is named with its size
 *  only — [text] null, never rendered (the window's own law). */
data class ForgeFile(
    val sha: String,
    val path: String,
    val binary: Boolean,
    val bytes: Long,
    val text: String?,
    val truncated: Boolean,
)

/** A moment's change, as the window shows it. [note] carries the
 *  window's own word when the display redacted anything. */
data class ForgeDiff(
    val sha: String,
    val diff: String,
    val truncated: Boolean,
    val secretsRedacted: Int,
    val note: String?,
)

interface EntranceRepository {
    /** The Library shelf. Falls back to the cached shelf (marked
     *  as such) when the road is closed; throws when there is
     *  neither road nor cache. */
    suspend fun library(): LibraryShelf

    /** The Bank stone's public view. */
    suspend fun bank(): BankView

    /** The ▦ shelf: boards that stand, newest first. */
    suspend fun boards(): List<PublicBoard>

    /** One board and the posts the Table has placed on it. */
    suspend fun boardPosts(boardId: String): PublicBoardPosts

    /** The Plaza: posts the Table has placed there. */
    suspend fun plaza(): List<PublicPost>

    /** The Commons: posts the Table has placed there. */
    suspend fun commons(): List<PublicPost>

    /** The troll board: every visible troll post, placed or not. */
    suspend fun trollBoard(): List<PublicPost>

    /** The Ivy's wall: the video stones the Table has placed
     *  (completion item (b)). */
    suspend fun ivy(): List<PublicPost>

    /** The Harp's wall: the audio stones the Table has placed. */
    suspend fun harp(): List<PublicPost>

    /** A room-relative address made whole against the entrance's
     *  base (media addresses arrive as paths). */
    fun absolute(path: String): String

    /** The Forge window's worlds — the repositories the window
     *  may look into, and nothing else. */
    suspend fun forgeWorlds(): List<ForgeWorld>

    /** One world's timelines (its branches), or its emptiness. */
    suspend fun forgeTimelines(slug: String): ForgeTimelines

    /** One page of a timeline's moments, newest first. */
    suspend fun forgeMoments(
        slug: String,
        timeline: String,
        limit: Int = 30,
        offset: Int = 0,
    ): ForgeMomentsPage

    /** One moment, read whole. */
    suspend fun forgeMoment(slug: String, sha: String): ForgeMoment

    /** One moment's change (its diff), as the window shows it. */
    suspend fun forgeDiff(slug: String, sha: String): ForgeDiff

    /** One world's milestones (its tags). */
    suspend fun forgeMilestones(slug: String): List<ForgeMilestone>

    /** A moment's tree at [path] ("" is the tree's root). */
    suspend fun forgeTree(slug: String, sha: String, path: String = ""): ForgeTree

    /** A file read at a moment. */
    suspend fun forgeFile(slug: String, sha: String, path: String): ForgeFile

    /** One podcast feed's raw document, fetched through the
     *  entrance's gated feed road (rss.js): one address at a
     *  time, SSRF-disciplined, remembered by no one. The shelf
     *  itself never travels — only this one address does. */
    suspend fun feed(feedUrl: String): String

    /** The Herald's Soapbox column: the pieces that stand, newest
     *  first, read anonymously like everything else on the porch. */
    suspend fun heraldColumn(): List<HeraldPiece>

    /** Stand and write under a mask: the Herald's one keyless
     *  write. The piece is born held for the Round Table; the
     *  answer is the author's own view of it. The server's
     *  sentences rule — a refusal arrives as an [EntranceFailure]
     *  carrying its words. */
    suspend fun heraldMaskColumn(title: String, body: String, name: String): MyColumn
}

class HttpEntranceRepository(
    private val baseUrl: String,
    private val cacheDir: File? = null,
) : EntranceRepository {

    override suspend fun library(): LibraryShelf {
        val cacheFile = cacheDir?.let { File(it, "library.json") }
        return try {
            val text = getText("/api/v1/library")
            if (cacheFile != null) {
                runCatching {
                    cacheFile.parentFile?.mkdirs()
                    cacheFile.writeText(text)
                }
            }
            LibraryShelf(parseShelf(JSONObject(text)), fromCache = false)
        } catch (e: Exception) {
            val cached = cacheFile?.takeIf { it.isFile }?.let {
                runCatching { JSONObject(it.readText()) }.getOrNull()
            }
            if (cached != null) {
                LibraryShelf(parseShelf(cached), fromCache = true)
            } else {
                throw e
            }
        }
    }

    override suspend fun bank(): BankView {
        val json = get("/api/v1/bank")
        if (!json.optBoolean("configured")) return BankView(configured = false)
        if (!json.optBoolean("readable")) {
            return BankView(
                configured = true,
                readable = false,
                address = json.optString("address").ifBlank { null },
            )
        }
        return BankView(
            configured = true,
            readable = true,
            address = json.optString("address").ifBlank { null },
            balanceSats = if (json.has("balance_sats")) json.optLong("balance_sats") else null,
            btc = if (json.has("btc")) json.optDouble("btc") else null,
            incomingSats = if (json.has("incoming_sats")) json.optLong("incoming_sats") else null,
            gifts = if (json.has("gifts")) json.optInt("gifts") else null,
            usdPrice = if (json.has("usd_price") && !json.isNull("usd_price")) json.optDouble("usd_price") else null,
            usdStale = json.optBoolean("usd_stale"),
            usdValue = if (json.has("usd_value") && !json.isNull("usd_value")) json.optDouble("usd_value") else null,
            splitFraction = if (json.has("split_fraction") && !json.isNull("split_fraction")) json.optDouble("split_fraction") else null,
            multisigTrigger = json.optBoolean("multisig_trigger"),
            stale = json.optBoolean("stale"),
        )
    }

    override suspend fun boards(): List<PublicBoard> {
        val json = get("/api/v1/boards")
        val boardsJson = json.optJSONArray("boards") ?: return emptyList()
        return (0 until boardsJson.length()).map { parseBoard(boardsJson.getJSONObject(it)) }
    }

    override suspend fun boardPosts(boardId: String): PublicBoardPosts {
        val encoded = URLEncoder.encode(boardId, "UTF-8")
        val json = get("/api/v1/boards/posts?id=$encoded")
        return PublicBoardPosts(
            board = parseBoard(json.getJSONObject("board")),
            posts = parsePosts(json),
        )
    }

    override suspend fun plaza(): List<PublicPost> = parsePosts(get("/api/v1/trolls/plaza"))

    override suspend fun commons(): List<PublicPost> = parsePosts(get("/api/v1/trolls/commons"))

    override suspend fun ivy(): List<PublicPost> = parsePosts(get("/api/v1/trolls/ivy"))

    override suspend fun harp(): List<PublicPost> = parsePosts(get("/api/v1/trolls/harp"))

    override fun absolute(path: String): String =
        if (path.startsWith("http://") || path.startsWith("https://")) path
        else baseUrl.trimEnd('/') + path

    override suspend fun trollBoard(): List<PublicPost> = parsePosts(get("/api/v1/trolls/board"))

    override suspend fun forgeWorlds(): List<ForgeWorld> {
        val json = get("/api/forge/v1/worlds")
        val worldsJson = json.optJSONArray("worlds") ?: return emptyList()
        return (0 until worldsJson.length()).map { index ->
            val world = worldsJson.getJSONObject(index)
            ForgeWorld(
                slug = world.optString("slug"),
                head = if (world.has("head") && !world.isNull("head")) {
                    world.optString("head").ifBlank { null }
                } else {
                    null
                },
                empty = world.optBoolean("empty"),
            )
        }
    }

    override suspend fun forgeTimelines(slug: String): ForgeTimelines {
        val json = get("/api/forge/v1/worlds/$slug/timelines")
        val timelinesJson = json.optJSONArray("timelines") ?: return ForgeTimelines(
            empty = json.optBoolean("empty"),
            defaultBranch = null,
            timelines = emptyList(),
        )
        return ForgeTimelines(
            empty = json.optBoolean("empty"),
            defaultBranch = if (json.has("defaultBranch") && !json.isNull("defaultBranch")) {
                json.optString("defaultBranch").ifBlank { null }
            } else {
                null
            },
            timelines = (0 until timelinesJson.length()).map { index ->
                val timeline = timelinesJson.getJSONObject(index)
                ForgeTimeline(
                    name = timeline.optString("name"),
                    head = timeline.optString("head").ifBlank { null },
                    lastCommitAt = timeline.optLong("lastCommitAt"),
                    current = timeline.optBoolean("current"),
                    isDefault = timeline.optBoolean("isDefault"),
                    ahead = if (timeline.has("ahead") && !timeline.isNull("ahead")) {
                        timeline.optInt("ahead")
                    } else {
                        null
                    },
                    behind = if (timeline.has("behind") && !timeline.isNull("behind")) {
                        timeline.optInt("behind")
                    } else {
                        null
                    },
                    diverged = if (timeline.has("diverged") && !timeline.isNull("diverged")) {
                        timeline.optBoolean("diverged")
                    } else {
                        null
                    },
                )
            },
        )
    }

    override suspend fun forgeMoments(
        slug: String,
        timeline: String,
        limit: Int,
        offset: Int,
    ): ForgeMomentsPage {
        val encoded = URLEncoder.encode(timeline, "UTF-8")
        val json = get("/api/forge/v1/worlds/$slug/moments?timeline=$encoded&limit=$limit&offset=$offset")
        return ForgeMomentsPage(
            moments = parseForgeMoments(json),
            hasMore = json.optBoolean("hasMore"),
            timeline = json.optString("timeline"),
        )
    }

    override suspend fun forgeMoment(slug: String, sha: String): ForgeMoment =
        parseForgeMoment(get("/api/forge/v1/worlds/$slug/moments/$sha").getJSONObject("moment"))

    override suspend fun forgeDiff(slug: String, sha: String): ForgeDiff {
        val json = get("/api/forge/v1/worlds/$slug/diff/$sha")
        return ForgeDiff(
            sha = json.optString("sha"),
            diff = json.optString("diff"),
            truncated = json.optBoolean("truncated"),
            secretsRedacted = json.optInt("secretsRedacted"),
            note = if (json.has("note") && !json.isNull("note")) {
                json.optString("note").ifBlank { null }
            } else {
                null
            },
        )
    }

    override suspend fun forgeMilestones(slug: String): List<ForgeMilestone> {
        val json = get("/api/forge/v1/worlds/$slug/milestones")
        val milestonesJson = json.optJSONArray("milestones") ?: return emptyList()
        return (0 until milestonesJson.length()).map { index ->
            val milestone = milestonesJson.getJSONObject(index)
            ForgeMilestone(
                name = milestone.optString("name"),
                target = milestone.optString("target"),
                createdAt = if (milestone.has("createdAt") && !milestone.isNull("createdAt")) {
                    milestone.optLong("createdAt")
                } else {
                    null
                },
                note = milestone.optString("note"),
            )
        }
    }

    override suspend fun forgeTree(slug: String, sha: String, path: String): ForgeTree {
        val encoded = URLEncoder.encode(path, "UTF-8")
        val json = get("/api/forge/v1/worlds/$slug/tree/$sha?path=$encoded")
        val entriesJson = json.optJSONArray("entries") ?: return ForgeTree(
            sha = json.optString("sha"),
            path = json.optString("path"),
            entries = emptyList(),
        )
        return ForgeTree(
            sha = json.optString("sha"),
            path = json.optString("path"),
            entries = (0 until entriesJson.length()).map { index ->
                val entry = entriesJson.getJSONObject(index)
                ForgeTreeEntry(
                    mode = entry.optString("mode"),
                    kind = entry.optString("kind"),
                    sha = entry.optString("sha"),
                    size = if (entry.has("size") && !entry.isNull("size")) {
                        entry.optLong("size")
                    } else {
                        null
                    },
                    name = entry.optString("name"),
                )
            },
        )
    }

    override suspend fun forgeFile(slug: String, sha: String, path: String): ForgeFile {
        val encoded = URLEncoder.encode(path, "UTF-8")
        val json = get("/api/forge/v1/worlds/$slug/file/$sha?path=$encoded")
        return ForgeFile(
            sha = json.optString("sha"),
            path = json.optString("path"),
            binary = json.optBoolean("binary"),
            bytes = json.optLong("bytes"),
            text = if (json.has("text") && !json.isNull("text")) json.optString("text") else null,
            truncated = json.optBoolean("truncated"),
        )
    }

    override suspend fun feed(feedUrl: String): String =
        getText("/api/v1/rss?url=" + URLEncoder.encode(feedUrl, "UTF-8"))

    override suspend fun heraldColumn(): List<HeraldPiece> {
        val json = get("/api/v1/trolls/herald")
        val columns = json.optJSONArray("columns") ?: return emptyList()
        return (0 until columns.length()).map {
            HeraldWire.parsePiece(columns.getJSONObject(it))
        }
    }

    override suspend fun heraldMaskColumn(
        title: String,
        body: String,
        name: String,
    ): MyColumn {
        val payload = JSONObject()
            .put("title", title)
            .put("body", body)
            .put("name", name)
        val json = JSONObject(postText("/api/v1/trolls/herald", payload))
        return HeraldWire.parseOwnColumn(json.getJSONObject("column"))
    }

    private fun parseForgeMoments(json: JSONObject): List<ForgeMoment> {
        val momentsJson = json.optJSONArray("moments") ?: return emptyList()
        return (0 until momentsJson.length()).map { parseForgeMoment(momentsJson.getJSONObject(it)) }
    }

    private fun parseForgeMoment(moment: JSONObject): ForgeMoment {
        val parentsJson = moment.optJSONArray("parents")
        return ForgeMoment(
            sha = moment.optString("sha"),
            parents = if (parentsJson == null) {
                emptyList()
            } else {
                (0 until parentsJson.length()).map { parentsJson.optString(it) }
            },
            author = moment.optString("author"),
            email = moment.optString("email"),
            authorAt = moment.optLong("authorAt"),
            committerAt = moment.optLong("committerAt"),
            subject = moment.optString("subject"),
            body = moment.optString("body"),
        )
    }

    private fun parseMarks(post: JSONObject): Map<String, Int> {
        val marks = post.optJSONObject("marks") ?: return emptyMap()
        val out = mutableMapOf<String, Int>()
        for (kind in listOf("blade", "candle", "skull")) {
            val n = marks.optInt(kind)
            if (n > 0) out[kind] = n
        }
        return out
    }

    private fun parseShelf(json: JSONObject): List<LibraryWork> {
        val shelfJson = json.optJSONArray("shelf") ?: return emptyList()
        return (0 until shelfJson.length()).map { index ->
            val work = shelfJson.getJSONObject(index)
            LibraryWork(
                id = work.optString("id"),
                kind = work.optString("kind"),
                title = work.optString("title"),
                author = work.optString("author"),
                year = if (work.has("year") && !work.isNull("year")) work.optInt("year") else null,
                license = work.optString("license"),
                licenseNote = work.optString("licenseNote"),
                source = work.optString("source"),
                sourceName = work.optString("sourceName"),
            )
        }
    }

    private fun parseBoard(json: JSONObject): PublicBoard = PublicBoard(
        id = json.optString("id"),
        title = json.optString("title"),
        about = json.optString("about"),
        host = json.optString("host"),
        live = json.optBoolean("live"),
        streak = json.optInt("streak"),
        streakGoal = json.optInt("streakGoal", 33),
        placed = json.optInt("placed"),
    )

    private fun parsePosts(json: JSONObject): List<PublicPost> {
        val postsJson = json.optJSONArray("posts") ?: return emptyList()
        return (0 until postsJson.length()).map { index ->
            val post = postsJson.getJSONObject(index)
            val media = if (post.has("media") && !post.isNull("media")) post.optJSONObject("media") else null
            PublicPost(
                id = post.optString("id"),
                name = post.optString("name"),
                text = post.optString("text"),
                createdAt = post.optString("createdAt"),
                mediaKind = media?.optString("kind")?.ifBlank { null },
                mediaUrl = media?.optString("url")?.ifBlank { null },
                durationSec = media?.let {
                    if (it.has("durationSec") && !it.isNull("durationSec")) it.optInt("durationSec") else null
                },
                marksTotal = post.optInt("markTotal"),
                marksByKind = parseMarks(post),
                placedBy = post.optString("placedBy").ifBlank { null },
            )
        }
    }

    private suspend fun get(path: String): JSONObject = JSONObject(getText(path))

    /** An anonymous GET. No session, no cookie, no header beyond
     *  the accept — the porch asks for nothing and offers nothing. */
    private suspend fun getText(path: String): String = withContext(Dispatchers.IO) {
        val connection = URL(baseUrl.trimEnd('/') + path)
            .openConnection() as HttpURLConnection
        try {
            connection.requestMethod = "GET"
            connection.connectTimeout = 10_000
            connection.readTimeout = 15_000
            connection.setRequestProperty("Accept", "application/json")
            val code = connection.responseCode
            val text = (
                if (code in 200..299) connection.inputStream else connection.errorStream
                )?.bufferedReader()?.readText().orEmpty()
            if (code !in 200..299) {
                val message = runCatching {
                    JSONObject(text).optString("error")
                }.getOrNull()?.takeIf { it.isNotBlank() }
                    ?: "The entrance answered $code."
                throw EntranceFailure(code, message)
            }
            text
        } catch (e: java.io.IOException) {
            throw EntranceFailure(0, "The road to the entrance is closed just now.")
        } finally {
            connection.disconnect()
        }
    }

    /** A keyless POST of one JSON body — the mask column's road.
     *  No session, no cookie, no authorization header: the road
     *  itself is keyless by design, and the answer's own error
     *  sentence rides the failure, exactly as on the GET road. */
    private suspend fun postText(path: String, body: JSONObject): String =
        withContext(Dispatchers.IO) {
            val connection = URL(baseUrl.trimEnd('/') + path)
                .openConnection() as HttpURLConnection
            try {
                connection.requestMethod = "POST"
                connection.connectTimeout = 10_000
                connection.readTimeout = 15_000
                connection.setRequestProperty("Accept", "application/json")
                connection.doOutput = true
                connection.setRequestProperty("Content-Type", "application/json")
                connection.outputStream.use {
                    it.write(body.toString().toByteArray(Charsets.UTF_8))
                }
                val code = connection.responseCode
                val text = (
                    if (code in 200..299) connection.inputStream else connection.errorStream
                    )?.bufferedReader()?.readText().orEmpty()
                if (code !in 200..299) {
                    val message = runCatching {
                        JSONObject(text).optString("error")
                    }.getOrNull()?.takeIf { it.isNotBlank() }
                        ?: "The entrance answered $code."
                    throw EntranceFailure(code, message)
                }
                text
            } catch (e: EntranceFailure) {
                throw e
            } catch (e: java.io.IOException) {
                throw EntranceFailure(0, "The road to the entrance is closed just now.")
            } finally {
                connection.disconnect()
            }
        }

    class EntranceFailure(val code: Int, message: String) : Exception(message)
}

/**
 * Offline stand-in for UI work: an honest miniature — two works, an
 * unlit stone, empty walls. It invents no public record; the empty
 * rooms say they are empty, exactly as the live ones do today.
 */
class FakeEntranceRepository : EntranceRepository {
    override suspend fun library(): LibraryShelf = LibraryShelf(
        works = listOf(
            LibraryWork(
                id = "alice-in-wonderland", kind = "book",
                title = "Alice's Adventures in Wonderland", author = "Lewis Carroll",
                year = 1865, license = "Public domain",
                licenseNote = "Project Gutenberg marks this eBook \"Public domain in the USA.\"",
                source = "https://www.gutenberg.org/ebooks/11", sourceName = "Project Gutenberg",
            ),
            LibraryWork(
                id = "sherlock-holmes", kind = "book",
                title = "The Adventures of Sherlock Holmes", author = "Arthur Conan Doyle",
                year = 1892, license = "Public domain",
                licenseNote = "Project Gutenberg marks this eBook \"Public domain in the USA.\"",
                source = "https://www.gutenberg.org/ebooks/1661", sourceName = "Project Gutenberg",
            ),
        ),
        fromCache = false,
    )

    override suspend fun bank(): BankView = BankView(configured = false)

    override suspend fun boards(): List<PublicBoard> = emptyList()

    override suspend fun boardPosts(boardId: String): PublicBoardPosts =
        throw NoSuchElementException("No such board stands.")

    override suspend fun plaza(): List<PublicPost> = emptyList()

    override suspend fun commons(): List<PublicPost> = emptyList()

    override suspend fun trollBoard(): List<PublicPost> = emptyList()

    override suspend fun ivy(): List<PublicPost> = emptyList()

    override suspend fun harp(): List<PublicPost> = emptyList()

    override fun absolute(path: String): String = path

    override suspend fun forgeWorlds(): List<ForgeWorld> = listOf(
        ForgeWorld(slug = "macksie-entrance", head = null, empty = true),
    )

    override suspend fun forgeTimelines(slug: String): ForgeTimelines =
        ForgeTimelines(empty = true, defaultBranch = null, timelines = emptyList())

    override suspend fun forgeMoments(
        slug: String,
        timeline: String,
        limit: Int,
        offset: Int,
    ): ForgeMomentsPage = ForgeMomentsPage(emptyList(), hasMore = false, timeline = timeline)

    override suspend fun forgeMoment(slug: String, sha: String): ForgeMoment =
        throw NoSuchElementException("No such moment in this world.")

    override suspend fun forgeDiff(slug: String, sha: String): ForgeDiff =
        throw NoSuchElementException("No such moment in this world.")

    override suspend fun forgeMilestones(slug: String): List<ForgeMilestone> = emptyList()

    override suspend fun forgeTree(slug: String, sha: String, path: String): ForgeTree =
        ForgeTree(sha = sha, path = path, entries = emptyList())

    override suspend fun forgeFile(slug: String, sha: String, path: String): ForgeFile =
        ForgeFile(sha = sha, path = path, binary = false, bytes = 0, text = "", truncated = false)

    override suspend fun feed(feedUrl: String): String =
        throw HttpEntranceRepository.EntranceFailure(
            0,
            "The road to the entrance is closed just now.",
        )

    override suspend fun heraldColumn(): List<HeraldPiece> = emptyList()

    override suspend fun heraldMaskColumn(
        title: String,
        body: String,
        name: String,
    ): MyColumn = MyColumn(
        id = "sandbox-column",
        title = title,
        body = body,
        name = name,
        authorKind = "mask",
        by = null,
        createdAt = "2026-11-30",
        marks = mapOf("blade" to 0, "candle" to 0, "skull" to 0),
        markTotal = 0,
        placedBy = null,
        placedAt = null,
        status = "held",
        wasPublic = false,
        rejectedBy = null,
        rejectedAt = null,
    )
}
