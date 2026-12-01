package com.macksie.app.fair

import com.macksie.app.familymode.FamilyMode
import kotlinx.coroutines.runBlocking
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * THE FAIR — COMPUTE wire (COMPUTE-AND-STORAGE-MARKET.md
 * §1 + §4, slice C1): the offers, the jobs, the result
 * and the meter exactly as the Core speaks them
 * (core/src/market.rs, compute_offer_json /
 * compute_job_json); the request bodies in the Core's
 * own wire names; and the honesty pins — the §1.4
 * privacy truth verbatim on the send face's model, the
 * price exactly as written, the tape hashed whole and
 * crossed in chunks in order, a confirmation that is a
 * record and not a payment, a dispute whose body holds
 * no words of the job, and the family version's space
 * 21 still ABSENT.
 */
class ComputeWireTest {

    private fun computeOfferJson(
        member: String = "ada",
        price: String = "$2 a tape",
    ): JSONObject = JSONObject(
        """
        {"member":"$member","class":"transcribe",
         "hardware":{"cpu":"Intel Core i7-8700","cores":12,"gpu":"AMD Ellesmere RX 580"},
         "price":${JSONObject.quote(price)},
         "window":{"start_hour":9,"end_hour":17,
           "words":"This node sells from 09:00 to 17:00, on the clock its Core keeps."},
         "max_queue":3,"model":"whisper.cpp base.en (ggml-base.en)","state":"open",
         "created_at":1796000000,
         "record":{"jobs_done":4,"jobs_confirmed":3,"jobs_disputed":1},
         "words":${JSONObject.quote(ComputeWords.PRIVACY_WORDS)}}
        """.trimIndent(),
    )

    private fun computeJobJson(
        state: String = "done",
        withText: Boolean = true,
    ): JSONObject = JSONObject(
        """
        {"id":"job-1","buyer":"bob","seller":"ada","class":"transcribe",
         "privacy":"open","input_ref":"job-inputs/job-1/",
         "input_hash":"aa11","input_bytes":102744,"input_seconds_declared":6.4,
         "price":"${'$'}2 a tape","model":"whisper.cpp base.en (ggml-base.en)",
         "state":"$state",
         "metering":{"seconds_wall":2.67,"seconds_cpu":4.93,"cpu_share":1.85,
           "input_seconds":6.42,"model":"whisper.cpp base.en (ggml-base.en)"},
         "result":{"hash":"bb22","text":${if (withText) JSONObject.quote("Hello, Maxie. This is the test.") else "null"}},
         "settlement":null,"dispute":null,"fail_reason":null,
         "created_at":1796000100,"closed_at":null,
         "words":${JSONObject.quote(ComputeWords.PRIVACY_WORDS)}}
        """.trimIndent(),
    )

    @Test fun boardCarriesDetectedCardModelAndWitnessedCounts() {
        val board = ComputeWire.parseComputeBoard(
            JSONObject().put(
                "offers",
                org.json.JSONArray(listOf(computeOfferJson(), computeOfferJson(member = "cy"))),
            ),
        )
        assertEquals(2, board.size)
        val offer = board[0]
        assertEquals("ada", offer.member)
        assertEquals("transcribe", offer.computeClass)
        // The card is the machine's own report.
        assertEquals("Intel Core i7-8700", offer.hardware.cpu)
        assertEquals(12L, offer.hardware.cores)
        assertEquals("AMD Ellesmere RX 580", offer.hardware.gpu)
        assertEquals("whisper.cpp base.en (ggml-base.en)", offer.model)
        // The price rides exactly as written.
        assertEquals("$2 a tape", offer.price)
        // The window in plain hours, with the Core's words.
        assertEquals(9L, offer.windowStartHour)
        assertEquals(17L, offer.windowEndHour)
        assertEquals(
            "This node sells from 09:00 to 17:00, on the clock its Core keeps.",
            offer.windowWords,
        )
        assertEquals(
            "Jobs done: 4. Confirmed: 3. Disputed: 1.",
            ComputeWords.recordWords(offer.record),
        )
    }

    @Test fun windowWordsSellAllDayWhenHoursAreEqual() {
        assertEquals("This node sells all day.", ComputeWords.windowWords(0, 0))
        assertEquals("This node sells all day.", ComputeWords.windowWords(7, 7))
        assertEquals(
            "This node sells from 22:00 to 06:00, on the clock its Core keeps.",
            ComputeWords.windowWords(22, 6),
        )
    }

    @Test fun privacyTruthIsPinnedVerbatimOnTheSendFace() {
        // The §1.4 words, the Core's own, character for
        // character — rendered, never paraphrased.
        assertEquals(
            "Compute sees its inputs. The seller's machine reads your audio to write the words — " +
                "there is no sealed compute. Only send a job you are willing for that machine to hear.",
            ComputeWords.PRIVACY_WORDS,
        )
        // And they ride every answer the Core gives.
        assertEquals(ComputeWords.PRIVACY_WORDS, ComputeWire.parseComputeOffer(computeOfferJson()).words)
        assertEquals(ComputeWords.PRIVACY_WORDS, ComputeWire.parseComputeJob(computeJobJson()).words)
        assertEquals(
            "A family member cannot use the Fair. The family version has no compute market.",
            ComputeWords.FAMILY_SENTENCE,
        )
        assertTrue(ComputeWords.SEALED_WORDS.startsWith("This market cannot run a sealed job."))
    }

    @Test fun offerBodyCarriesNoHardwareWords() {
        val body = ComputeWire.buildComputeOfferBody("a song and $7.25", 9, 17)
        assertEquals("transcribe", body.getString("class"))
        assertEquals("a song and $7.25", body.getString("price"))
        assertEquals(9, body.getInt("window_start_hour"))
        assertEquals(17, body.getInt("window_end_hour"))
        // The card is detected by the Core, never typed.
        assertFalse(body.has("hardware"))
        assertFalse(body.has("cpu"))
        assertFalse(body.has("gpu"))
    }

    @Test fun jobParseCarriesResultAndMetering() {
        val job = ComputeWire.parseComputeJob(computeJobJson())
        assertEquals("job-1", job.id)
        assertEquals("bob", job.buyer)
        assertEquals("ada", job.seller)
        assertEquals("open", job.privacy)
        assertEquals("aa11", job.inputHash)
        assertEquals(102744L, job.inputBytes)
        assertEquals("$2 a tape", job.price)
        val meter = job.metering!!
        assertEquals(2.67, meter.secondsWall, 0.001)
        assertEquals(4.93, meter.secondsCpu, 0.001)
        assertEquals(1.85, meter.cpuShare, 0.001)
        assertEquals(6.42, meter.inputSeconds, 0.001)
        assertEquals("whisper.cpp base.en (ggml-base.en)", meter.model)
        // The meter in plain numbers.
        assertEquals(
            "Sound: 6.4 seconds · work time: 2.7 seconds · " +
                "the model that listened: whisper.cpp base.en (ggml-base.en)",
            ComputeWords.meterWords(meter),
        )
        assertEquals("bb22", job.resultHash)
        assertEquals("Hello, Maxie. This is the test.", job.resultText)
    }

    @Test fun sellerReadingCarriesHashWithoutText() {
        val job = ComputeWire.parseComputeJob(computeJobJson(withText = false))
        assertEquals("bb22", job.resultHash)
        assertNull(job.resultText)
    }

    @Test fun mineListNeverCarriesResultText() {
        val mine = ComputeWire.parseJobsMine(
            JSONObject().put("jobs", org.json.JSONArray(listOf(computeJobJson(withText = false)))),
        )
        assertEquals(1, mine.size)
        assertNull(mine[0].resultText)
        assertEquals("done", mine[0].state)
    }

    @Test fun jobStatesInPlainWords() {
        fun job(state: String, fail: String? = null) = ComputeWire.parseComputeJob(
            computeJobJson(state = state),
        ).copy(failReason = fail)
        assertEquals("Waiting. The seller has not answered yet.", ComputeWords.stateWords(job("proposed")))
        assertEquals("Accepted. The seller's computer will run it.", ComputeWords.stateWords(job("accepted")))
        assertEquals("Running. The seller's computer is writing the words.", ComputeWords.stateWords(job("running")))
        assertEquals("Done. The words are written.", ComputeWords.stateWords(job("done")))
        assertEquals("Confirmed. The payment is recorded.", ComputeWords.stateWords(job("confirmed")))
        assertEquals("Disputed. The Table has the hashes and the meter.", ComputeWords.stateWords(job("disputed")))
        assertEquals("Declined. The seller said no.", ComputeWords.stateWords(job("declined")))
        // A failed job says its reason whole.
        assertEquals(
            "Failed. The tape would not play.",
            ComputeWords.stateWords(job("failed", fail = "The tape would not play.")),
        )
    }

    @Test fun proposeBodyIsOpenNeverSealed() {
        val body = ComputeWire.buildProposeJobBody("ada", "aa11", 102744, 6.4)
        assertEquals("ada", body.getString("seller"))
        assertEquals("open", body.getString("privacy"))
        assertEquals("aa11", body.getString("input_hash"))
        assertEquals(102744, body.getInt("input_bytes"))
        assertEquals(6.4, body.getDouble("input_seconds"), 0.001)
        assertFalse(body.toString().contains("sealed"))
    }

    @Test fun hashOfTheWholeAndChunksInOrder() {
        val tape = ByteArray(ComputeWire.CHUNK_BYTES * 2 + 17) { index -> (index % 251).toByte() }
        // The hash is of the whole tape.
        assertEquals(
            java.security.MessageDigest.getInstance("SHA-256").digest(tape)
                .joinToString("") { "%02x".format(it) },
            ComputeWire.sha256Hex(tape),
        )
        // The chunks, in order, rebuild the whole.
        val plan = ComputeWire.chunks(tape)
        assertEquals(3, plan.size)
        assertEquals(ComputeWire.CHUNK_BYTES, plan[0].size)
        assertEquals(ComputeWire.CHUNK_BYTES, plan[1].size)
        assertEquals(17, plan[2].size)
        val rebuilt = plan.fold(ByteArray(0)) { acc, chunk -> acc + chunk }
        assertTrue(tape.contentEquals(rebuilt))
        assertEquals(ComputeWire.sha256Hex(tape), ComputeWire.sha256Hex(rebuilt))
        assertTrue(ComputeWire.chunks(ByteArray(0)).isEmpty())
    }

    @Test fun confirmBodyIsTheRecordShapeOnly() {
        val body = ComputeWire.buildConfirmBody("$2 as agreed", "receipt-hash-1")
        assertEquals("$2 as agreed", body.getString("amount"))
        assertEquals("receipt-hash-1", body.getString("payment_hash"))
        assertEquals(2, body.length())
        // The record-not-money sentence stands at the act.
        assertEquals(
            "The kingdom keeps the record. The money itself travels outside.",
            ComputeWords.SETTLE_SENTENCE,
        )
    }

    @Test fun disputeBodyHoldsTheReasonAndNoContent() {
        val body = ComputeWire.buildDisputeBody("Half the words are wrong.")
        assertEquals("Half the words are wrong.", body.getString("reason"))
        assertEquals(1, body.length())
        assertFalse(body.has("text"))
        assertFalse(body.has("result"))
        // The face says what the Table is handed instead.
        assertEquals(
            "The words themselves are not sent to the Table. The hashes and the meter are the proof.",
            ComputeWords.DISPUTE_EVIDENCE_SENTENCE,
        )
    }

    @Test fun settlementAndDisputeParseFromTheJob() {
        val json = computeJobJson(state = "disputed")
        json.put(
            "settlement",
            JSONObject("""{"amount":"$2 as agreed","payment_hash":"receipt-1","at":1796000200}"""),
        )
        json.put(
            "dispute",
            JSONObject("""{"by":"bob","reason":"Half the words are wrong.","table_case_id":7,"at":1796000300}"""),
        )
        val job = ComputeWire.parseComputeJob(json)
        assertEquals("$2 as agreed", job.settlement!!.amount)
        assertEquals("receipt-1", job.settlement!!.paymentHash)
        assertEquals("bob", job.dispute!!.by)
        assertEquals("Half the words are wrong.", job.dispute!!.reason)
        assertEquals(7L, job.dispute!!.tableCaseId)
    }

    @Test fun familySpace21StillAbsent() {
        assertEquals(FamilyMode.State.ABSENT, FamilyMode.state(21))
        assertTrue(21 in FamilyMode.ABSENT)
    }

    @Test fun fakeWalksTheWholeJob() = runBlocking {
        val fake = FakeComputeRepository(me = "knight")
        // The board: the seeded seller, detected card and all.
        val board = fake.computeBoard()
        assertEquals(1, board.size)
        assertEquals("dame", board[0].member)
        assertEquals("Intel Core i7-8700", board[0].hardware.cpu)

        // A sealed job is refused in the Core's own sentence.
        val sealed = runCatching {
            fake.proposeWithPrivacy("dame", "sealed", "aa11", 3, 1.0)
        }.exceptionOrNull()
        assertEquals(ComputeWords.SEALED_WORDS, sealed?.message)

        // The founding flow: hash the whole tape, propose,
        // cross it in chunks.
        val tape = "Hello Macksie. This is a test of the compute market."
            .toByteArray(Charsets.UTF_8)
        val hash = ComputeWire.sha256Hex(tape)
        val job = fake.proposeJob("dame", hash, tape.size.toLong(), 6.4)
        assertEquals("proposed", job.state)
        assertEquals("$2 a tape", job.price)
        assertEquals(1, fake.uploadJobInput(job.id, tape))

        // A tape that does not hash true never stands.
        val wrong = runCatching { fake.uploadJobInput(job.id, "another tape".toByteArray()) }
            .exceptionOrNull()
        assertTrue(wrong != null)

        // The seller's side stands in my jobs when I sell:
        // an incoming job, accepted by me.
        val incoming = fake.simulateIncoming()
        assertEquals("knight", incoming.seller)
        assertEquals("accepted", fake.acceptJob(incoming.id).state)
        // The runner's hand delivers; my reading as seller
        // carries the hash, never the words.
        fake.simulateDelivery(
            incoming.id,
            "The words the machine wrote.",
            ComputeMetering(2.0, 3.0, 1.5, 4.0, "whisper.cpp base.en (ggml-base.en)"),
        )
        val sellerReading = fake.jobResult(incoming.id)
        assertEquals("done", sellerReading.state)
        assertNull(sellerReading.resultText)
        assertEquals(
            ComputeWire.sha256Hex("The words the machine wrote.".toByteArray(Charsets.UTF_8)),
            sellerReading.resultHash,
        )
    }

    @Test fun fakeConfirmsAndDisputesADoneJob() = runBlocking {
        val fake = FakeComputeRepository(me = "knight")
        val tape = "a short tape".toByteArray(Charsets.UTF_8)
        val job = fake.proposeJob("dame", ComputeWire.sha256Hex(tape), tape.size.toLong(), 2.0)
        fake.uploadJobInput(job.id, tape)
        // I cannot confirm what is not done.
        assertTrue(
            runCatching { fake.confirmJob(job.id, "$2", "r-1") }.exceptionOrNull() != null,
        )
        // The seller answers, the runner's hand delivers.
        fake.simulateAcceptance(job.id)
        fake.simulateDelivery(
            job.id, "the words, written",
            ComputeMetering(1.5, 2.5, 1.67, 2.0, "whisper.cpp base.en (ggml-base.en)"),
        )
        // The buyer's reading carries the words — the
        // witnessing.
        val read = fake.jobResult(job.id)
        assertEquals("done", read.state)
        assertEquals("the words, written", read.resultText)
        assertEquals(1.5, read.metering!!.secondsWall, 0.001)
        // Confirm: the record stands, amount as written.
        val confirmed = fake.confirmJob(job.id, "$2 as agreed", "receipt-9")
        assertEquals("confirmed", confirmed.state)
        assertEquals("$2 as agreed", confirmed.settlement!!.amount)
        assertEquals("receipt-9", confirmed.settlement!!.paymentHash)
        // Dispute: my plain reason stands; the evidence is
        // the Core's hashes and meter, never the words.
        val disputed = fake.disputeJob(job.id, "Half the words are wrong.")
        assertEquals("disputed", disputed.state)
        assertEquals("knight", disputed.dispute!!.by)
        assertEquals("Half the words are wrong.", disputed.dispute!!.reason)
    }

    @Test fun fakePublishesAndTakesDownMyOffer() = runBlocking {
        val fake = FakeComputeRepository(me = "knight")
        val mine = fake.publishComputeOffer("a song and $7.25", 9, 17)
        assertEquals("knight", mine.member)
        assertEquals("a song and $7.25", mine.price)
        assertEquals(
            "This node sells from 09:00 to 17:00, on the clock its Core keeps.",
            mine.windowWords,
        )
        assertEquals(ComputeWords.PRIVACY_WORDS, mine.words)
        assertEquals(2, fake.computeBoard().size)
        fake.removeMyComputeOffer()
        assertEquals(1, fake.computeBoard().size)
        assertTrue(
            runCatching { fake.removeMyComputeOffer() }.exceptionOrNull() != null,
        )
    }
}
