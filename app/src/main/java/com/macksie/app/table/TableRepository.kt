package com.macksie.app.table

import com.macksie.app.auth.SessionManager
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.emitAll
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL

data class TableVote(
    val member: String,
    val verdict: String,
    val reason: String = "",
    val ground: String? = null,
    val atUnix: Long? = null,
)

data class TableStatement(val member: String, val words: String, val atUnix: Long? = null)

data class TableAppeal(
    val by: String,
    val status: String,
    val panel: List<String> = emptyList(),
    val votes: List<TableVote> = emptyList(),
    val openedAtUnix: Long? = null,
    val decidedAtUnix: Long? = null,
)

data class MarkCounts(
    val rise: Long = 0, val sink: Long = 0, val witness: Long = 0, val protect: Long = 0,
    val flag: Long = 0, val dispute: Long = 0, val appeal: Long = 0, val validate: Long = 0,
    val quarantine: Long = 0, val redeem: Long = 0,
)

data class TableAccounting(
    val casesOpened: Long = 0, val verdicts: Long = 0, val removals: Long = 0, val keeps: Long = 0,
    val casts: Long = 0,
    val byGround: Map<String, Long> = emptyMap(), val collapses: Long = 0, val uncollapses: Long = 0,
    val huntQuarantines: Long = 0, val huntEscalations: Long = 0, val appealsOpened: Long = 0,
    val appealsRestored: Long = 0, val appealsUpheld: Long = 0,
)

data class HuntChecklist(
    val preservationConfirmedBy: String? = null,
    val freezeConfirmedBy: String? = null,
    val verifiedBy: String? = null,
)
data class EvidenceAccess(val member: String, val atUnix: Long? = null, val what: String = "")
data class HuntEvidence(
    val preservedAtUnix: Long? = null, val preservedBy: String? = null,
    val checklist: HuntChecklist = HuntChecklist(), val accessLog: List<EvidenceAccess> = emptyList(),
)
data class HuntReport(val procedure: String = "", val note: String = "")
data class HuntRecord(
    val caseId: Long, val category: String? = null, val contentHash: String? = null,
    val quarantined: Boolean = false, val quarantinedAtUnix: Long? = null,
    val from: String = "", val flaggedBy: String = "", val status: String = "",
    val report: HuntReport = HuntReport(), val evidence: HuntEvidence = HuntEvidence(),
)

fun JSONObject.optNullableString(name: String): String? =
    if (!has(name) || isNull(name)) null else optString(name).takeIf { it.isNotBlank() }
fun JSONObject.optNullableLong(name: String): Long? =
    if (!has(name) || isNull(name)) null else optLong(name)

fun parseStringList(arr: org.json.JSONArray?): List<String> =
    if (arr == null) emptyList() else (0 until arr.length()).map { arr.optString(it) }

fun parsePanelMembers(panel: JSONObject?): List<String> =
    if (panel == null) emptyList() else parseStringList(panel.optJSONArray("members"))

fun parseTableVote(v: JSONObject): TableVote = TableVote(
    member = v.optString("member"), verdict = v.optString("verdict"),
    reason = v.optString("reason"), ground = v.optNullableString("ground"),
    atUnix = v.optNullableLong("at_unix"),
)

fun parseTableAppeal(a: JSONObject?): TableAppeal? {
    if (a == null) return null
    val votesJson = a.optJSONArray("votes")
    return TableAppeal(
        by = a.optString("by"), status = a.optString("status"),
        panel = parsePanelMembers(a.optJSONObject("panel")),
        votes = if (votesJson == null) emptyList() else (0 until votesJson.length()).map { parseTableVote(votesJson.getJSONObject(it)) },
        openedAtUnix = a.optNullableLong("opened_at_unix"),
        decidedAtUnix = a.optNullableLong("decided_at_unix"),
    )
}

data class TableCase(
    val id: Long,
    val messageId: Long,
    val from: String,
    val body: String,
    val flaggedBy: String,
    val status: String,
    val votes: List<TableVote>,
    val kind: String = "",
    val cited: List<Long> = emptyList(),
    val category: String? = null,
    val contentHash: String? = null,
    val quarantined: Boolean = false,
    val panel: List<String> = emptyList(),
    val decidedGround: String? = null,
    val statements: List<TableStatement> = emptyList(),
    val appeal: TableAppeal? = null,
    val clockStage: String? = null,
    val clockDueAt: Long? = null,
    val clockOverdue: Boolean = false,
    val openedAtUnix: Long? = null,
    val decidedAtUnix: Long? = null,
    val quarantinedAtUnix: Long? = null,
    /** The place this case belongs to, when it was born in a
     *  place's rooms (Commons Slice 3), and the court that
     *  stands over it: "chapter", "trustee", "carried",
     *  "appeal", or "founding". */
    val placeId: String? = null,
    val courtKind: String? = null,
    val courtPlaceName: String? = null,
    val carriedBy: String? = null,
    /** A photo case's reference (Teddy Quest slice 3): the
     *  photograph's owner, its specimen and path, the
     *  specimen's name, who asked for the public shelf, and
     *  the house screen's flag sentences. */
    /** The Centre's stamp on the good side (run #10): these
     *  words were weighed by a panel and cleared. */
    val weighedAndCleared: Boolean = false,
    /** An Ivy case's content reference (run #10): the clip
     *  the held words stand on, and the comment itself when
     *  the case judges a comment. */
    val ivyVideoId: String? = null,
    val ivyCommentId: String? = null,
    val photoOwner: String? = null,
    val photoSpecimenId: String? = null,
    val photoPath: String? = null,
    val photoSpecimenName: String? = null,
    val photoAskedBy: String? = null,
    val screenFlags: List<String> = emptyList(),
) {
    val isConduct: Boolean get() = kind == "warning" || kind == "demotion" || kind == "restoration"
    val isHunt: Boolean get() = kind == "hunt"
    /** A photo case, ordinary or the Hunt's: the Core marks
     *  it with kind "photo", and a Hunt photo case still
     *  carries its photo reference under kind "hunt". Either
     *  way it is not appealable and its vote is YES/NO. */
    val isPhoto: Boolean get() = kind == "photo" || photoPath != null
    /** An Ivy case (run #10): held Ivy content weighed at
     *  the Centre. */
    val isIvy: Boolean get() = kind == "ivy"
    /** Whether a panel may speak the Centre's third verdict
     *  on this case: CAST — lawful but flagged, sent to the
     *  Dark Side. Never the Hunt's (its ground is illegality),
     *  never a conduct case (it judges a member), never a
     *  photo (object only), never a directory comment (weighed
     *  where it stands) — the Core refuses those, and the
     *  face does not offer them. */
    val canCast: Boolean get() =
        status == "open" && !isHunt && !isConduct && !isPhoto && kind != "business_comment"
}

fun parseTableCase(entry: JSONObject): TableCase {
    val votesJson = entry.optJSONArray("votes")
    val citedJson = entry.optJSONArray("cited")
    val statementsJson = entry.optJSONArray("statements")
    val clock = entry.optJSONObject("clock")
    // A photo case's reference (Teddy slice 3): it may ride
    // in a nested "photo" object, beside the case at the top
    // level, or both — every name reads tolerantly.
    val photo = entry.optJSONObject("photo")
    fun photoStr(vararg names: String): String? {
        for (name in names) {
            photo?.optNullableString(name)?.let { return it }
            entry.optNullableString(name)?.let { return it }
        }
        return null
    }
    val flagsJson = photo?.optJSONArray("flags")
        ?: photo?.optJSONArray("screen_flags")
        ?: entry.optJSONArray("screen_flags")
        ?: entry.optJSONArray("flags")
    return TableCase(
        id = entry.optLong("id"),
        messageId = entry.optLong("message_id"),
        from = entry.optString("from"),
        body = entry.optString("body"),
        flaggedBy = entry.optString("flagged_by"),
        status = entry.optString("status"),
        votes = if (votesJson == null) emptyList() else (0 until votesJson.length()).map { parseTableVote(votesJson.getJSONObject(it)) },
        kind = entry.optString("kind"),
        cited = if (citedJson == null) emptyList() else (0 until citedJson.length()).map { citedJson.optLong(it) },
        category = entry.optNullableString("category"),
        contentHash = entry.optNullableString("content_hash"),
        quarantined = entry.optBoolean("quarantined"),
        panel = parsePanelMembers(entry.optJSONObject("panel")),
        decidedGround = entry.optNullableString("decided_ground"),
        statements = if (statementsJson == null) emptyList() else (0 until statementsJson.length()).map {
            val s = statementsJson.getJSONObject(it)
            TableStatement(s.optString("member"), s.optString("words"), s.optNullableLong("at_unix"))
        },
        appeal = parseTableAppeal(entry.optJSONObject("appeal")),
        clockStage = clock?.optNullableString("stage"),
        clockDueAt = clock?.optNullableLong("due_at_unix"),
        clockOverdue = clock?.optBoolean("overdue") ?: false,
        openedAtUnix = entry.optNullableLong("opened_at_unix") ?: entry.optNullableLong("opened_at") ?: entry.optNullableLong("created_at_unix"),
        decidedAtUnix = entry.optNullableLong("decided_at_unix"),
        quarantinedAtUnix = entry.optNullableLong("quarantined_at_unix"),
        placeId = entry.optNullableString("place_id"),
        courtKind = entry.optJSONObject("court")?.optNullableString("kind"),
        courtPlaceName = entry.optJSONObject("court")?.optNullableString("place_name"),
        carriedBy = entry.optJSONObject("court")?.optNullableString("carried_by")
            ?: entry.optNullableString("carried_by"),
        weighedAndCleared = entry.optBoolean("weighed_and_cleared"),
        ivyVideoId = entry.optJSONObject("ivy")?.optNullableString("video_id"),
        ivyCommentId = entry.optJSONObject("ivy")?.optNullableString("comment_id"),
        photoOwner = photoStr("owner", "photo_owner"),
        photoSpecimenId = photoStr("specimen_id", "specimen", "photo_specimen_id"),
        photoPath = photoStr("path", "photo_path"),
        photoSpecimenName = photoStr("specimen_name", "name"),
        photoAskedBy = photoStr("asked_by"),
        screenFlags = parseStringList(flagsJson),
    )
}

/** A case's court in plain words (Commons Slice 3): where a
 *  founding case says nothing, a place's case names its
 *  court — its chapter, the trust, the carrying, the appeal. */
fun courtLine(case: TableCase): String? = when (case.courtKind) {
    "chapter" -> "Before the chapter of ${case.courtPlaceName ?: "its place"}."
    "trustee" -> "A case of ${case.courtPlaceName ?: "a place"} — held in trust by the founding Table."
    "carried" -> "A case of ${case.courtPlaceName ?: "a place"} — carried up to the founding Table by ${case.carriedBy ?: "its steward"}."
    "appeal" -> "On appeal — the founding Table hears it."
    else -> null
}

data class TableLedgerEntry(
    val seq: Long,
    val kind: String,
    val caseId: Long,
    val actor: String,
    val verdict: String?,
    val appealVerdict: String? = null,
    val category: String? = null,
    val contentHash: String? = null,
    val panel: List<String> = emptyList(),
    val ground: String? = null,
    val reason: String? = null,
    val sanction: String? = null,
    val minorityNotes: List<String> = emptyList(),
    val netSink: Long? = null,
    val markCounts: MarkCounts = MarkCounts(),
)

fun parseMarkCounts(o: JSONObject?): MarkCounts {
    if (o == null) return MarkCounts()
    return MarkCounts(o.optLong("rise"), o.optLong("sink"), o.optLong("witness"), o.optLong("protect"), o.optLong("flag"), o.optLong("dispute"), o.optLong("appeal"), o.optLong("validate"), o.optLong("quarantine"), o.optLong("redeem"))
}

fun parseTableLedgerEntry(entry: JSONObject): TableLedgerEntry {
    val minorityJson = entry.optJSONArray("minority_notes")
    val panelJson = entry.optJSONArray("panel")
    return TableLedgerEntry(
        seq = entry.optLong("seq"), kind = entry.optString("kind"), caseId = entry.optLong("case_id"),
        actor = entry.optString("actor"), verdict = entry.optString("verdict").takeIf { it.isNotBlank() },
        appealVerdict = entry.optNullableString("appeal_verdict"),
        category = entry.optNullableString("category"), contentHash = entry.optNullableString("content_hash"),
        panel = parseStringList(panelJson),
        ground = entry.optNullableString("ground"), reason = entry.optNullableString("reason"),
        sanction = entry.optNullableString("sanction"),
        minorityNotes = if (minorityJson == null) emptyList() else (0 until minorityJson.length()).map {
            val m = minorityJson.optJSONObject(it)
            if (m != null) "${m.optString("member")}: ${m.optString("reason")}" else minorityJson.optString(it)
        },
        netSink = entry.optNullableLong("net_sink"),
        markCounts = parseMarkCounts(entry.optJSONObject("mark_counts")),
    )
}

fun parseTableAccounting(o: JSONObject?): TableAccounting {
    if (o == null) return TableAccounting()
    val byGround = mutableMapOf<String, Long>()
    val bg = o.optJSONObject("by_ground")
    if (bg != null) { val keys = bg.keys(); while (keys.hasNext()) { val k = keys.next(); byGround[k] = bg.optLong(k) } }
    return TableAccounting(
        casesOpened = o.optLong("cases_opened"), verdicts = o.optLong("verdicts"), removals = o.optLong("removals"), keeps = o.optLong("keeps"),
        casts = o.optLong("casts"),
        byGround = byGround, collapses = o.optLong("collapses"), uncollapses = o.optLong("uncollapses"),
        huntQuarantines = o.optLong("hunt_quarantines"), huntEscalations = o.optLong("hunt_escalations"),
        appealsOpened = o.optLong("appeals_opened"), appealsRestored = o.optLong("appeals_restored"), appealsUpheld = o.optLong("appeals_upheld"),
    )
}

data class TableSnapshot(
    val member: String,
    val seated: Boolean,
    val seats: List<String>,
    val cases: List<TableCase>,
    val ledger: List<TableLedgerEntry>,
    val duty: List<String> = emptyList(),
    val accounting: TableAccounting = TableAccounting(),
) {
    val openCases: List<TableCase> get() = cases.filter { it.status == "open" }
    val openAppeals: List<TableCase> get() = cases.filter { it.appeal?.status == "open" }
    /** Photo cases are not appealable (Teddy slice 3): a held
     *  photo is simply asked for again with a new photograph. */
    val appealable: List<TableCase> get() = cases.filter { it.status == "removed" && it.from == member && it.appeal == null && !it.isPhoto }
}

fun parseTableSnapshot(json: JSONObject): TableSnapshot {
    val casesJson = json.optJSONArray("cases")
    val cases = if (casesJson == null) emptyList() else (0 until casesJson.length()).mapNotNull { casesJson.optJSONObject(it)?.let { e -> parseTableCase(e) } }
    val ledgerJson = json.optJSONArray("ledger")
    return TableSnapshot(
        member = json.optString("member"), seated = json.optBoolean("seated"),
        seats = parseStringList(json.optJSONArray("seats")), cases = cases,
        ledger = if (ledgerJson == null) emptyList() else (0 until ledgerJson.length()).map { parseTableLedgerEntry(ledgerJson.getJSONObject(it)) },
        duty = parseStringList(json.optJSONArray("duty")),
        accounting = parseTableAccounting(json.optJSONObject("accounting")),
    )
}

fun parseHuntChecklist(o: JSONObject?): HuntChecklist {
    if (o == null) return HuntChecklist()
    return HuntChecklist(o.optNullableString("preservation_confirmed_by"), o.optNullableString("freeze_confirmed_by"), o.optNullableString("verified_by"))
}
fun parseHuntEvidence(o: JSONObject?): HuntEvidence {
    if (o == null) return HuntEvidence()
    val logJson = o.optJSONArray("access_log")
    return HuntEvidence(
        preservedAtUnix = o.optNullableLong("preserved_at_unix"), preservedBy = o.optNullableString("preserved_by"),
        checklist = parseHuntChecklist(o.optJSONObject("checklist")),
        accessLog = if (logJson == null) emptyList() else (0 until logJson.length()).map {
            val a = logJson.getJSONObject(it); EvidenceAccess(a.optString("member"), a.optNullableLong("at_unix"), a.optString("what"))
        },
    )
}
fun parseHuntRecord(json: JSONObject): HuntRecord {
    val report = json.optJSONObject("report")
    return HuntRecord(
        caseId = json.optLong("case_id"), category = json.optNullableString("category"), contentHash = json.optNullableString("content_hash"),
        quarantined = json.optBoolean("quarantined"), quarantinedAtUnix = json.optNullableLong("quarantined_at_unix"),
        from = json.optString("from"), flaggedBy = json.optString("flagged_by"), status = json.optString("status"),
        report = HuntReport(report?.optString("procedure") ?: "", report?.optString("note") ?: ""),
        evidence = parseHuntEvidence(json.optJSONObject("evidence")),
    )
}

/** One thing standing in the Dark Side (the Centre, run
 *  #10): words the Table cast — lawful but flagged — wearing
 *  their red mark. */
data class DarkItem(
    val id: Long,
    val kind: String,
    val sourceId: String,
    val author: String,
    val body: String,
    val markedRed: Boolean,
    val caseId: Long,
    val castAtUnix: Long? = null,
)

/** The Dark Side room as the Core answered it: "lit" for an
 *  opted-in adult (items named), "dark" for an adult who has
 *  not lifted the veil (nothing named), and — in the view
 *  model — "none" for a child, whose road answers 404
 *  exactly as a room that does not exist answers. */
data class DarkRoom(
    val standing: String,
    val line: String = "",
    val items: List<DarkItem> = emptyList(),
)

fun parseDarkItem(entry: JSONObject): DarkItem = DarkItem(
    id = entry.optLong("id"),
    kind = entry.optString("kind"),
    sourceId = entry.optString("source_id"),
    author = entry.optString("author"),
    body = entry.optString("body"),
    markedRed = entry.optBoolean("marked_red"),
    caseId = entry.optLong("case_id"),
    castAtUnix = entry.optNullableLong("cast_at_unix"),
)

fun parseDarkRoom(json: JSONObject): DarkRoom {
    val itemsJson = json.optJSONArray("items")
    return DarkRoom(
        standing = json.optString("standing"),
        line = json.optString("line"),
        items = if (itemsJson == null) emptyList() else (0 until itemsJson.length()).mapNotNull {
            itemsJson.optJSONObject(it)?.let { item -> parseDarkItem(item) }
        },
    )
}

fun buildDarkFlagPayload(itemId: Long): JSONObject = JSONObject().put("item_id", itemId)

fun buildVotePayload(caseId: Long, verdict: String, reason: String, ground: String?): JSONObject {
    val o = JSONObject().put("case_id", caseId).put("verdict", verdict).put("reason", reason)
    if (ground != null) o.put("ground", ground)
    return o
}
fun buildAppealVotePayload(caseId: Long, verdict: String, reason: String): JSONObject =
    JSONObject().put("case_id", caseId).put("verdict", verdict).put("reason", reason)
fun buildStatementPayload(caseId: Long, words: String): JSONObject =
    JSONObject().put("case_id", caseId).put("words", words)
fun buildAppealPayload(caseId: Long): JSONObject = JSONObject().put("case_id", caseId)

/** The carry body (Commons Slice 3): a place's steward
 *  carries its chapter's case up to the founding Table. */
fun buildCarryPayload(caseId: Long): JSONObject = JSONObject().put("case_id", caseId)
fun buildHuntRecordPayload(caseId: Long): JSONObject = JSONObject().put("case_id", caseId)
fun buildHuntChecklistPayload(caseId: Long, step: String): JSONObject =
    JSONObject().put("case_id", caseId).put("step", step)

interface TableRepository {
    fun observeTable(): Flow<TableSnapshot?>
    suspend fun setSeat(sit: Boolean)
    suspend fun vote(caseId: Long, verdict: String, reason: String = "", ground: String? = null)
    suspend fun flag(messageId: Long)
    suspend fun appeal(caseId: Long)
    suspend fun appealVote(caseId: Long, verdict: String, reason: String)
    suspend fun carry(caseId: Long)
    suspend fun statement(caseId: Long, words: String)
    suspend fun huntRecord(caseId: Long): HuntRecord
    suspend fun huntChecklist(caseId: Long, step: String): HuntEvidence
    /** The Dark Side room (the Centre): the Core's gate
     *  answers — a child's call fails with the room that does
     *  not exist's 404, and the view model reads it so. */
    suspend fun darkRoom(): DarkRoom
    /** Flag what stands in the Dark Side: harassment is
     *  moderated even there, and the flag opens a case. */
    suspend fun flagDark(itemId: Long)
}

class HttpTableRepository(
    private val baseUrl: String,
    private val sessionManager: SessionManager,
) : TableRepository {
    private val snapshots = MutableStateFlow<TableSnapshot?>(null)
    override fun observeTable(): Flow<TableSnapshot?> = flow {
        coroutineScope {
            val poll = launch { while (isActive) { runCatching { refresh() }; delay(POLL_INTERVAL_MS) } }
            try { emitAll(snapshots) } finally { poll.cancel() }
        }
    }
    override suspend fun setSeat(sit: Boolean) { post("/api/v1/table/seat", JSONObject().put("sit", sit)); runCatching { refresh() } }
    override suspend fun flag(messageId: Long) { post("/api/v1/table/flag", JSONObject().put("message_id", messageId)); runCatching { refresh() } }
    override suspend fun vote(caseId: Long, verdict: String, reason: String, ground: String?) {
        post("/api/v1/table/vote", buildVotePayload(caseId, verdict, reason, ground)); runCatching { refresh() }
    }
    override suspend fun appeal(caseId: Long) { post("/api/v1/table/appeal", buildAppealPayload(caseId)); runCatching { refresh() } }
    override suspend fun carry(caseId: Long) { post("/api/v1/table/carry", buildCarryPayload(caseId)); runCatching { refresh() } }
    override suspend fun appealVote(caseId: Long, verdict: String, reason: String) {
        post("/api/v1/table/appeal/vote", buildAppealVotePayload(caseId, verdict, reason)); runCatching { refresh() }
    }
    override suspend fun statement(caseId: Long, words: String) {
        post("/api/v1/table/statement", buildStatementPayload(caseId, words)); runCatching { refresh() }
    }
    override suspend fun huntRecord(caseId: Long): HuntRecord {
        val json = post("/api/v1/table/hunt/record", buildHuntRecordPayload(caseId)); return parseHuntRecord(json)
    }
    override suspend fun huntChecklist(caseId: Long, step: String): HuntEvidence {
        val json = post("/api/v1/table/hunt/checklist", buildHuntChecklistPayload(caseId, step))
        val ev = json.optJSONObject("evidence")
        return if (ev != null) parseHuntEvidence(ev) else parseHuntEvidence(json)
    }
    override suspend fun darkRoom(): DarkRoom = parseDarkRoom(get("/api/v1/centre/dark"))
    override suspend fun flagDark(itemId: Long) { post("/api/v1/centre/dark/flag", buildDarkFlagPayload(itemId)) }
    private suspend fun refresh() { snapshots.value = parseTableSnapshot(get("/api/v1/table")) }
    private suspend fun get(path: String): JSONObject = request("GET", path, null)
    private suspend fun post(path: String, payload: JSONObject): JSONObject = request("POST", path, payload)
    private suspend fun request(method: String, path: String, payload: JSONObject?): JSONObject {
        val session = sessionManager.current() ?: throw HttpFailure(401, "There is no session to sit with.")
        return withContext(Dispatchers.IO) {
            val connection = URL(baseUrl.trimEnd('/') + path).openConnection() as HttpURLConnection
            try {
                connection.requestMethod = method; connection.connectTimeout = 10_000; connection.readTimeout = 10_000
                connection.setRequestProperty("Authorization", "Bearer ${session.tokens.accessToken}")
                if (payload != null) {
                    connection.doOutput = true; connection.setRequestProperty("Content-Type", "application/json")
                    connection.outputStream.use { it.write(payload.toString().toByteArray(Charsets.UTF_8)) }
                }
                val code = connection.responseCode
                val text = (if (code in 200..299) connection.inputStream else connection.errorStream)?.bufferedReader()?.readText().orEmpty()
                if (code !in 200..299) {
                    val message = runCatching { JSONObject(text).optString("error") }.getOrNull()?.takeIf { it.isNotBlank() } ?: "The Table answered $code."
                    throw HttpFailure(code, message)
                }
                JSONObject(text)
            } finally { connection.disconnect() }
        }
    }
    class HttpFailure(val code: Int, message: String) : Exception(message)
    private companion object { const val POLL_INTERVAL_MS = 4_000L }
}
