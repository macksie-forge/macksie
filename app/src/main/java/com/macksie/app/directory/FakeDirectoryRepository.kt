package com.macksie.app.directory

import com.macksie.app.table.MarkCounts
import java.io.IOException

/**
 * Offline stand-in: the Core's own fixture businesses in the
 * directory's own voice — two businesses in Crestview, one
 * near it, one listed under its county, one retired — with
 * threads that found on the first word, exactly as the Core
 * allows. A family member is refused in the Core's own
 * words, on reads as on writes; an unshelved fake answers
 * with the not-shelved sentence.
 */
class FakeDirectoryRepository(
    private val me: String = "maxwell",
    var family: Boolean = false,
    var shelved: Boolean = true,
) : DirectoryRepository {

    private data class Record(
        val facts: BusinessFacts?,
        val retired: Boolean = false,
    )

    private fun anchor(placeId: String, method: String, words: String, distanceM: Double? = null, gazetteer: String? = null) =
        BusinessAnchor(placeId, method, words, distanceM, gazetteer)

    private val crestview = "pl:US:FL:Okaloosa:4152311"
    private val okaloosa = "pl:US:FL:Okaloosa"

    private val refresh = BusinessRefresh("biz-fixture-1", "US-FL", "2026-11-18.0", "2026-12-01")

    private val records: Map<String, Record> = linkedMapOf(
        "biz:US:FL:1" to Record(
            BusinessFacts(
                id = "biz:US:FL:1",
                gers = "gers-1",
                name = "Sunrise Bakery",
                basicCategory = "bakery",
                taxonomy = "Bakery",
                address = BusinessAddress("123 Main St, Crestview, FL 32536", "Crestview", "FL", "32536", "US"),
                lat = 30.762,
                lon = -86.571,
                phones = listOf("+1-850-555-0101"),
                websites = listOf("https://sunrise.example"),
                brand = null,
                sources = listOf(
                    BusinessSource("meta", "m-1", "CDLA-Permissive-2.0"),
                    BusinessSource("Overture", null, "CDLA-Permissive-2.0"),
                ),
                confidence = 0.9,
                operatingStatus = "operating",
                anchor = anchor(crestview, "name_match", "in Crestview"),
                refresh = refresh,
            ),
        ),
        "biz:US:FL:2" to Record(
            BusinessFacts(
                id = "biz:US:FL:2",
                gers = "gers-2",
                name = "Crestview Hardware",
                basicCategory = "hardware_store",
                taxonomy = null,
                address = BusinessAddress(null, null, null, null, null),
                lat = null,
                lon = null,
                phones = emptyList(),
                websites = emptyList(),
                brand = null,
                sources = emptyList(),
                confidence = null,
                operatingStatus = null,
                anchor = anchor(crestview, "name_match", "in Crestview"),
                refresh = refresh,
            ),
        ),
        "biz:US:FL:3" to Record(
            BusinessFacts(
                id = "biz:US:FL:3",
                gers = "gers-3",
                name = "Roadside Diner",
                basicCategory = "restaurant",
                taxonomy = null,
                address = BusinessAddress(null, null, null, null, null),
                lat = null,
                lon = null,
                phones = emptyList(),
                websites = emptyList(),
                brand = null,
                sources = emptyList(),
                confidence = null,
                operatingStatus = null,
                anchor = anchor(crestview, "nearest", "near Crestview", 1080.0, "Baker"),
                refresh = refresh,
            ),
        ),
        "biz:US:FL:4" to Record(
            BusinessFacts(
                id = "biz:US:FL:4",
                gers = "gers-4",
                name = "County Records Office",
                basicCategory = "government_office",
                taxonomy = null,
                address = BusinessAddress(null, null, null, null, null),
                lat = null,
                lon = null,
                phones = emptyList(),
                websites = emptyList(),
                brand = null,
                sources = emptyList(),
                confidence = null,
                operatingStatus = null,
                anchor = anchor(okaloosa, "admin", "listed under Okaloosa County"),
                refresh = refresh,
            ),
        ),
        "biz:US:FL:9" to Record(null, retired = true),
    )

    private val threads = mutableMapOf<String, MutableList<DirectoryComment>>()
    private val foundedBy = mutableMapOf<String, String>()
    private var nextCommentNo = 1L
    private var nextPost = 1
    private var clock = 1_796_000_000L

    private fun gate() {
        if (family) throw IOException(DirectoryWords.FAMILY_SENTENCE)
        if (!shelved) throw IOException(DirectoryWords.NOT_SHELVED_SENTENCE)
    }

    private fun record(bizId: String): Record =
        records[bizId] ?: throw IOException(
            "That business is not in the directory. The directory holds the businesses its packs name.",
        )

    private fun threadSummary(bizId: String): BusinessThreadSummary {
        val comments = threads[bizId]
        return BusinessThreadSummary(
            materialized = comments != null,
            topicId = if (comments != null) "topic-$bizId" else null,
            foundedBy = foundedBy[bizId],
            foundedAtUnix = comments?.firstOrNull()?.createdAtUnix,
            commentCount = comments?.size ?: 0,
            correctionCount = comments?.count { it.correction } ?: 0,
        )
    }

    private fun summary(bizId: String, record: Record): BusinessSummary {
        val facts = record.facts!!
        return BusinessSummary(
            id = bizId,
            name = facts.name,
            basicCategory = facts.basicCategory,
            brand = facts.brand,
            anchor = facts.anchor,
            thread = threadSummary(bizId),
        )
    }

    /** Businesses under a place: the place itself, or its
     *  subtree by the id's own shape (a county holds its towns). */
    private fun under(placeId: String): List<Pair<String, Record>> =
        records.entries
            .filter { (_, record) -> !record.retired }
            .filter { (_, record) ->
                val anchorPlace = record.facts!!.anchor.placeId
                anchorPlace == placeId || anchorPlace.startsWith("$placeId:")
            }
            .map { it.key to it.value }

    private fun page(
        sorted: List<BusinessSummary>,
        limit: Int,
        before: String?,
    ): List<BusinessSummary> {
        val start = if (before == null) 0
            else sorted.indexOfFirst { it.id == before }.let { if (it < 0) sorted.size else it + 1 }
        return sorted.drop(start).take(limit.coerceIn(1, 200))
    }

    override suspend fun coverage(): DirectoryCoverage {
        gate()
        return DirectoryCoverage(
            about = DirectoryWords.ABOUT,
            totalBusinesses = records.values.count { !it.retired },
            totalRecords = records.size,
            regions = listOf(
                DirectoryRegion("US-FL", "biz-v2026.1-US-FL.mbk-biz.gz", "biz-fixture-1", "2026-11-18.0", "2026-12-01", records.size),
            ),
            attribution = "© Overture Maps Foundation, places theme. Data from Meta. Available under CDLA Permissive 2.0.",
        )
    }

    override suspend fun businessesInPlace(
        placeId: String,
        discussed: Boolean,
        limit: Int,
        before: String?,
    ): BusinessList {
        gate()
        val all = under(placeId).map { (id, record) -> summary(id, record) }
        val sorted = if (discussed) {
            all.sortedWith(
                compareByDescending<BusinessSummary> { summary ->
                    threads[summary.id]?.lastOrNull()?.createdAtUnix ?: 0L
                }.thenBy { it.name.lowercase() }.thenBy { it.id },
            )
        } else {
            all.sortedWith(compareBy<BusinessSummary> { it.name.lowercase() }.thenBy { it.id })
        }
        return BusinessList(placeId, null, null, all.size, page(sorted, limit, before))
    }

    override suspend fun search(
        query: String,
        placeId: String?,
        limit: Int,
        before: String?,
    ): BusinessList {
        gate()
        val needle = query.trim().lowercase()
        val pool = if (placeId == null) {
            records.entries.filter { !it.value.retired }.map { it.key to it.value }
        } else {
            under(placeId)
        }
        val found = pool
            .filter { (_, record) -> needle.isEmpty() || record.facts!!.name.lowercase().contains(needle) }
            .map { (id, record) -> summary(id, record) }
            .sortedWith(compareBy<BusinessSummary> { it.name.lowercase() }.thenBy { it.id })
        return BusinessList(placeId, null, query, found.size, page(found, limit, before))
    }

    override suspend fun business(bizId: String): BusinessPage {
        gate()
        val record = record(bizId)
        return if (record.retired) {
            BusinessPage(bizId, true, DirectoryWords.RETIRED_WORDS, null, null, threadSummary(bizId))
        } else {
            BusinessPage(
                id = bizId,
                retired = false,
                words = null,
                facts = record.facts,
                correctionsNote = DirectoryWords.CORRECTIONS_NOTE,
                thread = threadSummary(bizId),
            )
        }
    }

    override suspend fun comments(bizId: String, limit: Int, before: String?): DirectoryThread {
        gate()
        record(bizId)
        val all = threads[bizId] ?: return DirectoryThread(bizId, false, null, 0, emptyList())
        val visible = all.filter { !(it.held && it.author != me) }
        val start = if (before == null) 0
            else visible.indexOfFirst { it.postId == before }.let { if (it < 0) visible.size else it + 1 }
        return DirectoryThread(
            bizId = bizId,
            materialized = true,
            topicId = "topic-$bizId",
            count = visible.size,
            comments = visible.drop(start).take(limit.coerceIn(1, 200)),
        )
    }

    override suspend fun postComment(bizId: String, body: String, correction: Boolean): DirectoryComment {
        gate()
        record(bizId)
        if (body.isBlank() || body.length > 16 * 1024) {
            throw IOException("A comment carries words: between one letter and 16 KiB of them.")
        }
        clock += 60
        val comment = DirectoryComment(
            postId = "post-${nextPost++}",
            commentNo = nextCommentNo++,
            author = me,
            body = body,
            createdAtUnix = clock,
            held = false,
            state = "standing",
            stateWords = "",
            collapsed = false,
            correction = correction,
            correctionLabel = if (correction) DirectoryWords.CORRECTION_LABEL else null,
            marks = MarkCounts(),
        )
        val thread = threads.getOrPut(bizId) { mutableListOf() }
        if (thread.isEmpty()) foundedBy[bizId] = me
        thread.add(comment)
        return comment
    }

    override suspend fun mark(bizId: String, postId: String, mark: String): DirectoryMarkAnswer {
        gate()
        record(bizId)
        val thread = threads[bizId]
        val index = thread?.indexOfFirst { it.postId == postId } ?: -1
        if (thread == null || index < 0) throw IOException("No comment by that name on this business.")
        val comment = thread[index]
        val counts = when (mark) {
            "rise" -> comment.marks.copy(rise = comment.marks.rise + 1)
            "sink" -> comment.marks.copy(sink = comment.marks.sink + 1)
            "witness" -> comment.marks.copy(witness = comment.marks.witness + 1)
            "protect" -> comment.marks.copy(protect = comment.marks.protect + 1)
            "flag" -> comment.marks.copy(flag = comment.marks.flag + 1)
            "dispute" -> comment.marks.copy(dispute = comment.marks.dispute + 1)
            "appeal" -> comment.marks.copy(appeal = comment.marks.appeal + 1)
            "validate" -> comment.marks.copy(validate = comment.marks.validate + 1)
            "quarantine" -> comment.marks.copy(quarantine = comment.marks.quarantine + 1)
            "redeem" -> comment.marks.copy(redeem = comment.marks.redeem + 1)
            else -> throw IOException(
                "A mark is one of the ten: rise, sink, witness, protect, flag, dispute, appeal, validate, quarantine, redeem",
            )
        }
        val collapsed = counts.sink - counts.rise >= 1
        thread[index] = comment.copy(
            marks = counts,
            collapsed = collapsed,
            state = if (collapsed) "collapsed" else comment.state,
            stateWords = if (collapsed) "These words stand collapsed under their marks." else comment.stateWords,
        )
        return DirectoryMarkAnswer(
            bizId = bizId,
            postId = postId,
            commentNo = comment.commentNo,
            messageId = (1L shl 62) + comment.commentNo,
            mark = mark,
            placed = true,
            counts = counts,
            collapsed = collapsed,
            caseId = if (mark == "flag") 1L else null,
            caseKind = if (mark == "flag") "business_comment" else null,
        )
    }
}
