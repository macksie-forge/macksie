package com.macksie.app.fair

/**
 * The Fair's compute roads on the home Core (COMPUTE-AND-
 * STORAGE-MARKET.md §1 + §4, slice C1): the board of
 * sellers, my offer, the founding flow (propose a job,
 * send its sound in chunks), my jobs on both sides, the
 * result reading, and the acts that fit each standing —
 * accept, decline, confirm, dispute. Every road rides
 * the member session and acts only as that member. A
 * refusal arrives in the Core's own plain words and is
 * carried back whole.
 *
 * THE PRIVACY TRUTH (§1.4) rides every answer in the
 * Core's `words` field: compute sees its inputs. This
 * face never proposes a sealed job — the propose body
 * says "open", always.
 *
 * NO MONEY MOVES on the confirm road: it records the
 * settlement fact — amount as written, payment hash (the
 * receipt) — and claims nothing moved.
 *
 * The phone does not run jobs. Running and delivering
 * are the seller node's runner's work, through the
 * seller's own session on that node; this interface
 * holds no road for them, on purpose.
 */
interface ComputeRepository {
    /** The board: every standing compute offer,
     *  chronological, with detected cards and witnessed
     *  counts attached. */
    suspend fun computeBoard(): List<ComputeOffer>

    /** Publish (or replace) my node's standing compute
     *  offer. The price is my own words; the window is
     *  plain hours. The hardware card is the Core's own
     *  reading of this node — it is never sent. */
    suspend fun publishComputeOffer(
        price: String,
        windowStartHour: Long,
        windowEndHour: Long,
    ): ComputeOffer

    /** Take my node's standing compute offer down. */
    suspend fun removeMyComputeOffer()

    /** Propose a job to a seller on the board: the tape's
     *  hash, its size, and its length in seconds. The
     *  price and the model are the offer's, set by the
     *  Core. Privacy is "open" — always, from this face. */
    suspend fun proposeJob(
        seller: String,
        inputHash: String,
        inputBytes: Long,
        inputSeconds: Double,
    ): ComputeJob

    /** Send a proposed job's sound: the whole tape, cut
     *  into chunks in order, one raw chunk per call.
     *  Returns how many chunks stand on the seller's
     *  node. The buyer only, while the job waits or
     *  stands accepted. */
    suspend fun uploadJobInput(jobId: String, bytes: ByteArray): Int

    /** My jobs, both sides. The result text never rides
     *  this list — the result road is the buyer's reading. */
    suspend fun jobsMine(): List<ComputeJob>

    /** Read one job's result. The buyer reads the words;
     *  the seller reads the state, the hash, and the
     *  meter — not a second copy of the buyer's text. */
    suspend fun jobResult(jobId: String): ComputeJob

    /** The seller accepts a proposed job. */
    suspend fun acceptJob(jobId: String): ComputeJob

    /** The seller declines a proposed job. */
    suspend fun declineJob(jobId: String): ComputeJob

    /** The buyer confirms a done job and records the
     *  settlement: the amount as written and the payment
     *  hash, the receipt. No money moves. */
    suspend fun confirmJob(
        jobId: String,
        amount: String,
        paymentHash: String,
    ): ComputeJob

    /** Open a dispute in plain words. The evidence is
     *  the job's hashes and meter, built by the Core —
     *  the words themselves are not sent to the Table. */
    suspend fun disputeJob(jobId: String, reason: String): ComputeJob
}
