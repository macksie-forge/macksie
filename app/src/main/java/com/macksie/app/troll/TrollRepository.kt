package com.macksie.app.troll

import android.content.Context
import com.macksie.app.herald.HeraldWire
import com.macksie.app.herald.MyColumn
import com.macksie.app.security.KeystoreCrypto
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLDecoder

/**
 * The troll key (APP-OPEN-WORLD.md Slice 2): the lesser key of the
 * kingdom, held natively in the app.
 *
 * A troll account is REAL — email + password + recovery, claimed at
 * the entrance (the website's house), never at the Core. The session
 * is a single bearer token, accepted by every troll road as
 * `Authorization: Bearer`; the entrance returns it in the login (and
 * reset) response body as well as the cookie, because a native
 * client cannot ride cookies cleanly. Login ROTATES the key: a
 * second sign-in anywhere kills the first's token, so a 401 here is
 * a normal death, not an error to hide — the key is dropped and the
 * mask is asked to enter again.
 *
 * The key rests on the phone Keystore-wrapped (see [KeystoreCrypto]),
 * in its own store, beside — and never mixed with — the member
 * session: two keys, two houses, two base URLs, two stores.
 */

/** The key as held: whose mask, and the bearer token itself. */
data class TrollKey(val name: String, val token: String)

/** The small pouch, honestly counted (the entrance's quotaFor). */
data class TrollQuota(
    val postsUsed: Int,
    val postsCap: Int,
    val postsLeft: Int,
    /** Thirds of the day's rope already spent (0–3). */
    val postsPips: Int,
    val mediaBytes: Long,
    val mediaCapBytes: Long,
    /** Thirds of the 33 MiB store already filled (0–3). */
    val mediaPips: Int,
)

/** One board petition, as the Table leaves it. */
data class BoardProposal(
    val id: String,
    val title: String,
    val about: String,
    /** open | opened | declined */
    val status: String,
    val decidedBy: String?,
    val boardId: String?,
)

/** One board the mask hosts (or hosted — the fallen stay in the record). */
data class TrollBoard(
    val id: String,
    val title: String,
    val about: String,
    /** open | live | fallen */
    val status: String,
    val live: Boolean,
    val streak: Int,
    val streakGoal: Int,
    val placed: Int,
    val removals: Int,
    val removalsGoal: Int,
)

data class TrollBoardsSummary(
    val canPropose: Boolean,
    val openProposal: BoardProposal?,
    val hosted: Int,
    val live: Int,
)

data class TrollBoards(
    val reputation: Int,
    val canPropose: Boolean,
    val proposals: List<BoardProposal>,
    val hosted: List<TrollBoard>,
)

/** A claim the Table minted at a grant, as /me reports it: the
 *  record only — never the token. The token is shown exactly once,
 *  by the reveal, and lives nowhere on disk. */
data class TrollClaim(
    val id: String,
    /** minted | redeemed | revoked */
    val status: String,
    val revealed: Boolean,
    val expiresAt: String,
)

/** The mask's own face, from GET /api/v1/trolls/me. */
data class TrollMe(
    val name: String,
    /** The Channels source this mask has kept in its own troll
     *  record (completion item (b); the website's ⚿ stone), when
     *  it has. The entrance keeps it in the mask's record only —
     *  never in any served address. */
    val iptvSource: com.macksie.app.iptv.IptvSource? = null,
    /** The mask's own shop keeping, with the Table's marks on
     *  each listing (completion item (e) — every account holds a
     *  shop; a troll's new or changed wares are born held until
     *  the Table places them). Null until the mask keeps one. */
    val shop: com.macksie.app.shop.ShopKeeping? = null,
    val reputation: Int,
    val promoted: Boolean,
    val granted: Boolean,
    val canApply: Boolean,
    val hasPassword: Boolean,
    val quota: TrollQuota,
    val mailAddress: String,
    val mailUnread: Int,
    val boards: TrollBoardsSummary,
    /** The latest claim's record, when the Table has minted one. */
    val claim: TrollClaim? = null,
    /** The latest knock's state: open | granted | declined — null
     *  when the mask has never knocked. */
    val applicationStatus: String? = null,
)

/** One letter in the mask's kingdom box, as the inbox lists it. */
data class TrollLetter(
    val id: String,
    val from: String,
    val fromName: String,
    val to: String,
    val subject: String,
    val at: String,
    val read: Boolean,
    val snippet: String,
)

/** A letter opened: the listing's facts plus the body itself. */
data class TrollLetterFull(
    val letter: TrollLetter,
    val body: String,
)

/** The box as the inbox answers it: the mask's own address, the
 *  unread count, and the letters, newest first. */
data class TrollMailbox(
    val address: String,
    val unread: Int,
    val letters: List<TrollLetter>,
)

/** The one look at a claim: the sealed token itself, and the day
 *  it fades. Returned by the reveal only — shown once, kept by the
 *  troll, never stored by this app. */
data class RevealedClaim(
    val token: String,
    val expiresAt: String,
)

/**
 * One of the mask's own posts, in the state the settlement gives it:
 * waiting (visible, unplaced — ◔), placed (✶, and where), held by
 * reports (❚❚), or refused by the Table (✕). The public walls can
 * never show the last two; the poster still meets them here.
 */
data class MyPost(
    val id: String,
    val text: String,
    val createdAt: String,
    val mediaKind: String?,
    /** visible | held | rejected */
    val status: String,
    val placedPlaza: Boolean,
    val placedCommons: Boolean,
    val placedBoard: Boolean,
    val boardId: String?,
    val marks: Map<String, Int>,
    val markTotal: Int,
    val rejectedBy: String?,
) {
    val placed: Boolean get() = placedPlaza || placedCommons || placedBoard
    val waiting: Boolean get() = status == "visible" && !placed
}

/** An offering the bridge accepted, before it is posted. */
data class UploadedMedia(val id: String, val kind: String, val size: Long)

/** The tallies after a mark lands (the server answers with the post). */
data class PostMarks(val byKind: Map<String, Int>, val total: Int)

class TrollFailure(val code: Int, message: String) : Exception(message)

interface TrollRepository {
    /** The key currently held, or null. Death (a 401 anywhere)
     *  clears it: the flow falls back to null on its own. */
    val key: StateFlow<TrollKey?>

    /** Claim a mask. Double opt-in: the account stands `pending`
     *  until the emailed word is spoken, so this returns the
     *  entrance's message, not a key. */
    suspend fun signup(email: String, name: String, password: String): String

    /** Enter with email + password. Mints a fresh key (the old one,
     *  anywhere, dies) and holds it. */
    suspend fun login(email: String, password: String)

    /** Put the key down. There is no server logout road: the token
     *  is forgotten by this phone, and dies for good at the next
     *  login anywhere (rotation). */
    fun logout()

    /** Ask for the recovery letter. The answer is the same whether
     *  or not the address holds an account — no oracle. */
    suspend fun recover(email: String)

    /** Speak the recovery word (from the letter) with a new
     *  password. The reset mints a fresh key and this phone holds it. */
    suspend fun reset(token: String, password: String)

    /** Change the password, knowing the current one. */
    suspend fun setPassword(current: String, newPassword: String)

    suspend fun me(): TrollMe

    /** The mask's own posts, newest first, in all their states. */
    suspend fun myPosts(): List<MyPost>

    /** Upload one offering (raw bytes; the mime is the claim the
     *  bridge sniffs against). Settlement caps ride along: audio
     *  ≤ 3 MiB, video ≤ 9 MiB, ≤ 33 MiB stored in all. */
    suspend fun uploadMedia(bytes: ByteArray, mime: String): UploadedMedia

    suspend fun createPost(text: String, mediaId: String?, boardId: String?): MyPost

    /** Mark another troll's post: blade, candle, or skull. */
    suspend fun mark(postId: String, mark: String): PostMarks

    /** Report another troll's post. Returns true when this report
     *  was the one that held it (three distinct reports hold). */
    suspend fun report(postId: String, reason: String): Boolean

    /** Stand on the Herald's Soapbox under the key's frozen name:
     *  the piece stands at once. The answer is the author's own
     *  view of it. */
    suspend fun createColumn(title: String, body: String): MyColumn

    /** The mask's own Soapbox pieces, newest first, in all their
     *  states — standing, held, or refused. */
    suspend fun heraldMine(): List<MyColumn>

    /** Mark another writer's Soapbox piece: blade, candle, or skull. */
    suspend fun markColumn(columnId: String, mark: String): PostMarks

    /** Report another writer's Soapbox piece. Returns true when
     *  this report was the one that held it. */
    suspend fun reportColumn(columnId: String, reason: String): Boolean

    /** Petition the Table for a board (standing ≥ 3; one open
     *  petition at a time; never spends the post rope). */
    suspend fun proposeBoard(title: String, about: String): BoardProposal

    suspend fun myBoards(): TrollBoards

    /** The mask's box: its address, the unread count, the letters. */
    suspend fun mailInbox(): TrollMailbox

    /** Open one letter — the opening marks it read at the entrance. */
    suspend fun mailRead(id: String): TrollLetterFull

    /** Send a letter inside the kingdom (≤ 33 KiB; a box holds
     *  33). Returns the address it went to. */
    suspend fun mailSend(to: String, subject: String, body: String): String

    /** Knock: answer "Why do you knock?" (1–600 characters) before
     *  the Table. Standing 33 opens the question; the entrance
     *  enforces the rest, including the road back after a decline. */
    /** Keep a Channels source in this mask's own record, or
     *  clear it with null (POST /api/v1/trolls/iptv). */
    suspend fun setIptv(source: com.macksie.app.iptv.IptvSource?)

    /** Set the mask's whole shop keeping down at once
     *  (POST /api/v1/trolls/shop). The entrance keeps the
     *  Table's marks: unchanged listings keep their state, new
     *  or changed ones are born held. */
    suspend fun setShop(keeping: com.macksie.app.shop.ShopKeeping)

    /** Speak on the Pulse (POST /api/v1/trolls/announce). The
     *  word is born held; it flows when the Table places it. */
    suspend fun announceToPulse(title: String, words: String, listingId: String?)

    suspend fun apply(answer: String)

    /** The one look at the claim the Table minted at the grant.
     *  The entrance marks it shown and never shows it again — a
     *  second call refuses, in its own words. */
    suspend fun revealClaim(): RevealedClaim
}

/**
 * The key at rest: Keystore-wrapped in its own preferences file,
 * apart from the member session's store. Plaintext inside the wrap
 * is `name|token` — neither field can contain '|' (names forbid it;
 * tokens are base64url).
 */
class TrollKeyStore(context: Context) {
    private val prefs = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)

    fun save(key: TrollKey) {
        val plain = "${key.name}|${key.token}"
        prefs.edit()
            .putString(KEY_BLOB, KeystoreCrypto.encrypt(plain.toByteArray(Charsets.UTF_8)))
            .apply()
    }

    fun load(): TrollKey? {
        val blob = prefs.getString(KEY_BLOB, null) ?: return null
        return try {
            val parts = String(KeystoreCrypto.decrypt(blob), Charsets.UTF_8).split("|")
            require(parts.size == 2)
            TrollKey(name = parts[0], token = parts[1])
        } catch (e: Exception) {
            clear()
            null
        }
    }

    fun clear() {
        prefs.edit().remove(KEY_BLOB).apply()
    }

    private companion object {
        const val PREFS = "macksie.troll"
        const val KEY_BLOB = "key_blob_v1"
    }
}

class HttpTrollRepository(
    private val baseUrl: String,
    private val store: TrollKeyStore,
) : TrollRepository {

    private val _key = MutableStateFlow(store.load())
    override val key: StateFlow<TrollKey?> = _key.asStateFlow()

    override suspend fun signup(email: String, name: String, password: String): String {
        val reply = call(
            "POST", "/api/v1/trolls/signup",
            jsonBody = JSONObject()
                .put("email", email)
                .put("name", name)
                .put("password", password)
                .put("consent", true),
            auth = false,
        )
        return reply.json.optString("message")
            .ifBlank { "Almost there — check your inbox and speak the word." }
    }

    override suspend fun login(email: String, password: String) {
        val reply = call(
            "POST", "/api/v1/trolls/login",
            jsonBody = JSONObject().put("email", email).put("password", password),
            auth = false,
        )
        holdKey(reply, fallbackName = "")
    }

    override fun logout() {
        store.clear()
        _key.value = null
    }

    override suspend fun recover(email: String) {
        call(
            "POST", "/api/v1/trolls/recover",
            jsonBody = JSONObject().put("email", email),
            auth = false,
        )
    }

    override suspend fun reset(token: String, password: String) {
        val reply = call(
            "POST", "/api/v1/trolls/reset",
            jsonBody = JSONObject().put("token", token).put("password", password),
            auth = false,
        )
        holdKey(reply, fallbackName = _key.value?.name ?: "")
    }

    override suspend fun setPassword(current: String, newPassword: String) {
        call(
            "POST", "/api/v1/trolls/set-password",
            jsonBody = JSONObject().put("current", current).put("password", newPassword),
        )
    }

    override suspend fun me(): TrollMe = parseMe(call("GET", "/api/v1/trolls/me").json)

    override suspend fun myPosts(): List<MyPost> {
        val json = call("GET", "/api/v1/trolls/posts/mine").json
        val posts = json.optJSONArray("posts") ?: return emptyList()
        return (0 until posts.length()).map { parseMyPost(posts.getJSONObject(it)) }
    }

    override suspend fun uploadMedia(bytes: ByteArray, mime: String): UploadedMedia {
        val reply = call(
            "POST", "/api/v1/trolls/media",
            rawBody = bytes, rawType = mime, readTimeoutMs = 90_000,
        )
        return UploadedMedia(
            id = reply.json.getString("id"),
            kind = reply.json.optString("kind"),
            size = reply.json.optLong("size", bytes.size.toLong()),
        )
    }

    override suspend fun createPost(text: String, mediaId: String?, boardId: String?): MyPost {
        val body = JSONObject().put("text", text)
        if (mediaId != null) body.put("mediaId", mediaId)
        if (boardId != null) body.put("boardId", boardId)
        val reply = call("POST", "/api/v1/trolls/posts", jsonBody = body)
        return parseMyPost(reply.json.getJSONObject("post"), status = "visible")
    }

    override suspend fun mark(postId: String, mark: String): PostMarks {
        val reply = call(
            "POST", "/api/v1/trolls/posts/$postId/marks",
            jsonBody = JSONObject().put("mark", mark),
        )
        val post = reply.json.getJSONObject("post")
        return PostMarks(parseMarks(post), post.optInt("markTotal"))
    }

    override suspend fun report(postId: String, reason: String): Boolean {
        val reply = call(
            "POST", "/api/v1/trolls/posts/$postId/report",
            jsonBody = JSONObject().put("reason", reason),
        )
        return reply.json.optBoolean("held")
    }

    override suspend fun createColumn(title: String, body: String): MyColumn {
        val reply = call(
            "POST", "/api/v1/trolls/herald",
            jsonBody = JSONObject().put("title", title).put("body", body),
        )
        return HeraldWire.parseOwnColumn(reply.json.getJSONObject("column"))
    }

    override suspend fun heraldMine(): List<MyColumn> {
        val json = call("GET", "/api/v1/trolls/herald/mine").json
        val columns = json.optJSONArray("columns") ?: return emptyList()
        return (0 until columns.length()).map {
            HeraldWire.parseOwnColumn(columns.getJSONObject(it))
        }
    }

    override suspend fun markColumn(columnId: String, mark: String): PostMarks {
        val reply = call(
            "POST", "/api/v1/trolls/herald/$columnId/marks",
            jsonBody = JSONObject().put("mark", mark),
        )
        val column = reply.json.getJSONObject("column")
        val piece = HeraldWire.parsePiece(column)
        return PostMarks(parseMarks(column), piece.markTotal)
    }

    override suspend fun reportColumn(columnId: String, reason: String): Boolean {
        val reply = call(
            "POST", "/api/v1/trolls/herald/$columnId/report",
            jsonBody = JSONObject().put("reason", reason),
        )
        return reply.json.optBoolean("held")
    }

    override suspend fun proposeBoard(title: String, about: String): BoardProposal {
        val reply = call(
            "POST", "/api/v1/trolls/boards/propose",
            jsonBody = JSONObject().put("title", title).put("about", about),
        )
        return parseProposal(reply.json.getJSONObject("proposal"))
    }

    override suspend fun myBoards(): TrollBoards {
        val json = call("GET", "/api/v1/trolls/boards/mine").json
        val proposals = json.optJSONArray("proposals")
        val hosted = json.optJSONArray("hosted")
        return TrollBoards(
            reputation = json.optInt("reputation"),
            canPropose = json.optBoolean("canPropose"),
            proposals = if (proposals == null) emptyList()
            else (0 until proposals.length()).map { parseProposal(proposals.getJSONObject(it)) },
            hosted = if (hosted == null) emptyList()
            else (0 until hosted.length()).map { parseBoard(hosted.getJSONObject(it)) },
        )
    }

    override suspend fun mailInbox(): TrollMailbox {
        val json = call("GET", "/api/v1/trolls/mail").json
        val letters = json.optJSONArray("letters")
        return TrollMailbox(
            address = json.optString("address"),
            unread = json.optInt("unread"),
            letters = if (letters == null) emptyList()
            else (0 until letters.length()).map { parseLetter(letters.getJSONObject(it)) },
        )
    }

    override suspend fun mailRead(id: String): TrollLetterFull {
        val json = call("GET", "/api/v1/trolls/mail/read?id=${urlEncode(id)}").json
        val letter = json.getJSONObject("letter")
        return TrollLetterFull(
            letter = parseLetter(letter),
            body = letter.optString("body"),
        )
    }

    override suspend fun mailSend(to: String, subject: String, body: String): String {
        val reply = call(
            "POST", "/api/v1/trolls/mail/send",
            jsonBody = JSONObject()
                .put("to", to)
                .put("subject", subject)
                .put("body", body),
        )
        return reply.json.optString("to").ifBlank { to }
    }

    override suspend fun setIptv(source: com.macksie.app.iptv.IptvSource?) {
        val payload = JSONObject()
        if (source != null) {
            payload.put("source", com.macksie.app.iptv.IptvStore.sourceJson(source))
        } else {
            payload.put("source", JSONObject.NULL)
        }
        call("POST", "/api/v1/trolls/iptv", jsonBody = payload)
    }

    override suspend fun setShop(keeping: com.macksie.app.shop.ShopKeeping) {
        call(
            "POST", "/api/v1/trolls/shop",
            jsonBody = JSONObject().put("shop", keeping.toJson()),
        )
    }

    override suspend fun announceToPulse(title: String, words: String, listingId: String?) {
        val payload = JSONObject().put("title", title).put("words", words)
        if (listingId != null) payload.put("listing_id", listingId)
        call("POST", "/api/v1/trolls/announce", jsonBody = payload)
    }

    override suspend fun apply(answer: String) {
        call(
            "POST", "/api/v1/trolls/apply",
            jsonBody = JSONObject().put("answer", answer),
        )
    }

    override suspend fun revealClaim(): RevealedClaim {
        val reply = call("POST", "/api/v1/trolls/claim/reveal", jsonBody = JSONObject())
        return RevealedClaim(
            token = reply.json.getString("claim"),
            expiresAt = reply.json.optString("expiresAt"),
        )
    }

    /* ------------------------------ parsing ------------------------------ */

    private fun parseMe(json: JSONObject): TrollMe {
        val q = json.optJSONObject("quota") ?: JSONObject()
        val b = json.optJSONObject("boards") ?: JSONObject()
        val open = if (b.has("openProposal") && !b.isNull("openProposal")) {
            parseProposal(b.getJSONObject("openProposal"))
        } else null
        return TrollMe(
            name = json.optString("name"),
            iptvSource = com.macksie.app.iptv.IptvStore.parseSource(
                if (json.has("iptv") && !json.isNull("iptv")) json.optJSONObject("iptv") else null,
            ),
            shop = if (json.has("shop") && !json.isNull("shop")) {
                com.macksie.app.shop.ShopWire.parseKeeping(json.getJSONObject("shop"))
            } else null,
            reputation = json.optInt("reputation"),
            promoted = json.optBoolean("promoted"),
            granted = json.optBoolean("granted"),
            canApply = json.optBoolean("canApply"),
            hasPassword = json.optBoolean("hasPassword"),
            quota = TrollQuota(
                postsUsed = q.optInt("postsUsed"),
                postsCap = q.optInt("postsCap", 3),
                postsLeft = q.optInt("postsLeft"),
                postsPips = q.optInt("postsPips"),
                mediaBytes = q.optLong("mediaBytes"),
                mediaCapBytes = q.optLong("mediaCapBytes", 33L * 1024 * 1024),
                mediaPips = q.optInt("mediaPips"),
            ),
            mailAddress = json.optString("mailAddress"),
            mailUnread = json.optInt("mailUnread"),
            claim = if (json.has("claim") && !json.isNull("claim")) {
                val c = json.getJSONObject("claim")
                TrollClaim(
                    id = c.optString("id"),
                    status = c.optString("status"),
                    revealed = c.optBoolean("revealed"),
                    expiresAt = c.optString("expiresAt"),
                )
            } else null,
            applicationStatus = if (json.has("application") && !json.isNull("application")) {
                json.getJSONObject("application").optString("status").ifBlank { null }
            } else null,
            boards = TrollBoardsSummary(
                canPropose = b.optBoolean("canPropose"),
                openProposal = open,
                hosted = b.optInt("hosted"),
                live = b.optInt("live"),
            ),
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

    private fun parseMyPost(post: JSONObject, status: String? = null): MyPost {
        val media = if (post.has("media") && !post.isNull("media")) post.optJSONObject("media") else null
        val placements = post.optJSONObject("placements")
        return MyPost(
            id = post.optString("id"),
            text = post.optString("text"),
            createdAt = post.optString("createdAt"),
            mediaKind = media?.optString("kind")?.ifBlank { null },
            status = status ?: post.optString("status", "visible"),
            placedPlaza = placements?.optJSONObject("plaza") != null || post.optBoolean("placedPlaza"),
            placedCommons = placements?.optJSONObject("commons") != null || post.optBoolean("placedCommons"),
            placedBoard = placements?.optJSONObject("board") != null || post.optBoolean("placedBoard"),
            boardId = post.optString("boardId").ifBlank { null },
            marks = parseMarks(post),
            markTotal = post.optInt("markTotal"),
            rejectedBy = post.optString("rejectedBy").ifBlank { null },
        )
    }

    private fun parseLetter(json: JSONObject): TrollLetter = TrollLetter(
        id = json.optString("id"),
        from = json.optString("from"),
        fromName = json.optString("fromName"),
        to = json.optString("to"),
        subject = json.optString("subject"),
        at = json.optString("at"),
        read = json.optBoolean("read"),
        snippet = json.optString("snippet"),
    )

    private fun urlEncode(value: String): String =
        java.net.URLEncoder.encode(value, "UTF-8")

    private fun parseProposal(json: JSONObject): BoardProposal = BoardProposal(
        id = json.optString("id"),
        title = json.optString("title"),
        about = json.optString("about"),
        status = json.optString("status"),
        decidedBy = json.optString("decidedBy").ifBlank { null },
        boardId = json.optString("boardId").ifBlank { null },
    )

    private fun parseBoard(json: JSONObject): TrollBoard = TrollBoard(
        id = json.optString("id"),
        title = json.optString("title"),
        about = json.optString("about"),
        status = json.optString("status"),
        live = json.optBoolean("live"),
        streak = json.optInt("streak"),
        streakGoal = json.optInt("streakGoal", 33),
        placed = json.optInt("placed"),
        removals = json.optInt("removals"),
        removalsGoal = json.optInt("removalsGoal", 3),
    )

    /* ------------------------------ the road ------------------------------ */

    private data class Reply(val code: Int, val json: JSONObject, val setCookies: List<String>)

    /** Take the fresh key out of a login/reset answer — the body
     *  token first; the Set-Cookie as the fallback for an older
     *  entrance — and hold it. */
    private fun holdKey(reply: Reply, fallbackName: String) {
        val bodyToken = reply.json.optString("token").ifBlank { null }
        val cookieToken = reply.setCookies.firstNotNullOfOrNull { header ->
            val m = Regex("""(?:^|,)\s*macksie_troll=([^;,]+)""").find(header)
                ?: Regex("""macksie_troll=([^;,]+)""").find(header)
            m?.groupValues?.get(1)?.let { URLDecoder.decode(it, "UTF-8") }
        }
        val token = bodyToken ?: cookieToken
            ?: throw TrollFailure(reply.code, "The gate answered without a key.")
        val name = reply.json.optString("name").ifBlank { fallbackName }
        val fresh = TrollKey(name = name, token = token)
        store.save(fresh)
        _key.value = fresh
    }

    private suspend fun call(
        method: String,
        path: String,
        jsonBody: JSONObject? = null,
        rawBody: ByteArray? = null,
        rawType: String? = null,
        auth: Boolean = true,
        readTimeoutMs: Int = 30_000,
    ): Reply = withContext(Dispatchers.IO) {
        val connection = URL(baseUrl.trimEnd('/') + path)
            .openConnection() as HttpURLConnection
        try {
            connection.requestMethod = method
            connection.connectTimeout = 10_000
            connection.readTimeout = readTimeoutMs
            connection.setRequestProperty("Accept", "application/json")
            if (auth) {
                val held = _key.value
                    ?: throw TrollFailure(401, "No troll key.")
                connection.setRequestProperty("Authorization", "Bearer ${held.token}")
            }
            if (jsonBody != null) {
                connection.doOutput = true
                connection.setRequestProperty("Content-Type", "application/json")
                connection.outputStream.use { it.write(jsonBody.toString().toByteArray(Charsets.UTF_8)) }
            } else if (rawBody != null) {
                connection.doOutput = true
                if (rawType != null) connection.setRequestProperty("Content-Type", rawType)
                connection.outputStream.use { it.write(rawBody) }
            }
            val code = connection.responseCode
            val text = (
                if (code in 200..299) connection.inputStream else connection.errorStream
                )?.bufferedReader()?.readText().orEmpty()
            val cookies = connection.headerFields
                .filterKeys { it != null && it.equals("Set-Cookie", ignoreCase = true) }
                .values.flatten()
            val json = runCatching { JSONObject(text) }.getOrNull() ?: JSONObject()
            if (code !in 200..299) {
                // A 401 on a keyed road means the key died — most
                // often because the mask entered on another device
                // and login rotated it. Death is normal; drop the
                // key and let the gate ask again.
                if (auth && code == 401) logout()
                val message = json.optString("error").ifBlank { "The entrance answered $code." }
                throw TrollFailure(code, message)
            }
            Reply(code, json, cookies)
        } catch (e: TrollFailure) {
            throw e
        } catch (e: java.io.IOException) {
            throw TrollFailure(0, "The road to the entrance is closed just now.")
        } finally {
            connection.disconnect()
        }
    }
}

/**
 * Offline stand-in for UI work, in the house pattern: a small
 * sandbox mask whose posts and petitions live only in memory. It
 * invents no public record — nothing here is the real road, and the
 * real road is the entrance's.
 */
class FakeTrollRepository : TrollRepository {
    private val _key = MutableStateFlow<TrollKey?>(null)
    override val key: StateFlow<TrollKey?> = _key.asStateFlow()

    private val posts = mutableListOf<MyPost>()
    private val columns = mutableListOf<MyColumn>()
    private val proposals = mutableListOf<BoardProposal>()
    private var rep = 0

    /* The sandbox road (Slices 3 + 4): one letter stands in the box
       so the room can be walked; a knock is granted on the spot by
       the sandbox Table — it invents no public record, and says so
       nowhere it could be mistaken for the real road. */
    private val letters = mutableListOf(
        TrollLetter(
            id = "sandbox-letter-1",
            from = "keeper@troll.macksie.com",
            fromName = "The Bridge Keeper",
            to = "sandboxmask@troll.macksie.com",
            subject = "The bridge",
            at = "2026-11-29",
            read = false,
            snippet = "Your mask stands. Post well, and the Table will see it.",
        ),
    )
    private val letterBodies = mutableMapOf(
        "sandbox-letter-1" to
            "Your mask stands. Post well, and the Table will see it. Standing is earned in the open, and the door at the centre is real.",
    )
    private var knockStatus: String? = null
    private var sandboxClaim: TrollClaim? = null
    private var sandboxRevealed = false
    private var sandboxGranted = false
    private var sandboxIptvSource: com.macksie.app.iptv.IptvSource? = null
    private var sandboxShop: com.macksie.app.shop.ShopKeeping? = null

    override suspend fun signup(email: String, name: String, password: String): String =
        "Almost there — check your inbox and speak the word."

    override suspend fun login(email: String, password: String) {
        _key.value = TrollKey(name = "Sandbox Mask", token = "sandbox")
    }

    override fun logout() {
        _key.value = null
    }

    override suspend fun recover(email: String) {}

    override suspend fun reset(token: String, password: String) {
        _key.value = TrollKey(name = "Sandbox Mask", token = "sandbox")
    }

    override suspend fun setPassword(current: String, newPassword: String) {}

    override suspend fun me(): TrollMe = TrollMe(
        iptvSource = sandboxIptvSource,
        shop = sandboxShop,
        name = _key.value?.name ?: "Sandbox Mask",
        reputation = rep,
        promoted = rep >= 33,
        granted = sandboxGranted,
        canApply = rep >= 33,
        hasPassword = true,
        quota = TrollQuota(
            postsUsed = posts.count { it.status == "visible" },
            postsCap = 3,
            postsLeft = (3 - posts.size).coerceAtLeast(0),
            postsPips = 0,
            mediaBytes = 0,
            mediaCapBytes = 33L * 1024 * 1024,
            mediaPips = 0,
        ),
        mailAddress = "sandboxmask@troll.macksie.com",
        mailUnread = letters.count { !it.read },
        claim = sandboxClaim,
        applicationStatus = knockStatus,
        boards = TrollBoardsSummary(
            canPropose = rep >= 3 && proposals.none { it.status == "open" },
            openProposal = proposals.firstOrNull { it.status == "open" },
            hosted = 0,
            live = 0,
        ),
    )

    override suspend fun myPosts(): List<MyPost> = posts.reversed()

    override suspend fun uploadMedia(bytes: ByteArray, mime: String): UploadedMedia =
        UploadedMedia(id = "sandbox-media", kind = if (mime.startsWith("audio")) "audio" else "video", size = bytes.size.toLong())

    override suspend fun createPost(text: String, mediaId: String?, boardId: String?): MyPost {
        val post = MyPost(
            id = "sandbox-${posts.size}",
            text = text,
            createdAt = "2026-11-29",
            mediaKind = mediaId?.let { "audio" },
            status = "visible",
            placedPlaza = false, placedCommons = false, placedBoard = false,
            boardId = boardId,
            marks = emptyMap(), markTotal = 0,
            rejectedBy = null,
        )
        posts.add(post)
        return post
    }

    override suspend fun mark(postId: String, mark: String): PostMarks = PostMarks(mapOf(mark to 1), 1)

    override suspend fun report(postId: String, reason: String): Boolean = false

    override suspend fun createColumn(title: String, body: String): MyColumn {
        val column = MyColumn(
            id = "sandbox-column-${columns.size}",
            title = title,
            body = body,
            name = _key.value?.name ?: "Sandbox Mask",
            authorKind = "troll",
            by = null,
            createdAt = "2026-11-29",
            marks = mapOf("blade" to 0, "candle" to 0, "skull" to 0),
            markTotal = 0,
            placedBy = null,
            placedAt = null,
            status = "public",
            wasPublic = true,
            rejectedBy = null,
            rejectedAt = null,
        )
        columns.add(column)
        return column
    }

    override suspend fun heraldMine(): List<MyColumn> = columns.reversed()

    override suspend fun markColumn(columnId: String, mark: String): PostMarks =
        PostMarks(mapOf(mark to 1), 1)

    override suspend fun reportColumn(columnId: String, reason: String): Boolean = false

    override suspend fun proposeBoard(title: String, about: String): BoardProposal {
        val proposal = BoardProposal("sandbox-prop-${proposals.size}", title, about, "open", null, null)
        proposals.add(proposal)
        return proposal
    }

    override suspend fun myBoards(): TrollBoards = TrollBoards(
        reputation = rep,
        canPropose = rep >= 3 && proposals.none { it.status == "open" },
        proposals = proposals.reversed(),
        hosted = emptyList(),
    )

    override suspend fun mailInbox(): TrollMailbox = TrollMailbox(
        address = "sandboxmask@troll.macksie.com",
        unread = letters.count { !it.read },
        letters = letters.reversed(),
    )

    override suspend fun mailRead(id: String): TrollLetterFull {
        val index = letters.indexOfFirst { it.id == id }
        if (index < 0) throw TrollFailure(404, "No such letter.")
        val opened = letters[index].copy(read = true)
        letters[index] = opened
        return TrollLetterFull(opened, letterBodies[id] ?: opened.snippet)
    }

    override suspend fun mailSend(to: String, subject: String, body: String): String {
        if (!to.contains("@troll.macksie.com") && !to.contains("@macksie.com")) {
            throw TrollFailure(422, "That address is outside the kingdom. Troll mail travels inside these walls only.")
        }
        if (body.isBlank()) throw TrollFailure(422, "An empty letter.")
        val id = "sandbox-letter-${letters.size + 1}"
        letterBodies[id] = body
        if (to.startsWith("sandboxmask@")) {
            letters.add(
                TrollLetter(id, "sandboxmask@troll.macksie.com", "Sandbox Mask", to, subject, "2026-11-29", false, body.take(120)),
            )
        }
        return to
    }

    override suspend fun setIptv(source: com.macksie.app.iptv.IptvSource?) {
        sandboxIptvSource = source
    }

    override suspend fun setShop(keeping: com.macksie.app.shop.ShopKeeping) {
        // The sandbox Table is instant and kind: wares stand
        // placed on the spot (the real Table deliberates, and
        // new wares wait held — the screen says which is true
        // from the states it reads back).
        sandboxShop = keeping.copy(
            listings = keeping.listings.map { it.copy(state = it.state ?: "placed") },
        )
    }

    override suspend fun announceToPulse(title: String, words: String, listingId: String?) {}

    override suspend fun apply(answer: String) {
        if (answer.isBlank() || answer.length > 600) {
            throw TrollFailure(422, "Answer the question in 1–600 characters.")
        }
        // The sandbox Table grants on the spot; the real one deliberates.
        knockStatus = "granted"
        sandboxGranted = true
        sandboxClaim = TrollClaim(
            id = "sandbox-claim",
            status = "minted",
            revealed = false,
            expiresAt = "2027-01-01",
        )
    }

    override suspend fun revealClaim(): RevealedClaim {
        val claim = sandboxClaim ?: throw TrollFailure(404, "No claim waits for you.")
        if (claim.status == "redeemed") throw TrollFailure(409, "That claim has already opened its door.")
        if (sandboxRevealed) throw TrollFailure(409, "The claim is shown once. It was shown.")
        sandboxRevealed = true
        sandboxClaim = claim.copy(revealed = true)
        return RevealedClaim(token = "mkc1.sandbox-sealed-note", expiresAt = claim.expiresAt)
    }
}
