package com.macksie.app.fair

import kotlinx.coroutines.delay
import java.util.UUID

/**
 * The sandbox compute market: the whole C1 road walked
 * locally, in the Core's own shapes — one offer per
 * member (publishing replaces), the price carried
 * exactly as written, the detected card standing on the
 * seeded seller's offer, a sealed job refused in the
 * Core's own sentence, the tape crossing in chunks and
 * checked against its declared hash whole, the seller's
 * accept and decline, the settlement record, and the
 * dispute whose evidence is hashes and meter only.
 *
 * The fake does NOT transcribe: no runner stands here.
 * [simulateDelivery] is the test hand that stands where
 * the seller node's runner would — it is how the suites
 * walk a job to done, and it is named as a simulation,
 * never as the work.
 */
class FakeComputeRepository(
    private val me: String = "knight",
    private val members: Set<String> = setOf("knight", "dame"),
) : ComputeRepository {

    private val other: String = members.firstOrNull { it != me } ?: "dame"
    private var clock = 1_796_000_000L
    private val offers = mutableListOf<ComputeOffer>()
    private val jobs = mutableListOf<ComputeJob>()
    private val inputs = mutableMapOf<String, MutableList<ByteArray>>()

    init {
        offers += ComputeOffer(
            member = other,
            computeClass = "transcribe",
            hardware = ComputeHardware(
                cpu = "Intel Core i7-8700",
                cores = 12L,
                gpu = "AMD Ellesmere RX 580",
            ),
            price = "$2 a tape",
            windowStartHour = 0L,
            windowEndHour = 0L,
            windowWords = ComputeWords.windowWords(0L, 0L),
            maxQueue = 3L,
            model = "whisper.cpp base.en (ggml-base.en)",
            state = "open",
            createdAt = clock,
            record = ComputeRecord(jobsDone = 4L, jobsConfirmed = 3L, jobsDisputed = 1L),
            words = ComputeWords.PRIVACY_WORDS,
        )
    }

    private fun recordOf(member: String): ComputeRecord {
        val sold = jobs.filter { it.seller == member }
        return ComputeRecord(
            jobsDone = sold.count { it.state in setOf("done", "confirmed", "disputed") }.toLong(),
            jobsConfirmed = sold.count { it.state == "confirmed" }.toLong(),
            jobsDisputed = sold.count { it.state == "disputed" }.toLong(),
        )
    }

    private fun withRecord(offer: ComputeOffer): ComputeOffer =
        if (offer.member == other) {
            val computed = recordOf(offer.member)
            if (computed.jobsDone == 0L) offer else offer.copy(record = computed)
        } else {
            offer.copy(record = recordOf(offer.member))
        }

    override suspend fun computeBoard(): List<ComputeOffer> {
        delay(30)
        return offers.sortedBy { it.createdAt }.map { withRecord(it) }
    }

    override suspend fun publishComputeOffer(
        price: String,
        windowStartHour: Long,
        windowEndHour: Long,
    ): ComputeOffer {
        delay(30)
        val clean = price.trim()
        require(clean.isNotEmpty() && clean.length <= 80) {
            "A price is written plainly, in a few letters."
        }
        require(windowStartHour in 0..23 && windowEndHour in 0..23) {
            "A window hour stands on the clock: 0 to 23."
        }
        val offer = ComputeOffer(
            member = me,
            computeClass = "transcribe",
            hardware = ComputeHardware(
                cpu = "A CPU this Core could not name",
                cores = 4L,
                gpu = "This machine has no graphics card the Core can see. It sells CPU time only.",
            ),
            price = clean,
            windowStartHour = windowStartHour,
            windowEndHour = windowEndHour,
            windowWords = ComputeWords.windowWords(windowStartHour, windowEndHour),
            maxQueue = 3L,
            model = "whisper.cpp base.en (ggml-base.en)",
            state = "open",
            createdAt = ++clock,
            record = recordOf(me),
            words = ComputeWords.PRIVACY_WORDS,
        )
        offers.removeAll { it.member == me }
        offers += offer
        return offer
    }

    override suspend fun removeMyComputeOffer() {
        delay(30)
        val before = offers.size
        offers.removeAll { it.member == me }
        check(offers.size != before) { "No such offer." }
    }

    override suspend fun proposeJob(
        seller: String,
        inputHash: String,
        inputBytes: Long,
        inputSeconds: Double,
    ): ComputeJob = proposeWithPrivacy(seller, "open", inputHash, inputBytes, inputSeconds)

    /** The Core's road with the privacy named — the face
     *  only ever says "open"; this door exists so the
     *  suites can pin the sealed refusal in its sentence. */
    suspend fun proposeWithPrivacy(
        seller: String,
        privacy: String,
        inputHash: String,
        inputBytes: Long,
        inputSeconds: Double,
    ): ComputeJob {
        delay(30)
        if (privacy == "sealed") throw IllegalStateException(ComputeWords.SEALED_WORDS)
        require(privacy == "open" || privacy == "personal") {
            "A job's privacy is open or personal."
        }
        val offer = offers.firstOrNull { it.member == seller }
            ?: throw IllegalStateException("No such offer.")
        val job = ComputeJob(
            id = "job-" + UUID.randomUUID().toString().take(8),
            buyer = me,
            seller = seller,
            computeClass = "transcribe",
            privacy = privacy,
            inputHash = inputHash,
            inputBytes = inputBytes,
            inputSecondsDeclared = inputSeconds,
            price = offer.price,
            model = offer.model,
            state = "proposed",
            metering = null,
            resultHash = null,
            resultText = null,
            settlement = null,
            dispute = null,
            failReason = null,
            createdAt = ++clock,
            closedAt = null,
            words = ComputeWords.PRIVACY_WORDS,
        )
        jobs += job
        return job
    }

    override suspend fun uploadJobInput(jobId: String, bytes: ByteArray): Int {
        delay(30)
        val job = jobs.firstOrNull { it.id == jobId && it.buyer == me }
            ?: throw IllegalStateException("No such job.")
        check(job.state == "proposed" || job.state == "accepted") {
            "That job no longer takes input — it has started, or it has ended."
        }
        val plan = ComputeWire.chunks(bytes)
        val crossed = plan.sumOf { it.size }
        check(crossed.toLong() == job.inputBytes) {
            "The tape that crossed is not the size the job declared."
        }
        check(ComputeWire.sha256Hex(bytes) == job.inputHash) {
            "The tape that crossed does not hash to the job's declared hash."
        }
        inputs[jobId] = plan.toMutableList()
        return plan.size
    }

    override suspend fun jobsMine(): List<ComputeJob> {
        delay(30)
        return jobs
            .filter { it.buyer == me || it.seller == me }
            .map { it.copy(resultText = null) }
    }

    override suspend fun jobResult(jobId: String): ComputeJob {
        delay(30)
        val job = jobs.firstOrNull { it.id == jobId && (it.buyer == me || it.seller == me) }
            ?: throw IllegalStateException("No such job.")
        // The buyer's reading carries the words; the
        // seller reads the hash and the meter only.
        return if (job.buyer == me) job else job.copy(resultText = null)
    }

    override suspend fun acceptJob(jobId: String): ComputeJob {
        delay(30)
        val job = jobs.firstOrNull { it.id == jobId && it.seller == me }
            ?: throw IllegalStateException("No such job.")
        check(job.state == "proposed") { "That job does not wait for an answer." }
        return replace(job.copy(state = "accepted"))
    }

    override suspend fun declineJob(jobId: String): ComputeJob {
        delay(30)
        val job = jobs.firstOrNull { it.id == jobId && it.seller == me }
            ?: throw IllegalStateException("No such job.")
        check(job.state == "proposed") { "That job does not wait for an answer." }
        return replace(job.copy(state = "declined", closedAt = ++clock))
    }

    override suspend fun confirmJob(
        jobId: String,
        amount: String,
        paymentHash: String,
    ): ComputeJob {
        delay(30)
        val job = jobs.firstOrNull { it.id == jobId && it.buyer == me }
            ?: throw IllegalStateException("No such job.")
        check(job.state == "done") { "Only a done job can be confirmed." }
        require(amount.isNotBlank() && paymentHash.isNotBlank()) {
            "A confirmation names the amount and the payment hash."
        }
        return replace(
            job.copy(
                state = "confirmed",
                settlement = ComputeSettlement(amount = amount, paymentHash = paymentHash, at = ++clock),
                closedAt = clock,
            ),
        )
    }

    override suspend fun disputeJob(jobId: String, reason: String): ComputeJob {
        delay(30)
        val job = jobs.firstOrNull { it.id == jobId && (it.buyer == me || it.seller == me) }
            ?: throw IllegalStateException("No such job.")
        check(job.state == "done" || job.state == "confirmed") {
            "Only a done job can be disputed."
        }
        require(reason.isNotBlank()) { "A dispute names what was wrong, in plain words." }
        return replace(
            job.copy(
                state = "disputed",
                dispute = ComputeDispute(by = me, reason = reason, tableCaseId = 7L, at = ++clock),
                closedAt = clock,
            ),
        )
    }

    /** TEST HAND ONLY: stand where the seller's answer
     *  stands — accept a job whose seller is not me, as
     *  the other member's own fake would on their side. */
    suspend fun simulateAcceptance(jobId: String): ComputeJob {
        delay(30)
        val job = jobs.firstOrNull { it.id == jobId }
            ?: throw IllegalStateException("No such job.")
        check(job.state == "proposed") { "That job does not wait for an answer." }
        return replace(job.copy(state = "accepted"))
    }

    /** TEST HAND ONLY: stand where the seller node's
     *  runner stands — mark a job running, then done,
     *  with a transcript and a meter. The Core hashes
     *  the text it receives; so does this hand. */
    suspend fun simulateDelivery(
        jobId: String,
        text: String,
        metering: ComputeMetering,
    ): ComputeJob {
        delay(30)
        val job = jobs.firstOrNull { it.id == jobId }
            ?: throw IllegalStateException("No such job.")
        check(job.state == "accepted") { "Only an accepted job can be run." }
        inputs.remove(jobId)
        return replace(
            job.copy(
                state = "done",
                metering = metering,
                resultHash = ComputeWire.sha256Hex(text.toByteArray(Charsets.UTF_8)),
                resultText = text,
            ),
        )
    }

    /** TEST HAND ONLY: stand a job where the seller
     *  proposed it to me — an incoming job on my side. */
    suspend fun simulateIncoming(sellerOffer: ComputeOffer? = null): ComputeJob {
        delay(30)
        val job = ComputeJob(
            id = "job-" + UUID.randomUUID().toString().take(8),
            buyer = other,
            seller = me,
            computeClass = "transcribe",
            privacy = "open",
            inputHash = ComputeWire.sha256Hex("the other member's tape".toByteArray()),
            inputBytes = 25L,
            inputSecondsDeclared = 4.0,
            price = sellerOffer?.price ?: "$2 a tape",
            model = sellerOffer?.model ?: "whisper.cpp base.en (ggml-base.en)",
            state = "proposed",
            metering = null,
            resultHash = null,
            resultText = null,
            settlement = null,
            dispute = null,
            failReason = null,
            createdAt = ++clock,
            closedAt = null,
            words = ComputeWords.PRIVACY_WORDS,
        )
        jobs += job
        return job
    }

    private fun replace(job: ComputeJob): ComputeJob {
        val index = jobs.indexOfFirst { it.id == job.id }
        if (index >= 0) jobs[index] = job
        return job
    }
}
