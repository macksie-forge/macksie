package com.macksie.app.directory

import com.macksie.app.table.MarkCounts
import com.macksie.app.table.parseMarkCounts
import org.json.JSONArray
import org.json.JSONObject
import java.util.Locale

/**
 * THE BUSINESS DIRECTORY (BUSINESS-DIRECTORY.md §6, the app
 * face): businesses from the Overture Maps places dataset,
 * hung on the Commons place tree. Every business has a page
 * of plain facts; a page costs nothing until a member speaks,
 * and the first comment opens its thread. A listing is a
 * fact, not a membership: no business has an account, and
 * nobody can pay for placement, ever. Ordering is name, or
 * newest discussion — never any score.
 *
 * Wire shapes (core/src/routes/directory.rs, read whole):
 *  coverage {about, total_businesses, total_records,
 *            regions: [{region, file, pack_version,
 *            overture_release, ingested_at, count}],
 *            attribution}
 *  summary  {id, name, basic_category, brand,
 *            anchor: {place_id, method, words, distance_m},
 *            thread: {materialized, comment_count}}
 *  place list / search {place: {id, name}|place, query,
 *            count, businesses: [summary]} — paginated by
 *            ?limit= (default 50, max 200) and ?before= (the
 *            last business id of the previous page).
 *  page     {business: {id, gers, name, basic_category,
 *            taxonomy, address: {freeform, locality, region,
 *            postcode, country}, lat, lon, phones: [],
 *            websites: [], brand, sources: [{dataset, id,
 *            license}], confidence, operating_status,
 *            retired: false, anchor: {place_id, method,
 *            words, distance_m, gazetteer_name},
 *            refresh: {pack_version, region,
 *            overture_release, ingested_at}},
 *            corrections_note,
 *            thread: {materialized, topic_id, founded_by,
 *            founded_at_unix, comment_count,
 *            correction_count}}
 *  retired  {business: {id, retired: true}, words, thread}
 *  thread   {biz_id, materialized, topic_id, count,
 *            comments: [{post_id, comment_no, author, body,
 *            created_at_unix, held, state, state_words,
 *            collapsed, correction, correction_label,
 *            marks: {rise, sink, witness, protect, flag,
 *            dispute, appeal, validate, quarantine,
 *            redeem}}]} — an unmaterialized thread reads
 *            {biz_id, materialized: false, comments: []}.
 *            A comment's body is null exactly where the road
 *            withholds it (removed, quarantined).
 *  mark answer {biz_id, post_id, comment_no, message_id,
 *            mark, placed, counts, collapsed, case}
 *
 * The place room carries the door's count:
 * furniture.businesses.count — the place subtree's true pack
 * count, 0 when the directory is not shelved on the node.
 * Parsed null-tolerantly, house style.
 */

/** One region pack the directory holds, from the coverage road. */
data class DirectoryRegion(
    val region: String,
    val file: String,
    val packVersion: String,
    val overtureRelease: String,
    val ingestedAt: String,
    val count: Int,
)

/** The coverage road's answer: what the directory holds. */
data class DirectoryCoverage(
    val about: String,
    val totalBusinesses: Int,
    val totalRecords: Int,
    val regions: List<DirectoryRegion>,
    val attribution: String,
)

/** Where a business hangs on the tree, in the Core's words. */
data class BusinessAnchor(
    val placeId: String,
    val method: String,
    val words: String,
    val distanceM: Double? = null,
    val gazetteerName: String? = null,
)

/** A thread's summary, as the lists and the page speak of it. */
data class BusinessThreadSummary(
    val materialized: Boolean,
    val topicId: String? = null,
    val foundedBy: String? = null,
    val foundedAtUnix: Long? = null,
    val commentCount: Int = 0,
    val correctionCount: Int = 0,
)

/** One business as the lists speak of it. */
data class BusinessSummary(
    val id: String,
    val name: String,
    val basicCategory: String?,
    val brand: String?,
    val anchor: BusinessAnchor,
    val thread: BusinessThreadSummary,
)

/** One paginated list reading: a place's businesses, or a search's. */
data class BusinessList(
    val placeId: String?,
    val placeName: String?,
    val query: String?,
    val count: Int,
    val businesses: List<BusinessSummary>,
)

/** A business's address, as the dataset carries it. */
data class BusinessAddress(
    val freeform: String?,
    val locality: String?,
    val region: String?,
    val postcode: String?,
    val country: String?,
)

/** One source of a business's facts, with its licence. A
 *  source's record id may stand null (the pack's own Overture
 *  entry ships so) — carried as null, never a refusal. */
data class BusinessSource(
    val dataset: String,
    val id: String?,
    val license: String,
)

/** Which pack a record rides, and when it was taken in. */
data class BusinessRefresh(
    val packVersion: String,
    val region: String,
    val overtureRelease: String,
    val ingestedAt: String,
)

/** One business's dataset facts, whole. */
data class BusinessFacts(
    val id: String,
    val gers: String?,
    val name: String,
    val basicCategory: String?,
    val taxonomy: String?,
    val address: BusinessAddress,
    val lat: Double?,
    val lon: Double?,
    val phones: List<String>,
    val websites: List<String>,
    val brand: String?,
    val sources: List<BusinessSource>,
    val confidence: Double?,
    val operatingStatus: String?,
    val anchor: BusinessAnchor,
    val refresh: BusinessRefresh,
)

/**
 * One business's page. A retired listing carries no facts:
 * [retired] stands, [words] speaks the Core's closed/moved
 * sentence, and the thread summary stands intact beneath.
 */
data class BusinessPage(
    val id: String,
    val retired: Boolean,
    val words: String?,
    val facts: BusinessFacts?,
    val correctionsNote: String?,
    val thread: BusinessThreadSummary,
)

/** One comment on a business's thread. [body] is null exactly
 *  where the road withholds it — removed and quarantined
 *  comments render as their state in plain words. */
data class DirectoryComment(
    val postId: String,
    val commentNo: Long,
    val author: String,
    val body: String?,
    val createdAtUnix: Long,
    val held: Boolean,
    val state: String,
    val stateWords: String,
    val collapsed: Boolean,
    val correction: Boolean,
    val correctionLabel: String?,
    val marks: MarkCounts,
)

/** One thread reading: honest-empty until the first comment. */
data class DirectoryThread(
    val bizId: String,
    val materialized: Boolean,
    val topicId: String?,
    val count: Int,
    val comments: List<DirectoryComment>,
)

/** The mark road's answer: the comment's counts after the mark. */
data class DirectoryMarkAnswer(
    val bizId: String,
    val postId: String,
    val commentNo: Long,
    val messageId: Long,
    val mark: String,
    val placed: Boolean,
    val counts: MarkCounts,
    val collapsed: Boolean,
    val caseId: Long?,
    val caseKind: String?,
)

/** Plain words for the directory faces, pinned by the suites. */
object DirectoryWords {
    const val TITLE = "THE BUSINESS DIRECTORY"

    /** The Core's own sentence saying what the directory is,
     *  spoken on the coverage road (directory.rs ABOUT_WORDS). */
    const val ABOUT =
        "The business directory: businesses from the Overture Maps places dataset, hung on the Commons place tree. Every business has a page of plain facts; a page costs nothing until a member speaks, and the first comment opens its thread."

    /** The Core's not-shelved sentence, whole. */
    const val NOT_SHELVED_SENTENCE =
        "The business directory is not shelved on this house yet. The businesses are not here to walk."

    /** The Core's family sentence on every directory road, whole. */
    const val FAMILY_SENTENCE =
        "A family member's words stay inside the family. The family version has no business directory."

    /** The Core's words over a retired listing, whole. */
    const val RETIRED_WORDS = "This listing has closed or moved in the directory's sources."

    /** The Core's corrections note from the business page, whole. */
    const val CORRECTIONS_NOTE =
        "Dataset facts are never edited by members. A comment may stand as a proposed correction, labelled in the thread; a later refresh may fix the fact upstream."

    const val LIST_INTRO = "Businesses listed in this place, in name order unless the newest discussion is asked for."
    const val THREAD_EMPTY = "No one has spoken here yet. The first word opens the thread."
    const val SEARCH_HINT = "Search business names in this place"
    const val COMMENT_HINT = "Say something about this business"
    const val CORRECTION_LABEL = "Correction proposed"

    /** The door's line in a place room, from the room's true
     *  count: the count in plain words when it stands; the
     *  honest empty state when it is 0 — which is also what
     *  the Core counts when the directory is not shelved, so
     *  the door never pretends a shelf stands. Opening the
     *  door then asks the directory roads, and a not-shelved
     *  node answers with its own sentence, shown whole. */
    fun doorLine(count: Int?): String = when {
        count == null || count <= 0 -> "No businesses are listed here yet."
        count == 1 -> "1 business listed here"
        else -> "${grouped(count)} businesses listed here"
    }

    /** A whole number with its thousands grouped: 2590 → "2,590". */
    fun grouped(count: Int): String = String.format(Locale.US, "%,d", count)

    /** A category in plain words: "hardware_store" reads
     *  "hardware store". The dataset's own label, spaced. */
    fun categoryWords(basicCategory: String?): String =
        basicCategory?.replace('_', ' ')?.trim()?.ifBlank { null } ?: ""

    /** The anchor's line: the Core's words, with the distance
     *  in whole metres where the anchor is a "near" one —
     *  "near Crestview · 1,080 m". */
    fun anchorLine(anchor: BusinessAnchor): String {
        val distance = anchor.distanceM
        return if (anchor.method == "nearest" && distance != null) {
            "${anchor.words} · ${String.format(Locale.US, "%,.0f", distance)} m"
        } else {
            anchor.words
        }
    }

    /** One comment's state in plain words, where the road's
     *  own state words do not already speak (standing reads
     *  as nothing — the words themselves stand). */
    fun stateLine(comment: DirectoryComment): String = when (comment.state) {
        "removed", "quarantined" -> comment.stateWords
        "held" -> comment.stateWords
        "collapsed" -> comment.stateWords
        else -> ""
    }

    /** The mark counts worth showing, in plain words. */
    fun marksLine(marks: MarkCounts): String {
        val parts = mutableListOf<String>()
        if (marks.rise > 0) parts.add("${marks.rise} rise")
        if (marks.sink > 0) parts.add("${marks.sink} sink")
        if (marks.witness > 0) parts.add("${marks.witness} witness")
        if (marks.protect > 0) parts.add("${marks.protect} protect")
        if (marks.flag > 0) parts.add("${marks.flag} flag")
        if (marks.dispute > 0) parts.add("${marks.dispute} dispute")
        if (marks.appeal > 0) parts.add("${marks.appeal} appeal")
        if (marks.validate > 0) parts.add("${marks.validate} validate")
        if (marks.quarantine > 0) parts.add("${marks.quarantine} quarantine")
        if (marks.redeem > 0) parts.add("${marks.redeem} redeem")
        return parts.joinToString(" · ")
    }
}

/**
 * The Businesses door inside the Commons place room: it
 * stands under exactly the Commons door's guard — grown-up
 * members only. In family mode the Commons itself is an
 * absent space (FamilyMode's map: space 15 absent), so the
 * room that carries this door never stands there at all;
 * the Core refuses family accounts on every directory road
 * besides, reads included, with the directory's own family
 * sentence — the backstop, shown whole.
 */
object DirectoryDoor {
    fun stands(isKid: Boolean, familyKnownNotFamily: Boolean): Boolean =
        !isKid && familyKnownNotFamily
}

/** The directory wire: parsers and body builders, pure. */
object DirectoryWire {

    private fun stringList(array: JSONArray?): List<String> =
        (0 until (array?.length() ?: 0)).map { array!!.optString(it) }

    private fun nullableString(json: JSONObject, name: String): String? =
        if (json.isNull(name)) null else json.optString(name).ifBlank { null }

    private fun nullableDouble(json: JSONObject, name: String): Double? =
        if (json.isNull(name) || !json.has(name)) null else json.optDouble(name)

    fun parseCoverage(json: JSONObject): DirectoryCoverage {
        val regionsJson = json.optJSONArray("regions")
        return DirectoryCoverage(
            about = json.optString("about"),
            totalBusinesses = json.optInt("total_businesses"),
            totalRecords = json.optInt("total_records"),
            regions = (0 until (regionsJson?.length() ?: 0)).map { index ->
                val region = regionsJson!!.getJSONObject(index)
                DirectoryRegion(
                    region = region.optString("region"),
                    file = region.optString("file"),
                    packVersion = region.optString("pack_version"),
                    overtureRelease = region.optString("overture_release"),
                    ingestedAt = region.optString("ingested_at"),
                    count = region.optInt("count"),
                )
            },
            attribution = json.optString("attribution"),
        )
    }

    fun parseAnchor(json: JSONObject?): BusinessAnchor = BusinessAnchor(
        placeId = json?.optString("place_id").orEmpty(),
        method = json?.optString("method").orEmpty(),
        words = json?.optString("words").orEmpty(),
        distanceM = if (json == null) null else nullableDouble(json, "distance_m"),
        gazetteerName = if (json == null) null else nullableString(json, "gazetteer_name"),
    )

    fun parseThreadSummary(json: JSONObject?): BusinessThreadSummary = BusinessThreadSummary(
        materialized = json?.optBoolean("materialized") ?: false,
        topicId = if (json == null) null else nullableString(json, "topic_id"),
        foundedBy = if (json == null) null else nullableString(json, "founded_by"),
        foundedAtUnix = if (json == null || json.isNull("founded_at_unix")) null
            else json.optLong("founded_at_unix"),
        commentCount = json?.optInt("comment_count") ?: 0,
        correctionCount = json?.optInt("correction_count") ?: 0,
    )

    fun parseSummary(json: JSONObject): BusinessSummary = BusinessSummary(
        id = json.optString("id"),
        name = json.optString("name"),
        basicCategory = nullableString(json, "basic_category"),
        brand = nullableString(json, "brand"),
        anchor = parseAnchor(json.optJSONObject("anchor")),
        thread = parseThreadSummary(json.optJSONObject("thread")),
    )

    fun parseList(json: JSONObject): BusinessList {
        val place = json.optJSONObject("place")
        val businessesJson = json.optJSONArray("businesses")
        return BusinessList(
            placeId = place?.optString("id")?.ifBlank { null } ?: nullableString(json, "place"),
            placeName = place?.optString("name")?.ifBlank { null },
            query = nullableString(json, "query"),
            count = json.optInt("count"),
            businesses = (0 until (businessesJson?.length() ?: 0)).map {
                parseSummary(businessesJson!!.getJSONObject(it))
            },
        )
    }

    fun parsePage(json: JSONObject): BusinessPage {
        val business = json.getJSONObject("business")
        val thread = parseThreadSummary(json.optJSONObject("thread"))
        if (business.optBoolean("retired")) {
            return BusinessPage(
                id = business.optString("id"),
                retired = true,
                words = nullableString(json, "words"),
                facts = null,
                correctionsNote = null,
                thread = thread,
            )
        }
        val addressJson = business.optJSONObject("address") ?: JSONObject()
        val refreshJson = business.optJSONObject("refresh") ?: JSONObject()
        val sourcesJson = business.optJSONArray("sources")
        return BusinessPage(
            id = business.optString("id"),
            retired = false,
            words = null,
            facts = BusinessFacts(
                id = business.optString("id"),
                gers = nullableString(business, "gers"),
                name = business.optString("name"),
                basicCategory = nullableString(business, "basic_category"),
                taxonomy = nullableString(business, "taxonomy"),
                address = BusinessAddress(
                    freeform = nullableString(addressJson, "freeform"),
                    locality = nullableString(addressJson, "locality"),
                    region = nullableString(addressJson, "region"),
                    postcode = nullableString(addressJson, "postcode"),
                    country = nullableString(addressJson, "country"),
                ),
                lat = nullableDouble(business, "lat"),
                lon = nullableDouble(business, "lon"),
                phones = stringList(business.optJSONArray("phones")),
                websites = stringList(business.optJSONArray("websites")),
                brand = nullableString(business, "brand"),
                sources = (0 until (sourcesJson?.length() ?: 0)).map { index ->
                    val source = sourcesJson!!.getJSONObject(index)
                    BusinessSource(
                        dataset = source.optString("dataset"),
                        id = nullableString(source, "id"),
                        license = source.optString("license"),
                    )
                },
                confidence = nullableDouble(business, "confidence"),
                operatingStatus = nullableString(business, "operating_status"),
                anchor = parseAnchor(business.optJSONObject("anchor")),
                refresh = BusinessRefresh(
                    packVersion = refreshJson.optString("pack_version"),
                    region = refreshJson.optString("region"),
                    overtureRelease = refreshJson.optString("overture_release"),
                    ingestedAt = refreshJson.optString("ingested_at"),
                ),
            ),
            correctionsNote = nullableString(json, "corrections_note"),
            thread = thread,
        )
    }

    fun parseComment(json: JSONObject): DirectoryComment = DirectoryComment(
        postId = json.optString("post_id"),
        commentNo = json.optLong("comment_no"),
        author = json.optString("author"),
        body = nullableString(json, "body"),
        createdAtUnix = json.optLong("created_at_unix"),
        held = json.optBoolean("held"),
        state = json.optString("state"),
        stateWords = json.optString("state_words"),
        collapsed = json.optBoolean("collapsed"),
        correction = json.optBoolean("correction"),
        correctionLabel = nullableString(json, "correction_label"),
        marks = parseMarkCounts(json.optJSONObject("marks")),
    )

    fun parseThread(json: JSONObject): DirectoryThread {
        val commentsJson = json.optJSONArray("comments")
        val comments = (0 until (commentsJson?.length() ?: 0)).map {
            parseComment(commentsJson!!.getJSONObject(it))
        }
        return DirectoryThread(
            bizId = json.optString("biz_id"),
            materialized = json.optBoolean("materialized"),
            topicId = nullableString(json, "topic_id"),
            count = if (json.has("count")) json.optInt("count") else comments.size,
            comments = comments,
        )
    }

    /** The comment road's answer carries the spoken comment. */
    fun parseSpokenComment(json: JSONObject): DirectoryComment =
        parseComment(json.getJSONObject("comment"))

    fun parseMarkAnswer(json: JSONObject): DirectoryMarkAnswer {
        val case = json.optJSONObject("case")
        return DirectoryMarkAnswer(
            bizId = json.optString("biz_id"),
            postId = json.optString("post_id"),
            commentNo = json.optLong("comment_no"),
            messageId = json.optLong("message_id"),
            mark = json.optString("mark"),
            placed = json.optBoolean("placed"),
            counts = parseMarkCounts(json.optJSONObject("counts")),
            collapsed = json.optBoolean("collapsed"),
            caseId = if (case == null || case.isNull("id")) null else case.optLong("id"),
            caseKind = case?.optString("kind")?.ifBlank { null },
        )
    }

    fun buildCommentBody(body: String, correction: Boolean): JSONObject =
        JSONObject().put("body", body).put("correction", correction)

    fun buildMarkBody(mark: String): JSONObject =
        JSONObject().put("mark", mark)
}
