package com.macksie.app.papers

import com.macksie.app.auth.SessionManager
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder

/**
 * The Papers' roads on the home Core (MEETINGS-AND-WORK.md
 * §4.2, slice W2): my papers, the private paper's write, read,
 * edit, grant, and revoke, the agreement's making, the sign,
 * and the verify. Every road rides the member session like
 * every other room's repository. A refusal arrives in the
 * Core's own plain words and is carried back whole — the
 * screens show the sentence as-is.
 *
 * Family accounts are refused on every road by the Core with
 * one plain sentence ([PapersWords.FAMILY_SENTENCE]); the app
 * hides the room's door wherever /me names the family
 * standing, and shows the sentence whole where it does not.
 */
class PapersRepository(
    private val sessionManager: SessionManager,
    private val baseUrl: String,
    private val signer: PapersSigner = DevicePapersSigner(),
) {
    /** My papers: the ones I own, the ones under a live grant
     *  to me (marked granted, with no grant list), and the
     *  agreements I am party to. */
    suspend fun papers(): List<Paper> {
        val (root, bare) = PapersWire.splitRoot(requestText("GET", "/api/v1/papers", null))
        return PapersWire.parsePaperList(root, bare)
    }

    /** One house's drawer (W3, §4.5): the papers that rest
     *  under the house's name. Its owner and hands alone
     *  may read the drawer — anyone else is answered as if
     *  the house were not there. A private paper in the
     *  drawer is read by the house's people; an agreement
     *  in the drawer keeps its own law — its two parties
     *  only. */
    suspend fun housePapers(houseId: String): List<Paper> {
        val (root, bare) = PapersWire.splitRoot(
            requestText("GET", "/api/v1/papers?house=${enc(houseId)}", null),
        )
        return PapersWire.parsePaperList(root, bare)
    }

    /** One paper whole. A paper I may not see answers as if
     *  it were not there — the Core's refusal is shown whole. */
    suspend fun paper(id: String): Paper =
        PapersWire.parsePaperAnswer(request("GET", "/api/v1/papers/${enc(id)}", null))

    /** Write a private paper: a title and the words. Mine
     *  alone until I grant it. With [houseId] (W3), the
     *  paper rests in that house's drawer, read by the
     *  house's people. */
    suspend fun create(title: String, text: String, houseId: String? = null): Paper =
        PapersWire.parsePaperAnswer(
            request("POST", "/api/v1/papers", PapersWire.buildCreateBody(title, text, houseId)),
        )

    /** Change a private paper's words. The owner's act, on a
     *  private paper only — an agreement's words cannot
     *  change, and the Core refuses in plain words. */
    suspend fun edit(id: String, text: String): Paper =
        PapersWire.parsePaperAnswer(
            request("POST", "/api/v1/papers/${enc(id)}/edit", PapersWire.buildEditBody(text)),
        )

    /** Grant a private paper: [member] may read it for [days]
     *  days. The owner's act. */
    suspend fun grant(id: String, member: String, days: Long): Paper =
        PapersWire.parsePaperAnswer(
            request(
                "POST", "/api/v1/papers/${enc(id)}/grant",
                PapersWire.buildGrantBody(member, days),
            ),
        )

    /** Take a grant back. The owner's act; the paper is mine
     *  alone again. */
    suspend fun revokeGrant(id: String, member: String): Paper =
        PapersWire.parsePaperAnswer(
            request(
                "POST", "/api/v1/papers/${enc(id)}/revoke-grant",
                PapersWire.buildRevokeBody(member),
            ),
        )

    /** Make an agreement with [other]: the title and the exact
     *  words. The words are fixed from this moment; both
     *  parties sign the same words. With [houseId] (W3), the
     *  agreement rests in that house's drawer — its two
     *  parties alone still read it. */
    suspend fun createAgreement(
        other: String,
        title: String,
        text: String,
        houseId: String? = null,
    ): Paper =
        PapersWire.parsePaperAnswer(
            request(
                "POST", "/api/v1/papers/agreements",
                PapersWire.buildAgreementBody(other, title, text, houseId),
            ),
        )

    /** Sign an agreement with this device: the device key
     *  signs the 32 raw bytes of the paper's text hash, and
     *  the sign rides beside the pubkey this device registered
     *  at activation. One sign per party; the Core checks the
     *  key is one of my live device keys and the sign reads
     *  true. */
    suspend fun sign(id: String, textHash: String): Paper =
        PapersWire.parsePaperAnswer(
            request(
                "POST", "/api/v1/papers/${enc(id)}/sign",
                PapersWire.buildSignBody(signer.pubkey(), signer.sign(textHash)),
            ),
        )

    /** Check the signs: the Core re-hashes the words and
     *  re-reads every stored sign under its stored key. */
    suspend fun verify(id: String): VerifyAnswer =
        PapersWire.parseVerify(request("GET", "/api/v1/papers/${enc(id)}/verify", null))

    /** My family standing, as /accounts/me speaks it — true or
     *  false when the shape names it, null when it does not
     *  (the room's door then stands, and the Core's own family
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
            trimmed.startsWith("[") -> JSONObject().put("papers", org.json.JSONArray(trimmed))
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
