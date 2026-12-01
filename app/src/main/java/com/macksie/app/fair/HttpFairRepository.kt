package com.macksie.app.fair

import com.macksie.app.auth.SessionManager
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder

/** The Fair's storage roads over the member session (the
 *  benevolence/planner pattern): the token is the
 *  credential, and a refusal's plain sentence is carried
 *  back whole. */
class HttpFairRepository(
    private val sessionManager: SessionManager,
    private val baseUrl: String,
) : FairRepository {

    override suspend fun board(): List<FairOffer> =
        FairWire.parseBoard(request("GET", "/api/v1/market/storage/offers", null))

    override suspend fun publishOffer(
        gibOffered: Double,
        price: String,
        trickleGibDay: Double,
        minMonths: Long,
    ): FairOffer = FairWire.parseOffer(
        request(
            "POST", "/api/v1/market/storage/offers",
            FairWire.buildOfferBody(gibOffered, price, trickleGibDay, minMonths),
        ),
    )

    override suspend fun removeMyOffer() {
        request("DELETE", "/api/v1/market/storage/offers/mine", null)
    }

    override suspend fun propose(
        holder: String,
        gib: Double,
        months: Long,
        trickleGibDay: Double,
        envelopeId: String?,
        replacesId: String?,
    ): FairContract = FairWire.parseContract(
        request(
            "POST", "/api/v1/market/storage/contracts",
            FairWire.buildProposeBody(holder, gib, months, trickleGibDay, envelopeId, replacesId),
        ),
    )

    override suspend fun accept(contractId: String): FairContract =
        FairWire.parseContract(
            request("POST", "/api/v1/market/storage/contracts/${enc(contractId)}/accept", JSONObject()),
        )

    override suspend fun decline(contractId: String): FairContract =
        FairWire.parseContract(
            request("POST", "/api/v1/market/storage/contracts/${enc(contractId)}/decline", JSONObject()),
        )

    override suspend fun registerEnvelope(
        contractId: String,
        envelopeId: String,
        chunkHashes: List<String>,
    ): FairContract = FairWire.parseContract(
        request(
            "POST", "/api/v1/market/storage/contracts/${enc(contractId)}/envelope",
            FairWire.buildEnvelopeBody(envelopeId, chunkHashes),
        ),
    )

    override suspend fun contractsMine(): List<FairContract> =
        FairWire.parseMine(request("GET", "/api/v1/market/storage/contracts/mine", null))

    override suspend fun settle(
        contractId: String,
        amount: String,
        paymentHash: String,
    ): FairContract = FairWire.parseContract(
        request(
            "POST", "/api/v1/market/storage/contracts/${enc(contractId)}/settle",
            FairWire.buildSettleBody(amount, paymentHash),
        ),
    )

    override suspend fun close(contractId: String): FairContract =
        FairWire.parseContract(
            request("POST", "/api/v1/market/storage/contracts/${enc(contractId)}/close", JSONObject()),
        )

    private fun enc(value: String): String = URLEncoder.encode(value, "UTF-8")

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
                val status = connection.responseCode
                val text = (if (status in 200..299) connection.inputStream else connection.errorStream)
                    ?.readBytes()?.toString(Charsets.UTF_8) ?: ""
                if (status !in 200..299) {
                    // The Core's refusal is a plain sentence —
                    // in an `error` field when the answer is
                    // JSON, or the whole body when it is not.
                    // Either way it is carried back whole.
                    val sentence = runCatching { JSONObject(text.trim()) }
                        .getOrNull()?.optString("error")?.ifBlank { null }
                        ?: text.trim().ifBlank { "The server said no." }
                    throw IOException(sentence)
                }
                val trimmed = text.trim()
                if (trimmed.isBlank()) JSONObject() else JSONObject(trimmed)
            } finally {
                connection.disconnect()
            }
        }
}
