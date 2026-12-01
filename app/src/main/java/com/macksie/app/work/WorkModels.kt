package com.macksie.app.work

import com.macksie.app.houses.HouseRef
import com.macksie.app.houses.HousesWire
import org.json.JSONArray
import org.json.JSONObject
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale

/**
 * The Work Board's wire shapes (MEETINGS-AND-WORK.md §4.1 +
 * §4.1.1, slice W1), parsed null-tolerantly in the house style:
 * a missing field is an empty one, never a crash.
 *
 * A Work Record is a record of an act — who did the work, what
 * it was, when it closed. It is never a score: nothing in this
 * package counts acts, rates them, or totals them, and paid
 * work mints no Standing. The app shows acts as a list.
 */

/** One post on the board. Kinds, in the Core's words:
 *  need | skill | shift. States: open | taken | closed |
 *  withdrawn. [price] is the poster's own free words — empty
 *  means a gift, or a talk first. */
data class WorkPost(
    val id: String,
    val author: String,
    val kind: String,
    val title: String,
    val body: String,
    val price: String,
    val where: String,
    val whenText: String,
    val state: String,
    val takenBy: String?,
    val closePendingBy: String?,
    val createdAt: Long,
    val closedAt: Long?,
    /** The house this post stands under (W3, §4.5): its id
     *  and the name over its door, or null when the post
     *  stands under the poster's own name. */
    val house: HouseRef? = null,
)

/** One Work Record: a finished act, written when both parties
 *  said the work is done. [receiptRef] is the closer's own
 *  note about the payment, kept with the record, never read
 *  by the kingdom. */
data class WorkRecord(
    val id: String,
    val postId: String,
    val poster: String,
    val worker: String,
    val title: String,
    val price: String,
    val receiptRef: String?,
    val closedAt: Long,
    /** The house the act stood under (W3, §4.5), carried
     *  the same way as a post's, or null when the act stood
     *  under the poster's own name. */
    val house: HouseRef? = null,
)

/** The close road's answer: the post as it now stands, and —
 *  only when the second party has closed — the record that
 *  was written. [closePending] is true when one party has
 *  said the work is done and the other has not yet. */
data class CloseAnswer(
    val post: WorkPost,
    val record: WorkRecord?,
    val closePending: Boolean,
)

/** The caller's own work (GET /work/mine): their posts in
 *  every state, and their records — the acts where they
 *  posted the work or did the work. */
data class MyWork(
    val posts: List<WorkPost>,
    val records: List<WorkRecord>,
)

/** Plain words for the board: kinds, states, prices, dates,
 *  and the two-key close said plainly. Pure, so the suites
 *  can hold every sentence to the design. */
object WorkWords {

    /** The Core's family sentence, verbatim. The board is
     *  absent for family accounts; where /me does not name
     *  the standing, this sentence is the backstop and the
     *  screens show it whole. */
    const val FAMILY_SENTENCE =
        "A family member cannot use the Work Board. The family version has no Work Board."

    /** A post's kind in plain words — the same words the
     *  post-a-work flow offers as its three buttons. */
    fun kindWords(kind: String): String = when (kind) {
        "need" -> "I need work done"
        "skill" -> "I can do work"
        "shift" -> "I am working a shift"
        else -> kind
    }

    /** A post's state in plain words. */
    fun stateWords(post: WorkPost): String = when (post.state) {
        "open" -> "Open. No one has taken it yet."
        "taken" -> if (post.takenBy != null) {
            "Taken by ${post.takenBy}."
        } else {
            "Taken."
        }
        "closed" -> "Closed. The work is done and the record is written."
        "withdrawn" -> "Withdrawn by the one who posted it."
        else -> post.state
    }

    /** The price as the poster wrote it; empty words mean a
     *  gift, or a talk first. */
    fun priceWords(price: String): String =
        if (price.isBlank()) "A gift, or a talk first." else price

    /** The house a post or an act stands under, in plain
     *  words (W3): the name over its door, when it stands
     *  under one at all. */
    fun houseWords(house: HouseRef?): String = when {
        house == null -> ""
        house.name.isNullOrBlank() -> "Under a house's name."
        else -> "Under the name of ${house.name}."
    }

    /** The other party in a close: the one who is not me. */
    fun otherParty(post: WorkPost, me: String): String? = when {
        post.author == me -> post.takenBy
        post.takenBy == me -> post.author
        else -> null
    }

    /** Am I one of the two parties who can close this post? */
    fun isParty(post: WorkPost, me: String): Boolean =
        post.author == me || post.takenBy == me

    /** The close, said plainly, when one party has asked and
     *  the other has not yet answered. [pendingBy] is who
     *  asked; [me] is who reads. */
    fun closePendingWords(post: WorkPost, me: String): String {
        val pendingBy = post.closePendingBy ?: return ""
        return if (pendingBy == me) {
            val other = otherParty(post, me) ?: "The other person"
            "You said this work is done. $other needs to say so too — " +
                "the record is written when both of you say so."
        } else {
            "$pendingBy says this work is done. If it is done, close it too — " +
                "the record is written when both of you say so."
        }
    }

    /** A day, in plain words: 29 November 2026. */
    fun dateWords(epochSeconds: Long): String {
        if (epochSeconds <= 0L) return ""
        return runCatching {
            DateTimeFormatter.ofPattern("d MMMM yyyy", Locale.ENGLISH)
                .withZone(ZoneId.systemDefault())
                .format(Instant.ofEpochSecond(epochSeconds))
        }.getOrDefault("")
    }
}

object WorkWire {

    private fun str(json: JSONObject, vararg names: String): String {
        for (name in names) {
            if (!json.isNull(name)) {
                val value = json.optString(name)
                if (value.isNotBlank()) return value
            }
        }
        return ""
    }

    private fun optStr(json: JSONObject, vararg names: String): String? =
        str(json, *names).ifBlank { null }

    /** A moment as the Core speaks it: unix seconds, or
     *  millis when the number is plainly that big. */
    private fun at(json: JSONObject, vararg names: String): Long {
        for (name in names) {
            if (json.isNull(name)) continue
            val raw = json.opt(name) ?: continue
            when (raw) {
                is Number -> {
                    val value = raw.toLong()
                    return if (value > 10_000_000_000L) value / 1000 else value
                }
                is String -> raw.toLongOrNull()?.let { return it }
            }
        }
        return 0L
    }

    fun parsePost(json: JSONObject): WorkPost = WorkPost(
        id = str(json, "id"),
        author = str(json, "author"),
        kind = str(json, "kind").ifBlank { "need" },
        title = str(json, "title"),
        body = str(json, "body"),
        price = str(json, "price"),
        where = str(json, "where"),
        whenText = str(json, "when_text", "whenText"),
        state = str(json, "state").ifBlank { "open" },
        takenBy = optStr(json, "taken_by", "takenBy"),
        closePendingBy = optStr(json, "close_pending_by", "closePendingBy"),
        createdAt = at(json, "created_at", "createdAt"),
        closedAt = at(json, "closed_at", "closedAt").takeIf { it > 0L },
        house = HousesWire.parseHouseRef(json),
    )

    fun parseRecord(json: JSONObject): WorkRecord = WorkRecord(
        id = str(json, "id"),
        postId = str(json, "post_id", "postId"),
        poster = str(json, "poster"),
        worker = str(json, "worker"),
        title = str(json, "title"),
        price = str(json, "price"),
        receiptRef = optStr(json, "receipt_ref", "receiptRef"),
        closedAt = at(json, "closed_at", "closedAt"),
        house = HousesWire.parseHouseRef(json),
    )

    private fun postsIn(array: JSONArray?): List<WorkPost> {
        if (array == null) return emptyList()
        return (0 until array.length()).mapNotNull { index ->
            array.optJSONObject(index)?.let { parsePost(it) }
        }
    }

    private fun recordsIn(array: JSONArray?): List<WorkRecord> {
        if (array == null) return emptyList()
        return (0 until array.length()).mapNotNull { index ->
            array.optJSONObject(index)?.let { parseRecord(it) }
        }
    }

    /** A JSON answer that may be a bare array or an object. */
    fun splitRoot(text: String): Pair<JSONObject?, JSONArray?> {
        val trimmed = text.trim()
        return when {
            trimmed.startsWith("[") -> null to JSONArray(trimmed)
            trimmed.startsWith("{") -> JSONObject(trimmed) to null
            else -> JSONObject() to null
        }
    }

    /** The board's list answer: the posts under `posts` (or a
     *  bare array), newest first as the Core sends them. */
    fun parsePostList(root: JSONObject?, bare: JSONArray?): List<WorkPost> =
        postsIn(bare ?: root?.optJSONArray("posts") ?: root?.optJSONArray("work"))

    /** One post, alone or under `post` (the create, detail,
     *  take, and withdraw answers). */
    fun parsePostAnswer(root: JSONObject): WorkPost =
        parsePost(root.optJSONObject("post") ?: root)

    /** The records answer: one member's acts, under `records`
     *  (or a bare array), newest first. */
    fun parseRecordList(root: JSONObject?, bare: JSONArray?): List<WorkRecord> =
        recordsIn(bare ?: root?.optJSONArray("records"))

    /** The close answer: {post, record, close_pending}. The
     *  record stands only when the second party has closed. */
    fun parseCloseAnswer(root: JSONObject): CloseAnswer = CloseAnswer(
        post = parsePostAnswer(root),
        record = root.optJSONObject("record")?.let { parseRecord(it) },
        closePending = when {
            !root.isNull("close_pending") -> root.optBoolean("close_pending")
            !root.isNull("closePending") -> root.optBoolean("closePending")
            else -> false
        },
    )

    /** The mine answer: {posts, records}. */
    fun parseMine(root: JSONObject): MyWork = MyWork(
        posts = postsIn(root.optJSONArray("posts")),
        records = recordsIn(root.optJSONArray("records")),
    )

    /** The create body. Empty words are left out whole — an
     *  empty price is a gift or a talk first, and the Core
     *  reads an absent field the same way. A house (W3)
     *  rides only when the poster chose one of their
     *  houses; unchosen, the post stands under their own
     *  name. */
    fun buildCreateBody(
        kind: String,
        title: String,
        body: String,
        price: String,
        where: String,
        whenText: String,
        houseId: String? = null,
    ): JSONObject {
        val json = JSONObject()
            .put("kind", kind)
            .put("title", title)
        if (body.isNotBlank()) json.put("body", body)
        if (price.isNotBlank()) json.put("price", price)
        if (where.isNotBlank()) json.put("where", where)
        if (whenText.isNotBlank()) json.put("when_text", whenText)
        if (!houseId.isNullOrBlank()) json.put("house", houseId)
        return json
    }

    /** The close body: the receipt note rides only when the
     *  closer wrote one. */
    fun buildCloseBody(receiptRef: String): JSONObject {
        val json = JSONObject()
        if (receiptRef.isNotBlank()) json.put("receipt_ref", receiptRef)
        return json
    }
}
