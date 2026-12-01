package com.macksie.app.teddy

import com.macksie.app.auth.SessionManager
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder

/** The Teddy roads over the member session (the
 *  HttpWallRepository idiom): the token is the credential,
 *  and a refusal's plain sentence is carried back whole in
 *  [TeddyFailure]. */
class HttpTeddyRepository(
    private val sessionManager: SessionManager,
    private val baseUrl: String,
) : TeddyRepository {

    override suspend fun shelf(): ShelfAnswer =
        TeddyWire.parseShelfAnswer(request("GET", "/api/v1/teddy", null))

    override suspend fun catalog(
        photoPath: String,
        name: String,
        story: String,
        kindId: String?,
        newKind: NewKind?,
    ): Specimen =
        TeddyWire.parseSpecimenAnswer(
            request(
                "POST", "/api/v1/teddy/catalog",
                TeddyWire.buildCatalogBody(photoPath, name, story, kindId, newKind),
            ),
        )

    override suspend fun edit(id: String, name: String, story: String): Specimen =
        TeddyWire.parseSpecimenAnswer(
            request("POST", "/api/v1/teddy/edit", TeddyWire.buildEditBody(id, name, story)),
        )

    override suspend fun queuePortrait(id: String): Specimen =
        TeddyWire.parseSpecimenAnswer(
            request("POST", "/api/v1/teddy/portrait", TeddyWire.buildPortraitBody(id)),
        )

    override suspend fun drop(id: String) {
        request("POST", "/api/v1/teddy/drop", TeddyWire.buildDropBody(id))
    }

    override suspend fun tree(): TreeAnswer =
        TeddyWire.parseTreeAnswer(request("GET", "/api/v1/teddy/tree", null))

    override suspend fun kind(id: String): KindPage =
        TeddyWire.parseKindPage(
            request("GET", "/api/v1/teddy/kind?id=" + URLEncoder.encode(id, "UTF-8"), null),
        )

    override suspend fun place(id: String, kindId: String): Specimen =
        TeddyWire.parseSpecimenAnswer(
            request("POST", "/api/v1/teddy/place", TeddyWire.buildPlaceBody(id, kindId)),
        )

    override suspend fun addPhoto(id: String, photoPath: String): Specimen =
        TeddyWire.parseSpecimenAnswer(
            request("POST", "/api/v1/teddy/add-photo", TeddyWire.buildAddPhotoBody(id, photoPath)),
        )

    override suspend fun merge(id: String, intoId: String): Specimen =
        TeddyWire.parseSpecimenAnswer(
            request("POST", "/api/v1/teddy/merge", TeddyWire.buildMergeBody(id, intoId)),
        )

    override suspend fun proposals(): List<KindNode> =
        TeddyWire.parseProposals(request("GET", "/api/v1/teddy/proposals", null))

    override suspend fun confirmKind(id: String, name: String?, parentId: String?): KindNode =
        TeddyWire.parseKindAnswer(
            request("POST", "/api/v1/teddy/kinds/confirm", TeddyWire.buildConfirmKindBody(id, name, parentId)),
        ) ?: throw TeddyFailure("The shelf did not answer.")

    override suspend fun mergeKinds(fromId: String, intoId: String): KindNode =
        TeddyWire.parseKindAnswer(
            request("POST", "/api/v1/teddy/kinds/merge", TeddyWire.buildMergeKindsBody(fromId, intoId)),
        ) ?: throw TeddyFailure("The shelf did not answer.")

    override suspend fun setKeeper(member: String, grant: Boolean): List<String> =
        TeddyWire.parseKeepers(
            request("POST", "/api/v1/teddy/keepers", TeddyWire.buildSetKeeperBody(member, grant)),
        )

    override suspend fun ask(id: String, photoPath: String): Specimen =
        TeddyWire.parseSpecimenAnswer(
            request("POST", "/api/v1/teddy/ask", TeddyWire.buildAskBody(id, photoPath)),
        )

    override suspend fun narrow(id: String, photoPath: String): Specimen =
        TeddyWire.parseSpecimenAnswer(
            request("POST", "/api/v1/teddy/narrow", TeddyWire.buildNarrowBody(id, photoPath)),
        )

    override suspend fun flag(id: String, photoPath: String, childIdentifiable: Boolean): Specimen =
        TeddyWire.parseSpecimenAnswer(
            request(
                "POST", "/api/v1/teddy/flag",
                TeddyWire.buildFlagBody(id, photoPath, childIdentifiable),
            ),
        )

    override suspend fun publicShelf(): List<Specimen> =
        TeddyWire.parsePublicShelf(request("GET", "/api/v1/teddy/public", null))

    override suspend fun quests(): QuestsAnswer =
        TeddyWire.parseQuestsAnswer(request("GET", "/api/v1/teddy/quests", null))

    override suspend fun offerQuest(text: String, to: String?): Quest =
        TeddyWire.parseQuestAnswer(
            request("POST", "/api/v1/teddy/quests/offer", TeddyWire.buildOfferBody(text, to)),
        ) ?: throw TeddyFailure("The quest did not answer.")

    override suspend fun answerQuest(questId: String, specimenId: String): QuestAnswerOutcome =
        TeddyWire.parseQuestAnswerOutcome(
            request(
                "POST", "/api/v1/teddy/quests/answer",
                TeddyWire.buildAnswerQuestBody(questId, specimenId),
            ),
        )

    override suspend fun shelves(): ShelvesAnswer =
        TeddyWire.parseShelvesAnswer(request("GET", "/api/v1/teddy/shelves", null))

    private suspend fun request(method: String, path: String, body: JSONObject?): JSONObject =
        withContext(Dispatchers.IO) {
            val session = sessionManager.current()
                ?: throw TeddyFailure("There is no session to speak with.")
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
                    throw TeddyFailure(sentence)
                }
                val trimmed = text.trim()
                if (trimmed.isBlank()) JSONObject() else JSONObject(trimmed)
            } catch (e: TeddyFailure) {
                throw e
            } catch (e: IOException) {
                throw TeddyFailure("The road home is closed just now.")
            } finally {
                connection.disconnect()
            }
        }
}
