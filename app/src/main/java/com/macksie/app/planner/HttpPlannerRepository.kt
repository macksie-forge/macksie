package com.macksie.app.planner

import com.macksie.app.auth.SessionManager
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder

/** The planner roads over the member session (Houses pattern). */
class HttpPlannerRepository(
    private val sessionManager: SessionManager,
    private val baseUrl: String,
) : PlannerRepository {

    override suspend fun lists(): List<PlannerList> =
        PlannerWire.parseLists(request("GET", PlannerWire.dayPath("/api/v1/planner/lists"), null))

    override suspend fun createList(name: String, kind: String): PlannerList =
        PlannerWire.parseList(
            request("POST", "/api/v1/planner/lists", PlannerWire.buildCreateListBody(name, kind)),
        )

    override suspend fun detail(listId: String): PlannerDetail =
        PlannerWire.parseDetail(request("GET", PlannerWire.dayPath("/api/v1/planner/lists/${enc(listId)}"), null))

    override suspend fun addItem(
        listId: String,
        words: String,
        dueAt: Long?,
        remindAt: Long?,
        repeat: String?,
        weekdays: List<Int>?,
    ): PlannerItem = PlannerWire.parseItem(
        request(
            "POST",
            "/api/v1/planner/lists/${enc(listId)}/items",
            PlannerWire.buildAddItemBody(words, dueAt, remindAt, repeat, weekdays),
        ),
    )

    override suspend fun editItem(itemId: String, edit: PlannerItemEdit): PlannerItem =
        PlannerWire.parseEditAnswer(
            request(
                "POST",
                "/api/v1/planner/items/${enc(itemId)}/edit",
                PlannerWire.buildEditItemBody(edit),
            ),
        )

    override suspend fun markDone(itemId: String): PlannerDoneAnswer =
        PlannerWire.parseDone(
            request("POST", PlannerWire.dayPath("/api/v1/planner/items/${enc(itemId)}/done"), JSONObject()),
        )

    override suspend fun markUndone(itemId: String): PlannerItem =
        PlannerWire.parseItem(
            request("POST", PlannerWire.dayPath("/api/v1/planner/items/${enc(itemId)}/undone"), JSONObject()),
        )

    override suspend fun removeItem(itemId: String) {
        request("POST", "/api/v1/planner/items/${enc(itemId)}/remove", JSONObject())
    }

    override suspend fun renameList(listId: String, name: String): PlannerList =
        PlannerWire.parseList(
            request(
                "POST",
                PlannerWire.dayPath("/api/v1/planner/lists/${enc(listId)}/rename"),
                PlannerWire.buildRenameBody(name),
            ),
        )

    override suspend fun removeList(listId: String) {
        request("POST", "/api/v1/planner/lists/${enc(listId)}/remove", JSONObject())
    }

    private fun enc(value: String): String = URLEncoder.encode(value, "UTF-8")

    private suspend fun request(method: String, path: String, body: JSONObject?): JSONObject =
        withContext(Dispatchers.IO) {
            val session = sessionManager.current() ?: throw IOException("No session.")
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
