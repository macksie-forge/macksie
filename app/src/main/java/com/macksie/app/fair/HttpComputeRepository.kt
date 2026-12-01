package com.macksie.app.fair

import com.macksie.app.auth.SessionManager
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder

/** The Fair's compute roads over the member session (the
 *  Fair storage pattern): the token is the credential,
 *  and a refusal's plain sentence is carried back whole.
 *  The input crossing is the one raw-body road: one chunk
 *  of the tape per call, in order. */
class HttpComputeRepository(
    private val sessionManager: SessionManager,
    private val baseUrl: String,
) : ComputeRepository {

    override suspend fun computeBoard(): List<ComputeOffer> =
        ComputeWire.parseComputeBoard(
            request("GET", "/api/v1/market/compute/offers", null),
        )

    override suspend fun publishComputeOffer(
        price: String,
        windowStartHour: Long,
        windowEndHour: Long,
    ): ComputeOffer = ComputeWire.parseComputeOffer(
        request(
            "POST", "/api/v1/market/compute/offers",
            ComputeWire.buildComputeOfferBody(price, windowStartHour, windowEndHour),
        ),
    )

    override suspend fun removeMyComputeOffer() {
        request("DELETE", "/api/v1/market/compute/offers/mine", null)
    }

    override suspend fun proposeJob(
        seller: String,
        inputHash: String,
        inputBytes: Long,
        inputSeconds: Double,
    ): ComputeJob = ComputeWire.parseComputeJob(
        request(
            "POST", "/api/v1/market/compute/jobs",
            ComputeWire.buildProposeJobBody(seller, inputHash, inputBytes, inputSeconds),
        ),
    )

    override suspend fun uploadJobInput(jobId: String, bytes: ByteArray): Int {
        val plan = ComputeWire.chunks(bytes)
        for (chunk in plan) {
            requestRaw("/api/v1/market/compute/jobs/${enc(jobId)}/inputs", chunk)
        }
        return plan.size
    }

    override suspend fun jobsMine(): List<ComputeJob> =
        ComputeWire.parseJobsMine(
            request("GET", "/api/v1/market/compute/jobs/mine", null),
        )

    override suspend fun jobResult(jobId: String): ComputeJob =
        ComputeWire.parseComputeJob(
            request("GET", "/api/v1/market/compute/jobs/${enc(jobId)}/result", null),
        )

    override suspend fun acceptJob(jobId: String): ComputeJob =
        ComputeWire.parseComputeJob(
            request("POST", "/api/v1/market/compute/jobs/${enc(jobId)}/accept", JSONObject()),
        )

    override suspend fun declineJob(jobId: String): ComputeJob =
        ComputeWire.parseComputeJob(
            request("POST", "/api/v1/market/compute/jobs/${enc(jobId)}/decline", JSONObject()),
        )

    override suspend fun confirmJob(
        jobId: String,
        amount: String,
        paymentHash: String,
    ): ComputeJob = ComputeWire.parseComputeJob(
        request(
            "POST", "/api/v1/market/compute/jobs/${enc(jobId)}/confirm",
            ComputeWire.buildConfirmBody(amount, paymentHash),
        ),
    )

    override suspend fun disputeJob(jobId: String, reason: String): ComputeJob =
        ComputeWire.parseComputeJob(
            request(
                "POST", "/api/v1/market/compute/jobs/${enc(jobId)}/dispute",
                ComputeWire.buildDisputeBody(reason),
            ),
        )

    private fun enc(value: String): String = URLEncoder.encode(value, "UTF-8")

    private suspend fun requestRaw(path: String, body: ByteArray): JSONObject =
        withContext(Dispatchers.IO) {
            val session = sessionManager.current()
                ?: throw IOException("No session.")
            val connection =
                (URL(baseUrl.trimEnd('/') + path).openConnection() as HttpURLConnection).apply {
                    requestMethod = "POST"
                    connectTimeout = 10_000
                    readTimeout = 30_000
                    setRequestProperty("Authorization", "Bearer ${session.tokens.accessToken}")
                    setRequestProperty("Content-Type", "application/octet-stream")
                    doOutput = true
                }
            try {
                connection.outputStream.use { it.write(body) }
                readAnswer(connection)
            } finally {
                connection.disconnect()
            }
        }

    private suspend fun request(method: String, path: String, body: JSONObject?): JSONObject =
        withContext(Dispatchers.IO) {
            val session = sessionManager.current()
                ?: throw IOException("No session.")
            val connection =
                (URL(baseUrl.trimEnd('/') + path).openConnection() as HttpURLConnection).apply {
                    requestMethod = method
                    connectTimeout = 10_000
                    readTimeout = 15_000
                    setRequestProperty("Authorization", "Bearer ${session.tokens.accessToken}")
                    if (body != null) {
                        doOutput = true
                        setRequestProperty("Content-Type", "application/json")
                    }
                }
            try {
                if (body != null) {
                    connection.outputStream.use {
                        it.write(body.toString().toByteArray(Charsets.UTF_8))
                    }
                }
                readAnswer(connection)
            } finally {
                connection.disconnect()
            }
        }

    private fun readAnswer(connection: HttpURLConnection): JSONObject {
        val status = connection.responseCode
        val text = (if (status in 200..299) connection.inputStream else connection.errorStream)
            ?.readBytes()?.toString(Charsets.UTF_8) ?: ""
        if (status !in 200..299) {
            val sentence = runCatching { JSONObject(text.trim()) }
                .getOrNull()?.optString("error")?.ifBlank { null }
                ?: text.trim().ifBlank { "The server said no." }
            throw IOException(sentence)
        }
        val trimmed = text.trim()
        return if (trimmed.isBlank()) JSONObject() else JSONObject(trimmed)
    }
}
