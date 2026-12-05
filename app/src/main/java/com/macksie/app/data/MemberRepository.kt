package com.macksie.app.data

import com.macksie.app.auth.SessionManager
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL

/** The backup jewel the centre wears (ONE-BUTTERFLY §5). */
data class BackupJewel(
    val heldBy: String?,
    val holdsFor: String?,
    val lastRunComplete: Boolean?,
    val lastRunFiles: Int?,
    /** When the last automatic (or manual) run landed, epoch seconds. */
    val lastRunAt: Long? = null,
    /** When the next automatic run is due, epoch seconds. */
    val nextRunAt: Long? = null,
    /** Bytes trickled to the holder so far today. */
    val bytesCopiedToday: Long = 0,
    /** Whether the holder's stored copy is the whole current world. */
    val holderCopyCurrent: Boolean? = null,
    /** The last run's word: complete / progressing / failed / never. */
    val lastOutcome: String? = null,
)

/** The jewel, parsed null-tolerantly from /me's `backup` object:
 *  the schedule fields ride only when the Core's sweep has
 *  recorded a standing, and every field may be absent. */
fun parseBackupJewel(backup: org.json.JSONObject?): BackupJewel {
    val lastRun = backup?.optJSONObject("last_run")
    fun longOrNull(key: String): Long? =
        if (backup == null || backup.isNull(key)) null else backup.optLong(key)
    fun stringOrNull(key: String): String? =
        backup?.optString(key)?.takeIf { it.isNotBlank() && it != "null" }
    return BackupJewel(
        heldBy = stringOrNull("held_by"),
        holdsFor = stringOrNull("holds_for"),
        lastRunComplete = if (lastRun == null) null else lastRun.optBoolean("complete"),
        lastRunFiles = if (lastRun == null) null else lastRun.optInt("files"),
        lastRunAt = longOrNull("last_run_at"),
        nextRunAt = longOrNull("next_run_at"),
        bytesCopiedToday = longOrNull("bytes_copied_today") ?: 0,
        holderCopyCurrent = if (backup == null || backup.isNull("holder_copy_current")) null
            else backup.optBoolean("holder_copy_current"),
        lastOutcome = stringOrNull("last_outcome"),
    )
}

/** The member's Channels keeping as their own Core holds it
 *  (completion item (b)): one source + the favourite keys. A
 *  pasted playlist never stands here — the Core refuses it by
 *  design, as the website does. */
data class MemberIptv(
    val source: com.macksie.app.iptv.IptvSource?,
    val favorites: Set<String>,
)

/** A warning standing on the member (PULSE.md §5): the Table
 *  decided it, and the member's own face shows it plainly. */
data class MemberWarning(
    val caseId: Long,
    /** The moment as the Core spoke it (raw — number or string). */
    val atText: String,
)

/** The mask standing on the member (PULSE.md §5): demotion.
 *  The member keeps every feature; their public life is held
 *  until a seated Table member places it. */
data class MemberDemotion(
    val caseId: Long,
    val warningCaseId: Long,
    val atText: String,
)

/** /me's warning + demotion, parsed null-tolerantly: either may
 *  be absent or null, and `at` may be a number or a string. */
fun parseMemberStanding(root: JSONObject): Pair<MemberWarning?, MemberDemotion?> {
    fun atText(json: JSONObject): String =
        if (json.isNull("at")) "" else json.opt("at")?.toString().orEmpty()
    val warningJson = root.optJSONObject("warning")
    val warning = warningJson?.let {
        MemberWarning(caseId = it.optLong("case_id"), atText = atText(it))
    }
    val demotionJson = root.optJSONObject("demotion")
    val demotion = demotionJson?.let {
        MemberDemotion(
            caseId = it.optLong("case_id"),
            warningCaseId = it.optLong("warning_case_id"),
            atText = atText(it),
        )
    }
    return warning to demotion
}

/** What /api/v1/accounts/me tells the butterfly about its member:
 *  the layout map, the jewel, the carried road, the giving count. */
data class MemberFacts(
    val layout: Map<Int, String>,
    /** The member's pinned phone apps: space -> package name
     *  (launcher Slice C). Empty until the member pins one. */
    val pins: Map<Int, String>,
    val jewel: BackupJewel,
    val carriedMask: String?,
    val carriedStanding: Int?,
    val carriedBy: String?,
    val invitesUsed: Int,
    val invitesLeft: Int?,
    /** The member's Channels keeping, when they have set one
     *  down on their own Core. */
    val iptv: MemberIptv? = null,
    /** The member's shop keeping (PULSE.md §6), when one stands. */
    val shop: com.macksie.app.shop.ShopKeeping? = null,
    /** The shops this member follows, by follow-name (a member
     *  name, or troll:<mask>). */
    val pulseFollows: List<String> = emptyList(),
    /** A warning standing on the member, when the Table has
     *  decided one. */
    val warning: MemberWarning? = null,
    /** The mask standing on the member, when demoted. */
    val demotion: MemberDemotion? = null,
)

/**
 * The member's own facts, read from the home Core's /me — the same
 * session the rest of the app rides. Raw HTTP in the CallsRepository
 * pattern; nothing here can ask about anyone else.
 */
class MemberRepository(
    private val sessionManager: SessionManager,
    private val baseUrl: String = "http://127.0.0.1:7331",
) {
    suspend fun meFacts(): MemberFacts {
        val body = request("GET", "/api/v1/accounts/me", null)
        val root = JSONObject(body)
        val layoutJson = root.optJSONObject("layout") ?: JSONObject()
        val layout = mutableMapOf<Int, String>()
        val keys = layoutJson.keys()
        while (keys.hasNext()) {
            val key = keys.next()
            key.toIntOrNull()?.let { layout[it] = layoutJson.optString(key) }
        }
        val pinsJson = root.optJSONObject("pins") ?: JSONObject()
        val pins = mutableMapOf<Int, String>()
        val pinKeys = pinsJson.keys()
        while (pinKeys.hasNext()) {
            val key = pinKeys.next()
            key.toIntOrNull()?.let { pins[it] = pinsJson.optString(key) }
        }
        val backup = root.optJSONObject("backup")
        val carried = root.optJSONObject("carried")
        val followsJson = root.optJSONArray("pulse_follows")
        val (standingWarning, standingDemotion) = parseMemberStanding(root)
        return MemberFacts(
            layout = layout,
            pins = pins,
            jewel = parseBackupJewel(backup),
            carriedMask = carried?.optString("mask")?.takeIf { it.isNotBlank() && it != "null" },
            carriedStanding = if (carried == null) null else carried.optInt("standing"),
            carriedBy = carried?.optString("granted_by")?.takeIf { it.isNotBlank() && it != "null" },
            iptv = parseIptv(root.optJSONObject("iptv")),
            invitesUsed = root.optInt("invites_used"),
            invitesLeft = if (root.isNull("invites_left")) null else root.optInt("invites_left"),
            shop = com.macksie.app.shop.ShopWire.parseKeeping(root.optJSONObject("shop")),
            pulseFollows = if (followsJson == null) emptyList()
                else (0 until followsJson.length()).map { followsJson.optString(it) }
                    .filter { it.isNotBlank() },
            warning = standingWarning,
            demotion = standingDemotion,
        )
    }

    /**
     * The demoted member's knock (PULSE.md §5): words of their
     * own, opening a restoration case that judges the demotion
     * itself. The Core's answer comes back in its words — a
     * refusal (too soon, no mask standing) is a sentence the
     * member should meet whole.
     */
    suspend fun knockForRestoration(words: String): String {
        val body = requestWithErrors(
            "POST", "/api/v1/table/knock",
            JSONObject().put("words", words.trim()).toString(),
        )
        val answer = runCatching { JSONObject(body) }.getOrNull()
        return answer?.optString("message")?.takeIf { it.isNotBlank() }
            ?: answer?.optString("note")?.takeIf { it.isNotBlank() }
            ?: "Your knock stands before the Table. The case judges the demotion itself."
    }

    /** What a laid claim leaves on the account: the road behind
     *  the member, as the Core returns it from the spend. */
    data class CarriedRoad(
        val mask: String?,
        val standing: Int?,
        val grantedBy: String?,
    )

    /**
     * The post-entry claim door (Slice 4): lay a Granted Bridge
     * claim on this member's own account — the session names the
     * member, so a claim can only ever land on its presenter. The
     * Core does the rest: the seal must verify, the claim must be
     * unspent, and it must be the member's first road. A refusal
     * comes back in the Core's own words.
     */
    suspend fun layClaim(claim: String): CarriedRoad {
        val body = requestWithErrors(
            "POST", "/api/v1/accounts/claim",
            JSONObject().put("claim", claim.trim()).toString(),
        )
        val carried = JSONObject(body).optJSONObject("carried")
        return CarriedRoad(
            mask = carried?.optString("mask")?.takeIf { it.isNotBlank() && it != "null" },
            standing = if (carried == null) null else carried.optInt("standing"),
            grantedBy = carried?.optString("granted_by")?.takeIf { it.isNotBlank() && it != "null" },
        )
    }

    private fun parseIptv(json: JSONObject?): MemberIptv? {
        if (json == null) return null
        val favorites = mutableSetOf<String>()
        val array = json.optJSONArray("favorites")
        if (array != null) {
            for (index in 0 until array.length()) {
                array.optString(index).ifBlank { null }?.let { favorites += it }
            }
        }
        return MemberIptv(
            source = com.macksie.app.iptv.IptvStore.parseSource(json.optJSONObject("source")),
            favorites = favorites,
        )
    }

    /** Set the member's whole Channels keeping down on their own
     *  Core at once — the Core validates it whole, in the
     *  website's own source shape, and a refusal carries the
     *  Core's own words. A null source with favourites is a real
     *  keeping (a pasted playlist's favourites still travel). */
    suspend fun saveIptv(
        source: com.macksie.app.iptv.IptvSource?,
        favorites: Set<String>,
    ) {
        val keeping = JSONObject()
        if (source != null) {
            keeping.put("source", com.macksie.app.iptv.IptvStore.sourceJson(source))
        }
        keeping.put("favorites", org.json.JSONArray(favorites.toList()))
        val payload = JSONObject().put("iptv", keeping)
        requestWithErrors("POST", "/api/v1/accounts/iptv", payload.toString())
    }

    suspend fun saveLayout(layout: Map<Int, String>) {
        val payload = JSONObject()
        val inner = JSONObject()
        layout.forEach { (space, module) -> inner.put(space.toString(), module) }
        payload.put("layout", inner)
        request("POST", "/api/v1/accounts/layout", payload.toString())
    }

    /** Save the member's whole pin map at once — the Core
     *  validates it whole (never the centre, never Dù's post)
     *  and answers with the saved map. A refusal carries the
     *  Core's own words. */
    suspend fun savePins(pins: Map<Int, String>): Map<Int, String> {
        val payload = JSONObject()
        val inner = JSONObject()
        pins.forEach { (space, pkg) -> inner.put(space.toString(), pkg) }
        payload.put("pins", inner)
        val body = requestWithErrors("POST", "/api/v1/accounts/pins", payload.toString())
        val savedJson = JSONObject(body).optJSONObject("pins") ?: return pins
        val saved = mutableMapOf<Int, String>()
        val keys = savedJson.keys()
        while (keys.hasNext()) {
            val key = keys.next()
            key.toIntOrNull()?.let { saved[it] = savedJson.optString(key) }
        }
        return saved
    }

    private suspend fun request(method: String, path: String, payload: String?): String =
        withContext(Dispatchers.IO) {
            val session = sessionManager.current()
                ?: throw IllegalStateException("No session — the door is closed.")
            val connection = (URL(baseUrl + path).openConnection() as HttpURLConnection).apply {
                requestMethod = method
                connectTimeout = 10_000
                readTimeout = 15_000
                setRequestProperty("Authorization", "Bearer ${session.tokens.accessToken}")
                if (payload != null) {
                    doOutput = true
                    setRequestProperty("Content-Type", "application/json")
                }
            }
            if (payload != null) {
                connection.outputStream.use { it.write(payload.toByteArray(Charsets.UTF_8)) }
            }
            val code = connection.responseCode
            val text = (if (code in 200..299) connection.inputStream else connection.errorStream)
                ?.bufferedReader()?.use { it.readText() }.orEmpty()
            if (code !in 200..299) {
                throw IllegalStateException("The Core answered $code.")
            }
            text
        }

    /** The same road as [request], but a refusal is carried back in
     *  the Core's own words — a claim refusal is a sentence the
     *  member should meet whole ("That claim has already been
     *  spent."), not a status number. */
    private suspend fun requestWithErrors(method: String, path: String, payload: String?): String =
        withContext(Dispatchers.IO) {
            val session = sessionManager.current()
                ?: throw IllegalStateException("No session — the door is closed.")
            val connection = (URL(baseUrl + path).openConnection() as HttpURLConnection).apply {
                requestMethod = method
                connectTimeout = 10_000
                readTimeout = 15_000
                setRequestProperty("Authorization", "Bearer ${session.tokens.accessToken}")
                if (payload != null) {
                    doOutput = true
                    setRequestProperty("Content-Type", "application/json")
                }
            }
            if (payload != null) {
                connection.outputStream.use { it.write(payload.toByteArray(Charsets.UTF_8)) }
            }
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
        }
}
