package com.macksie.app.benevolence

import com.macksie.app.auth.SessionManager
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder

/** The Benevolence roads over the member session (the
 *  planner/work pattern): the token is the credential, and
 *  a refusal's plain sentence is carried back whole. */
class HttpBenevolenceRepository(
    private val sessionManager: SessionManager,
    private val baseUrl: String,
) : BenevolenceRepository {

    override suspend fun boards(): List<BenPlace> =
        BenevolenceWire.parsePlaces(request("GET", "/api/v1/benevolence/boards", null))

    override suspend fun board(place: String): BenBoard =
        BenevolenceWire.parseBoard(
            request("GET", "/api/v1/benevolence/boards/${enc(place)}", null),
        )

    override suspend fun createCard(
        kind: String,
        family: String,
        gift: String,
        title: String,
        words: String,
        band: String,
        board: String?,
        expiresInDays: Int?,
        hearthId: String?,
    ): BenCard = BenevolenceWire.parseCard(
        request(
            "POST", "/api/v1/benevolence/cards",
            BenevolenceWire.buildCreateBody(kind, family, gift, title, words, band, board, expiresInDays, hearthId),
        ),
    )

    override suspend fun hearths(place: String?): List<BenHearth> {
        val path = if (place.isNullOrBlank()) {
            "/api/v1/benevolence/hearths"
        } else {
            "/api/v1/benevolence/hearths?place=${enc(place)}"
        }
        return BenevolenceWire.parseHearths(request("GET", path, null))
    }

    override suspend fun raiseHearth(
        place: String?,
        name: String,
        neighborhood: String,
        about: String,
    ): BenHearth = BenevolenceWire.parseHearth(
        request(
            "POST", "/api/v1/benevolence/hearths",
            BenevolenceWire.buildHearthBody(place, name, neighborhood, about),
        ),
    )

    override suspend fun witnessHearth(id: String): BenHearth =
        BenevolenceWire.parseHearth(
            request("POST", "/api/v1/benevolence/hearths/${enc(id)}/witness", JSONObject()),
        )

    override suspend fun fallHearth(id: String, reason: String): BenHearth =
        BenevolenceWire.parseHearth(
            request(
                "POST", "/api/v1/benevolence/hearths/${enc(id)}/fall",
                BenevolenceWire.buildFallBody(reason),
            ),
        )

    override suspend fun markPattern(actId: String, note: String): BenPattern =
        BenevolenceWire.parsePattern(
            request(
                "POST", "/api/v1/benevolence/acts/${enc(actId)}/pattern",
                BenevolenceWire.buildPatternBody(note),
            ),
        )

    override suspend fun patterns(): List<BenPattern> =
        BenevolenceWire.parsePatterns(request("GET", "/api/v1/benevolence/patterns", null))

    override suspend fun answer(cardId: String): BenAct =
        BenevolenceWire.parseAct(
            request("POST", "/api/v1/benevolence/cards/${enc(cardId)}/answer", JSONObject()),
        )

    override suspend fun accept(cardId: String, actId: String?): BenAcceptAnswer =
        BenevolenceWire.parseAcceptAnswer(
            request(
                "POST", "/api/v1/benevolence/cards/${enc(cardId)}/accept",
                BenevolenceWire.buildAcceptBody(actId),
            ),
        )

    override suspend fun withdraw(cardId: String): BenCard =
        BenevolenceWire.parseCard(
            request("POST", "/api/v1/benevolence/cards/${enc(cardId)}/withdraw", JSONObject()),
        )

    override suspend fun close(actId: String, witness: String?): BenCloseAnswer =
        BenevolenceWire.parseCloseAnswer(
            request(
                "POST", "/api/v1/benevolence/acts/${enc(actId)}/close",
                BenevolenceWire.buildCloseBody(witness),
            ),
        )

    override suspend fun book(member: String): BenBook =
        BenevolenceWire.parseBook(
            request("GET", "/api/v1/benevolence/book?member=${enc(member)}", null),
        )

    override suspend fun standing(member: String): BenStanding =
        BenevolenceWire.parseStanding(
            request("GET", "/api/v1/benevolence/standing?member=${enc(member)}", null),
        )

    override suspend fun gifts(): List<BenGift> =
        BenevolenceWire.parseGifts(request("GET", "/api/v1/benevolence/gifts", null))

    override suspend fun lightGift(gift: String, board: String?, band: String): BenGift =
        BenevolenceWire.parseGift(
            request(
                "POST", "/api/v1/benevolence/gifts/${enc(gift)}/light",
                BenevolenceWire.buildLightBody(board, band),
            ).let { root -> root.optJSONObject("gift") ?: root },
        )

    override suspend fun restGift(gift: String): BenGift =
        BenevolenceWire.parseGift(
            request(
                "POST", "/api/v1/benevolence/gifts/${enc(gift)}/rest", JSONObject(),
            ).let { root -> root.optJSONObject("gift") ?: root },
        )

    override suspend fun mine(): BenMine =
        BenevolenceWire.parseMine(
            request("GET", "/api/v1/benevolence/mine", null),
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
