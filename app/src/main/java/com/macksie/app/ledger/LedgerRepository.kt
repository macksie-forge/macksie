package com.macksie.app.ledger

import com.macksie.app.auth.SessionManager
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder

/**
 * The Ledger's roads on the home Core (MEETINGS-AND-WORK.md
 * §4.3, slice W3): my money face, the raising of an invoice,
 * and the two marks — paid, by the one who owes; unpaid
 * again, by the one who raised it. Every road rides the
 * member session like every other room's repository. A
 * refusal arrives in the Core's own plain words and is
 * carried back whole — the screens show the sentence as-is.
 *
 * No money moves on these roads. The paid mark says the
 * money went in the world; the app moves none, and the
 * screens say so.
 *
 * One honest limit, carried in the open: an outside member
 * who owes a HOUSE has no list of those invoices on their
 * own face — the personal face holds own-name invoices
 * only, by the Core's reading. In this version the invoice
 * reaches its payer by its id; the house's own people see
 * it on the house's Ledger face.
 *
 * Family accounts are refused on every road by the Core
 * with one plain sentence ([LedgerWords.FAMILY_SENTENCE]);
 * the app hides the Ledger's door wherever /me names the
 * family standing, and shows the sentence whole where it
 * does not.
 */
class LedgerRepository(
    private val sessionManager: SessionManager,
    private val baseUrl: String,
) {
    /** My money face: my own name's piles and lists, and
     *  my shop standing beside them. With [house], one
     *  house's face — its owner and hands only; everyone
     *  else is answered as if the house were not there. */
    suspend fun face(house: String? = null): LedgerFace {
        val path = if (house.isNullOrBlank()) {
            "/api/v1/ledger"
        } else {
            "/api/v1/ledger?house=${enc(house)}"
        }
        return LedgerWire.parseFace(request("GET", path, null))
    }

    /** Raise an invoice: [payer] owes for [memo], in the
     *  amount of my own free words. It may stand under a
     *  house I hold or am a hand in, and it may name the
     *  work post it came from. */
    suspend fun createInvoice(
        payer: String,
        memo: String,
        amount: String,
        house: String? = null,
        postId: String? = null,
    ): Invoice = LedgerWire.parseInvoiceAnswer(
        request(
            "POST", "/api/v1/ledger/invoices",
            LedgerWire.buildCreateBody(payer, memo, amount, house, postId),
        ),
    )

    /** Mark an invoice paid. The payer's act alone: it
     *  says the money went. A receipt note may ride the
     *  mark, kept as plain words. */
    suspend fun markPaid(id: String, receiptRef: String): Invoice =
        LedgerWire.parseInvoiceAnswer(
            request(
                "POST", "/api/v1/ledger/invoices/${enc(id)}/paid",
                LedgerWire.buildPaidBody(receiptRef),
            ),
        )

    /** Mark an invoice unpaid again. The issuer's act
     *  alone; the last paid time stays in the record, so
     *  the disagreement stands in the open. */
    suspend fun markUnpaid(id: String): Invoice =
        LedgerWire.parseInvoiceAnswer(
            request("POST", "/api/v1/ledger/invoices/${enc(id)}/unpaid", JSONObject()),
        )

    /** My family standing, as /accounts/me speaks it — true
     *  or false when the shape names it, null when it does
     *  not (the Ledger's door then stands, and the Core's
     *  own family sentence governs every road). */
    suspend fun meIsFamily(): Boolean? {
        val json = request("GET", "/api/v1/accounts/me", null)
        return when {
            !json.isNull("is_family") -> json.optBoolean("is_family")
            !json.isNull("family") -> json.optBoolean("family")
            else -> null
        }
    }

    private fun enc(value: String): String = URLEncoder.encode(value, "UTF-8")

    private suspend fun request(method: String, path: String, body: JSONObject?): JSONObject {
        val text = requestText(method, path, body)
        val trimmed = text.trim()
        return when {
            trimmed.isBlank() -> JSONObject()
            trimmed.startsWith("[") -> JSONObject().put("invoices", org.json.JSONArray(trimmed))
            else -> JSONObject(trimmed)
        }
    }

    private suspend fun requestText(method: String, path: String, payload: JSONObject?): String =
        withContext(Dispatchers.IO) {
            val session = sessionManager.current()
                ?: throw IOException("No session.")
            val connection =
                (URL(baseUrl.trimEnd('/') + path).openConnection() as HttpURLConnection).apply {
                    requestMethod = method
                    connectTimeout = 10_000
                    readTimeout = 15_000
                    setRequestProperty("Authorization", "Bearer ${session.tokens.accessToken}")
                    if (payload != null) {
                        doOutput = true
                        setRequestProperty("Content-Type", "application/json")
                    }
                }
            try {
                if (payload != null) {
                    connection.outputStream.use {
                        it.write(payload.toString().toByteArray(Charsets.UTF_8))
                    }
                }
                val status = connection.responseCode
                val text = (if (status in 200..299) connection.inputStream else connection.errorStream)
                    ?.readBytes()?.toString(Charsets.UTF_8) ?: ""
                if (status !in 200..299) {
                    // The Core's refusal is a plain sentence — in
                    // an `error` field when the answer is JSON, or
                    // the whole body when it is not. Either way it
                    // is carried back whole and shown as-is.
                    val sentence = runCatching { JSONObject(text.trim()) }
                        .getOrNull()?.optString("error")?.ifBlank { null }
                        ?: text.trim().ifBlank { "The server said no." }
                    throw IOException(sentence)
                }
                text.ifBlank { "{}" }
            } finally {
                connection.disconnect()
            }
        }
}
