package com.macksie.app.fair

import org.json.JSONArray
import org.json.JSONObject
import java.security.MessageDigest
import java.util.Locale

/**
 * THE FAIR — SLICE C1: THE COMPUTE MARKET (COMPUTE-AND-
 * STORAGE-MARKET.md §1 + §4, the app half). Members sell
 * hours of their own machines to each other: one class
 * only in C1 — TRANSCRIBE. A buyer sends sound; the
 * seller's machine hears it and writes the words.
 *
 * The wire shapes are the Core's own (core/src/market.rs,
 * compute_offer_json / compute_job_json), parsed
 * null-tolerantly in the house style.
 *
 * THE PRIVACY TRUTH (§1.4) is not a warning label here —
 * it is the market's shape: compute sees its inputs.
 * The Core's words ride every answer's `words` field and
 * stand whole over the send act. They are rendered, never
 * paraphrased.
 *
 * Prices are FREE-FORM, as in S1: carried exactly as
 * written. Confirm RECORDS a settlement; no money moves.
 */

/** The hardware card the seller's Core DETECTED on its
 *  own machine (§1.1): the CPU as the machine names it,
 *  the core count, and the GPU as the machine names it —
 *  never typed claims. */
data class ComputeHardware(
    val cpu: String,
    val cores: Long,
    val gpu: String,
)

/** One seller's witnessed record (§1.1): jobs done,
 *  confirmed, disputed — COUNTS from the job records. */
data class ComputeRecord(
    val jobsDone: Long,
    val jobsConfirmed: Long,
    val jobsDisputed: Long,
)

/** One standing compute offer on the board (§1.1). */
data class ComputeOffer(
    val member: String,
    val computeClass: String,
    val hardware: ComputeHardware,
    val price: String,
    val windowStartHour: Long,
    val windowEndHour: Long,
    val windowWords: String,
    val maxQueue: Long,
    val model: String,
    val state: String,
    val createdAt: Long,
    val record: ComputeRecord,
    val words: String,
)

/** One job's meter (§1.7): the sound's seconds, the wall
 *  seconds, the CPU seconds, the share of one core, and
 *  the model that listened. The meter is evidence; the
 *  price is the bill. */
data class ComputeMetering(
    val secondsWall: Double,
    val secondsCpu: Double,
    val cpuShare: Double,
    val inputSeconds: Double,
    val model: String,
)

/** One job's recorded settlement (§1.6): amount as
 *  written, payment hash (the receipt), the day. */
data class ComputeSettlement(
    val amount: String,
    val paymentHash: String,
    val at: Long,
)

/** One job's dispute (§1.8): who opened it, their plain
 *  reason, and the Table case id when one stands. The
 *  evidence — hashes and meter — never rides this shape;
 *  it stands on the Core's job record. */
data class ComputeDispute(
    val by: String,
    val reason: String,
    val tableCaseId: Long?,
    val at: Long,
)

/** One compute job (§1.2), either side. The result text
 *  stands here only on the buyer's reading of the result
 *  road; on every other road [resultText] is null and
 *  [resultHash] is the seller's whole sight of it. */
data class ComputeJob(
    val id: String,
    val buyer: String,
    val seller: String,
    val computeClass: String,
    val privacy: String,
    val inputHash: String,
    val inputBytes: Long,
    val inputSecondsDeclared: Double,
    val price: String,
    val model: String,
    val state: String,
    val metering: ComputeMetering?,
    val resultHash: String?,
    val resultText: String?,
    val settlement: ComputeSettlement?,
    val dispute: ComputeDispute?,
    val failReason: String?,
    val createdAt: Long,
    val closedAt: Long?,
    val words: String,
) {
    fun iBuy(me: String): Boolean = buyer == me
    fun iSell(me: String): Boolean = seller == me
}

/** One piece of sound the member can send: a Talk voice
 *  note held on this phone, or a sound file on the
 *  member's Files shelf. The bytes ride with the choice —
 *  a voice note is small, and the send act needs the
 *  whole tape to hash it. [seconds] is the sound's own
 *  length where the phone could read it, else 0 — the
 *  seller's runner measures its own for the meter. */
data class ComputeAudio(
    val name: String,
    val source: String,
    val bytes: ByteArray,
    val seconds: Double,
) {
    override fun equals(other: Any?): Boolean =
        other is ComputeAudio && other.name == name && other.source == source &&
            other.bytes.contentEquals(bytes) && other.seconds == seconds

    override fun hashCode(): Int =
        31 * (31 * name.hashCode() + source.hashCode()) + bytes.contentHashCode()
}

/** Plain words for the compute faces. The Core's own
 *  sentences are pinned verbatim; the rest follow the
 *  presentation law: one plain sentence, short words. */
object ComputeWords {

    /** THE PRIVACY TRUTH (§1.4), the Core's own words,
     *  verbatim. It rides every compute answer's `words`
     *  field and stands whole over the send act. */
    const val PRIVACY_WORDS =
        "Compute sees its inputs. The seller's machine reads your audio to write the words — " +
            "there is no sealed compute. Only send a job you are willing for that machine to hear."

    /** The Core's refusal for a sealed job (§1.4),
     *  verbatim. This face never offers sealed — the words
     *  stand here so the limit is named, not hidden. */
    const val SEALED_WORDS =
        "This market cannot run a sealed job. Compute sees its inputs — the seller's machine " +
            "must read the audio to write the words. A sealed job belongs on your own machine."

    /** The Core's family sentence for compute, verbatim. */
    const val FAMILY_SENTENCE =
        "A family member cannot use the Fair. The family version has no compute market."

    /** The compute section's home sentence. */
    const val HOME_SENTENCE =
        "Members sell time on their own computers here. " +
            "A seller's computer hears your sound and writes the words."

    /** The board's own sentence. */
    const val BOARD_SENTENCE =
        "These members offer their own computers. The card is what the computer itself reports."

    /** At the confirm act: the record-not-money sentence,
     *  the same words the storage face keeps (§1.6). */
    const val SETTLE_SENTENCE = FairWords.SETTLE_SENTENCE

    /** The seller face's honesty: the phone does not run
     *  jobs. The seller's own computer — its node's
     *  runner — does the work; this face shows the state. */
    const val RUNNER_SENTENCE =
        "Your phone does not run jobs. The seller's own computer runs each job. " +
            "This face shows where each job stands."

    /** At the dispute act: what the Table is handed. */
    const val DISPUTE_EVIDENCE_SENTENCE =
        "The words themselves are not sent to the Table. " +
            "The hashes and the meter are the proof."

    /** A job's state in plain words. A failed job says
     *  its reason whole. */
    fun stateWords(job: ComputeJob): String = when (job.state) {
        "proposed" -> "Waiting. The seller has not answered yet."
        "accepted" -> "Accepted. The seller's computer will run it."
        "running" -> "Running. The seller's computer is writing the words."
        "done" -> "Done. The words are written."
        "confirmed" -> "Confirmed. The payment is recorded."
        "disputed" -> "Disputed. The Table has the hashes and the meter."
        "declined" -> "Declined. The seller said no."
        "failed" ->
            if (job.failReason.isNullOrBlank()) "Failed."
            else "Failed. ${job.failReason}"
        else -> job.state
    }

    /** The window in plain hours, in the Core's shape:
     *  equal hours sell all day. */
    fun windowWords(startHour: Long, endHour: Long): String =
        if (startHour == endHour) "This node sells all day."
        else "This node sells from ${padHour(startHour)}:00 to ${padHour(endHour)}:00, " +
            "on the clock its Core keeps."

    fun padHour(hour: Long): String = String.format(Locale.US, "%02d", hour)

    /** A seller's witnessed record, as counts. */
    fun recordWords(record: ComputeRecord): String =
        "Jobs done: ${record.jobsDone}. Confirmed: ${record.jobsConfirmed}. " +
            "Disputed: ${record.jobsDisputed}."

    /** The meter in plain numbers: the sound's seconds,
     *  the wall seconds, and the model that listened. */
    fun meterWords(metering: ComputeMetering): String =
        "Sound: ${secondsWords(metering.inputSeconds)} · " +
            "work time: ${secondsWords(metering.secondsWall)} · " +
            "the model that listened: ${metering.model}"

    /** Seconds in plain words: whole numbers stand whole. */
    fun secondsWords(seconds: Double): String =
        if (seconds == seconds.toLong().toDouble()) "${seconds.toLong()} seconds"
        else String.format(Locale.US, "%.1f seconds", seconds)
}

object ComputeWire {

    /** One input chunk's size on the crossing: the tape
     *  crosses in order, one raw chunk per call. */
    const val CHUNK_BYTES = 256 * 1024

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

    private fun num(json: JSONObject, vararg names: String): Double {
        for (name in names) {
            if (!json.isNull(name)) {
                val raw = json.opt(name) ?: continue
                when (raw) {
                    is Number -> return raw.toDouble()
                    is String -> raw.toDoubleOrNull()?.let { return it }
                }
            }
        }
        return 0.0
    }

    private fun long(json: JSONObject, vararg names: String): Long {
        for (name in names) {
            if (!json.isNull(name)) {
                val raw = json.opt(name) ?: continue
                when (raw) {
                    is Number -> return raw.toLong()
                    is String -> raw.toLongOrNull()?.let { return it }
                }
            }
        }
        return 0L
    }

    private fun at(json: JSONObject, vararg names: String): Long {
        val value = long(json, *names)
        return if (value > 10_000_000_000L) value / 1000 else value
    }

    fun parseHardware(json: JSONObject?): ComputeHardware = ComputeHardware(
        cpu = json?.let { str(it, "cpu") } ?: "",
        cores = json?.let { long(it, "cores") } ?: 0L,
        gpu = json?.let { str(it, "gpu") } ?: "",
    )

    fun parseRecord(json: JSONObject?): ComputeRecord = ComputeRecord(
        jobsDone = json?.let { long(it, "jobs_done", "jobsDone") } ?: 0L,
        jobsConfirmed = json?.let { long(it, "jobs_confirmed", "jobsConfirmed") } ?: 0L,
        jobsDisputed = json?.let { long(it, "jobs_disputed", "jobsDisputed") } ?: 0L,
    )

    /** One offer as the board answers it. The price is
     *  read as the string the seller wrote. The window's
     *  own words ride from the Core when they stand. */
    fun parseComputeOffer(json: JSONObject): ComputeOffer {
        val window = json.optJSONObject("window")
        val start = window?.let { long(it, "start_hour", "startHour") }
            ?: long(json, "window_start_hour")
        val end = window?.let { long(it, "end_hour", "endHour") }
            ?: long(json, "window_end_hour")
        return ComputeOffer(
            member = str(json, "member"),
            computeClass = str(json, "class").ifBlank { "transcribe" },
            hardware = parseHardware(json.optJSONObject("hardware")),
            price = if (json.isNull("price")) "" else json.opt("price")?.toString() ?: "",
            windowStartHour = start,
            windowEndHour = end,
            windowWords = window?.let { str(it, "words") }?.ifBlank { null }
                ?: ComputeWords.windowWords(start, end),
            maxQueue = long(json, "max_queue", "maxQueue"),
            model = str(json, "model"),
            state = str(json, "state").ifBlank { "open" },
            createdAt = at(json, "created_at", "createdAt"),
            record = parseRecord(json.optJSONObject("record")),
            words = str(json, "words"),
        )
    }

    private fun offersIn(array: JSONArray?): List<ComputeOffer> {
        if (array == null) return emptyList()
        return (0 until array.length()).mapNotNull { index ->
            array.optJSONObject(index)?.let { parseComputeOffer(it) }
        }
    }

    /** The board answer: {offers: [...]}. */
    fun parseComputeBoard(root: JSONObject): List<ComputeOffer> =
        offersIn(root.optJSONArray("offers"))

    fun parseMetering(json: JSONObject?): ComputeMetering? {
        if (json == null) return null
        return ComputeMetering(
            secondsWall = num(json, "seconds_wall", "secondsWall"),
            secondsCpu = num(json, "seconds_cpu", "secondsCpu"),
            cpuShare = num(json, "cpu_share", "cpuShare"),
            inputSeconds = num(json, "input_seconds", "inputSeconds"),
            model = str(json, "model"),
        )
    }

    /** One job as the roads answer it. The result text
     *  stands only where the Core put it — the buyer's
     *  result reading; everywhere else it is null. */
    fun parseComputeJob(json: JSONObject): ComputeJob {
        val result = json.optJSONObject("result")
        val settlement = json.optJSONObject("settlement")
        val dispute = json.optJSONObject("dispute")
        return ComputeJob(
            id = str(json, "id"),
            buyer = str(json, "buyer"),
            seller = str(json, "seller"),
            computeClass = str(json, "class").ifBlank { "transcribe" },
            privacy = str(json, "privacy").ifBlank { "open" },
            inputHash = str(json, "input_hash", "inputHash"),
            inputBytes = long(json, "input_bytes", "inputBytes"),
            inputSecondsDeclared = num(json, "input_seconds_declared", "inputSecondsDeclared"),
            price = if (json.isNull("price")) "" else json.opt("price")?.toString() ?: "",
            model = str(json, "model"),
            state = str(json, "state").ifBlank { "proposed" },
            metering = parseMetering(json.optJSONObject("metering")),
            resultHash = result?.let { optStr(it, "hash") },
            resultText = result?.let {
                if (it.isNull("text")) null else it.optString("text").ifBlank { null }
            },
            settlement = settlement?.let {
                ComputeSettlement(
                    amount = if (it.isNull("amount")) "" else it.opt("amount")?.toString() ?: "",
                    paymentHash = str(it, "payment_hash", "paymentHash"),
                    at = at(it, "at"),
                )
            },
            dispute = dispute?.let {
                ComputeDispute(
                    by = str(it, "by"),
                    reason = str(it, "reason"),
                    tableCaseId = long(it, "table_case_id", "tableCaseId").takeIf { case -> case > 0L },
                    at = at(it, "at"),
                )
            },
            failReason = optStr(json, "fail_reason", "failReason"),
            createdAt = at(json, "created_at", "createdAt"),
            closedAt = at(json, "closed_at", "closedAt").takeIf { it > 0L },
            words = str(json, "words"),
        )
    }

    private fun jobsIn(array: JSONArray?): List<ComputeJob> {
        if (array == null) return emptyList()
        return (0 until array.length()).mapNotNull { index ->
            array.optJSONObject(index)?.let { parseComputeJob(it) }
        }
    }

    /** The mine answer: {jobs: [...]} — both sides, no
     *  result text ever. */
    fun parseJobsMine(root: JSONObject): List<ComputeJob> =
        jobsIn(root.optJSONArray("jobs"))

    /** The offer body, exactly as the Core takes it
     *  (ComputeOfferRequest): the class, the price as
     *  written, the window as plain hour fields. The
     *  hardware card is NOT in this body — the Core
     *  detects it; no client types it. */
    fun buildComputeOfferBody(
        price: String,
        windowStartHour: Long,
        windowEndHour: Long,
    ): JSONObject = JSONObject()
        .put("class", "transcribe")
        .put("price", price)
        .put("window_start_hour", windowStartHour)
        .put("window_end_hour", windowEndHour)
        .put("max_queue", 3)
        .put("state", "open")

    /** The propose body: the seller, the privacy — always
     *  "open" from this face; a sealed job is refused by
     *  the Core and never offered here — the tape's hash,
     *  its size, and its length in seconds. */
    fun buildProposeJobBody(
        seller: String,
        inputHash: String,
        inputBytes: Long,
        inputSeconds: Double,
    ): JSONObject = JSONObject()
        .put("seller", seller)
        .put("privacy", "open")
        .put("input_hash", inputHash)
        .put("input_bytes", inputBytes)
        .put("input_seconds", inputSeconds)

    /** The confirm body: the amount as written and the
     *  payment hash — the receipt. The record of a
     *  payment, never the payment itself. */
    fun buildConfirmBody(amount: String, paymentHash: String): JSONObject =
        JSONObject()
            .put("amount", amount)
            .put("payment_hash", paymentHash)

    /** The dispute body: my plain reason. The evidence is
     *  built by the Core from the job record — hashes and
     *  meter, never content — so no words of the job ride
     *  this body. */
    fun buildDisputeBody(reason: String): JSONObject =
        JSONObject().put("reason", reason)

    /** SHA-256 of the whole tape, as lower-case hex — the
     *  hash the buyer declares at proposal, and the hash
     *  the seller's assembled input must match. */
    fun sha256Hex(bytes: ByteArray): String =
        MessageDigest.getInstance("SHA-256").digest(bytes)
            .joinToString("") { String.format(Locale.US, "%02x", it) }

    /** The tape cut for the crossing: chunks of
     *  [CHUNK_BYTES], in order, whole. An empty tape cuts
     *  to no chunks. */
    fun chunks(bytes: ByteArray, chunkSize: Int = CHUNK_BYTES): List<ByteArray> {
        if (bytes.isEmpty()) return emptyList()
        val plan = mutableListOf<ByteArray>()
        var offset = 0
        while (offset < bytes.size) {
            val end = minOf(offset + chunkSize, bytes.size)
            plan += bytes.copyOfRange(offset, end)
            offset = end
        }
        return plan
    }
}
