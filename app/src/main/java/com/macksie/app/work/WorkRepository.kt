package com.macksie.app.work

import com.macksie.app.auth.SessionManager
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder

/**
 * The Work Board's roads on the home Core (MEETINGS-AND-WORK.md
 * §4.1, slice W1): the board, the post, the take, the two-key
 * close, the withdraw, and the Work Records. Every road rides
 * the member session like every other room's repository. A
 * refusal arrives in the Core's own plain words and is carried
 * back whole — the screens show the sentence as-is.
 *
 * Family accounts are refused on every road by the Core with
 * one plain sentence ([WorkWords.FAMILY_SENTENCE]); the app
 * hides the board's faces before that wherever /me names the
 * family standing, and shows the sentence whole where it does
 * not.
 */
class WorkRepository(
    private val sessionManager: SessionManager,
    private val baseUrl: String,
) {
    /** The board: open posts for everyone, newest first, and
     *  my own taken/closed/withdrawn posts beside them. [kind]
     *  narrows the board to one kind when spoken. */
    suspend fun board(kind: String? = null): List<WorkPost> {
        val path = if (kind.isNullOrBlank()) {
            "/api/v1/work"
        } else {
            "/api/v1/work?kind=${enc(kind)}"
        }
        val (root, bare) = WorkWire.splitRoot(requestText("GET", path, null))
        return WorkWire.parsePostList(root, bare)
    }

    /** One post whole. A post I may not see answers as if it
     *  were not there — the Core's refusal is shown whole. */
    suspend fun post(id: String): WorkPost =
        WorkWire.parsePostAnswer(request("GET", "/api/v1/work/${enc(id)}", null))

    /** Post work on the board. The Core validates the words
     *  whole; a refusal writes nothing and is shown as-is.
     *  With [houseId] (W3), the post stands under that
     *  house's name — its owner and hands alone may post
     *  under it, and anyone else is answered as if the
     *  house were not there. */
    suspend fun create(
        kind: String,
        title: String,
        body: String,
        price: String,
        where: String,
        whenText: String,
        houseId: String? = null,
    ): WorkPost = WorkWire.parsePostAnswer(
        request(
            "POST", "/api/v1/work",
            WorkWire.buildCreateBody(kind, title, body, price, where, whenText, houseId),
        ),
    )

    /** One house's board section (W3, §4.5): its open posts,
     *  standing open to every member as the board's open
     *  posts do. */
    suspend fun houseBoard(houseId: String): List<WorkPost> {
        val (root, bare) = WorkWire.splitRoot(
            requestText("GET", "/api/v1/work?house=${enc(houseId)}", null),
        )
        return WorkWire.parsePostList(root, bare)
    }

    /** One house's Work Records (W3): the acts that stood
     *  under the house's name. The house's owner and hands
     *  alone may read them — anyone else is answered as if
     *  the house were not there. */
    suspend fun houseRecords(houseId: String): List<WorkRecord> {
        val (root, bare) = WorkWire.splitRoot(
            requestText("GET", "/api/v1/work/records?house=${enc(houseId)}", null),
        )
        return WorkWire.parseRecordList(root, bare)
    }

    /** Take an open post. My own post refuses in the Core's
     *  plain words. */
    suspend fun take(id: String): WorkPost =
        WorkWire.parsePostAnswer(
            request("POST", "/api/v1/work/${enc(id)}/take", JSONObject()),
        )

    /** Say the work is done. The first party's call answers
     *  with the close standing open; the other party's call
     *  answers with the record that was written. [receiptRef]
     *  is my own note about the payment, kept with the record. */
    suspend fun close(id: String, receiptRef: String): CloseAnswer =
        WorkWire.parseCloseAnswer(
            request(
                "POST", "/api/v1/work/${enc(id)}/close",
                WorkWire.buildCloseBody(receiptRef),
            ),
        )

    /** Withdraw my own post. The author's act alone. */
    suspend fun withdraw(id: String): WorkPost =
        WorkWire.parsePostAnswer(
            request("POST", "/api/v1/work/${enc(id)}/withdraw", JSONObject()),
        )

    /** One member's Work Records: their acts, newest first.
     *  Any member may read them — a record of acts stands in
     *  the open (§4.1.1). */
    suspend fun records(member: String): List<WorkRecord> {
        val (root, bare) = WorkWire.splitRoot(
            requestText("GET", "/api/v1/work/records?member=${enc(member)}", null),
        )
        return WorkWire.parseRecordList(root, bare)
    }

    /** My own work: my posts in every state, and my records. */
    suspend fun mine(): MyWork =
        WorkWire.parseMine(request("GET", "/api/v1/work/mine", null))

    /** My family standing, as /accounts/me speaks it — true or
     *  false when the shape names it, null when it does not
     *  (the board's faces then stand, and the Core's own family
     *  sentence governs every road). */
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
            trimmed.startsWith("[") -> JSONObject().put("posts", org.json.JSONArray(trimmed))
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
