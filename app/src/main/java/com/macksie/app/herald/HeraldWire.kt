package com.macksie.app.herald

import org.json.JSONObject

/**
 * The Herald Soapbox's wire (the entrance's trolls.js columnView /
 * columnOwnView): a piece's public face, and the author's fuller
 * one. Marks are counted per kind like a post's — blade, candle,
 * skull — with every kind present and zero where none stand.
 */

/** One piece standing in the column (columnView). */
data class HeraldPiece(
    val id: String,
    val title: String,
    val body: String,
    val name: String,
    /** keeper | troll | mask */
    val authorKind: String,
    /** The keeper's seat name, when a keeper wrote it. */
    val by: String?,
    val createdAt: String,
    /** Per-kind tallies, all three kinds always present. */
    val marks: Map<String, Int>,
    val markTotal: Int,
    val placedBy: String?,
    val placedAt: String?,
)

/** One of the author's own pieces, in every state (columnOwnView). */
data class MyColumn(
    val id: String,
    val title: String,
    val body: String,
    val name: String,
    val authorKind: String,
    val by: String?,
    val createdAt: String,
    val marks: Map<String, Int>,
    val markTotal: Int,
    val placedBy: String?,
    val placedAt: String?,
    /** public | held | rejected */
    val status: String,
    val wasPublic: Boolean,
    val rejectedBy: String?,
    val rejectedAt: String?,
)

object HeraldWire {

    val MARK_KINDS: List<String> = listOf("blade", "candle", "skull")

    fun parsePiece(json: JSONObject): HeraldPiece = HeraldPiece(
        id = json.optString("id"),
        title = json.optString("title"),
        body = json.optString("body"),
        name = json.optString("name"),
        authorKind = json.optString("authorKind"),
        by = json.nullableString("by"),
        createdAt = json.optString("createdAt"),
        marks = parseMarks(json),
        markTotal = json.optInt("markTotal"),
        placedBy = json.nullableString("placedBy"),
        placedAt = json.nullableString("placedAt"),
    )

    fun parseOwnColumn(json: JSONObject): MyColumn {
        val piece = parsePiece(json)
        return MyColumn(
            id = piece.id,
            title = piece.title,
            body = piece.body,
            name = piece.name,
            authorKind = piece.authorKind,
            by = piece.by,
            createdAt = piece.createdAt,
            marks = piece.marks,
            markTotal = piece.markTotal,
            placedBy = json.nullableString("placedBy") ?: piece.placedBy,
            placedAt = json.nullableString("placedAt") ?: piece.placedAt,
            status = json.optString("status"),
            wasPublic = json.optBoolean("wasPublic"),
            rejectedBy = json.nullableString("rejectedBy"),
            rejectedAt = json.nullableString("rejectedAt"),
        )
    }

    /** The class word shown beside the name (herald.html's
     *  classWord): a keeper shows their seat's name; a troll shows
     *  the word "troll"; a mask shows the word "mask". */
    fun classWord(authorKind: String, by: String?, name: String): String =
        when (authorKind) {
            "keeper" -> by?.ifBlank { null } ?: name
            "troll" -> "troll"
            else -> "mask"
        }

    private fun parseMarks(json: JSONObject): Map<String, Int> {
        val marks = json.optJSONObject("marks")
        return MARK_KINDS.associateWith { kind -> marks?.optInt(kind) ?: 0 }
    }

    private fun JSONObject.nullableString(key: String): String? =
        if (has(key) && !isNull(key)) optString(key).ifBlank { null } else null
}
