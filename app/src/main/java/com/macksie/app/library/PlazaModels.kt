package com.macksie.app.library

import org.json.JSONObject
import java.net.URLEncoder

/**
 * The Plaza wall's wire shapes and plain words (space 12;
 * founder orders 2026-12-01, the desktop faces' PLAZA_*
 * constants in the sibling Core tree's linux-app/dist/faces.js
 * and core/src/library.rs).
 *
 * Pictures are private by default. The node's owner picks one
 * from Photos, the Core strips a COPY at publish (location and
 * camera notes gone) and the wall serves only that copy — the
 * original in the library is never modified and never served
 * by the wall. Taking a picture down removes the mark and
 * deletes the copy. The wall's reach, said truly: public
 * INSIDE this house's Macksie world — the node's members can
 * read it; it is not the open internet.
 */

/** One picture standing on the Plaza wall: the stripped
 *  copy's id, its shelf path and name, the copy's size, when
 *  it went up (unix seconds), and who put it up. */
data class PlazaEntry(
    val id: String,
    val path: String,
    val name: String,
    val size: Long,
    val publishedAt: Long,
    val by: String,
)

/** The wall as it stands: every published picture, newest
 *  first, and the Core's own count. */
data class PlazaWall(
    val items: List<PlazaEntry>,
    val total: Int,
) {
    /** The wall entry standing for one shelf path, or null
     *  when that picture is not on the wall. */
    fun entryForPath(path: String): PlazaEntry? = items.firstOrNull { it.path == path }
}

/** The Plaza acts, in the shape both the real repository and
 *  the fake speak: publish and unpublish take the picture's
 *  shelf path; the wall reads whole; the wall's bytes are the
 *  stripped copy's alone. Every refusal arrives in the Core's
 *  own plain words, carried back whole. */
interface PlazaActs {
    suspend fun publish(path: String): PlazaEntry
    suspend fun unpublish(path: String): PlazaEntry
    suspend fun plazaWall(): PlazaWall
    suspend fun plazaBytes(id: String): ByteArray
}

object PlazaWire {

    private fun str(json: JSONObject, vararg keys: String): String {
        for (key in keys) {
            if (!json.isNull(key)) {
                val value = json.optString(key)
                if (value.isNotBlank()) return value
            }
        }
        return ""
    }

    fun parseEntry(json: JSONObject): PlazaEntry = PlazaEntry(
        id = str(json, "id"),
        path = str(json, "path"),
        name = str(json, "name").ifBlank { str(json, "path").substringAfterLast('/') },
        size = json.optLong("size"),
        publishedAt = json.optLong("published_at", json.optLong("publishedAt")),
        by = str(json, "by"),
    )

    /** The wall answer: {items, total}, newest first as the
     *  Core sends them. */
    fun parseWall(json: JSONObject): PlazaWall {
        val items = mutableListOf<PlazaEntry>()
        val array = json.optJSONArray("items")
        if (array != null) {
            for (i in 0 until array.length()) {
                array.optJSONObject(i)?.let { items += parseEntry(it) }
            }
        }
        return PlazaWall(items = items, total = json.optInt("total", items.size))
    }

    /** The publish answer: the wall entry itself. */
    fun parsePublishAnswer(json: JSONObject): PlazaEntry = parseEntry(json)

    /** The unpublish answer: {unpublished: the entry that
     *  stood} — unwrapped, as the desktop unwraps it. */
    fun parseUnpublishAnswer(json: JSONObject): PlazaEntry =
        parseEntry(json.optJSONObject("unpublished") ?: json)

    /** The publish and unpublish roads both take the
     *  picture's shelf path, in the Core's own {path} shape. */
    fun buildPathBody(path: String): JSONObject = JSONObject().put("path", path)

    /** The wall bytes road for one wall id: the stripped
     *  copy's bytes, never the original's. */
    fun plazaBytesPath(id: String): String =
        "/api/v1/library/plaza/bytes?id=${URLEncoder.encode(id, "UTF-8")}"
}

/** The Plaza's plain words. The Core's refusal sentences are
 *  pinned WHOLE here, exactly as the desktop pinned them —
 *  never paraphrased, never shortened. */
object PlazaWords {

    /** The Core's family sentence on the Plaza publish roads,
     *  verbatim (core/src/library.rs PLAZA_FAMILY_WORDS). */
    const val FAMILY_WORDS =
        "A family member cannot put a picture on the Plaza wall. The family version has no Plaza wall."

    /** The Core's owner sentence on the Plaza publish roads,
     *  verbatim (PLAZA_OWNER_WORDS). */
    const val OWNER_WORDS =
        "Only the owner of this house can put a picture on the Plaza wall."

    /** The Core's sentence for a kind the strip cannot cover,
     *  verbatim (PLAZA_UNSTRIPPABLE_WORDS). */
    const val UNSTRIPPABLE_WORDS =
        "That kind of picture cannot be made safe for the Plaza wall. Only a JPEG or PNG can go up, with its location and camera notes stripped away."

    /** The Core's answer when a picture named for the wall is
     *  not standing on it, verbatim (PLAZA_NOT_PUBLISHED_WORDS). */
    const val NOT_PUBLISHED_WORDS = "That picture is not on the Plaza wall."

    /** The wall's reach, said truly at its top (the desktop's
     *  PLAZA_INTRO): public inside this house's Macksie world,
     *  the node's members — not the open internet. */
    const val INTRO =
        "The owner's public picture wall inside this house's Macksie world — " +
            "the node's members can see these pictures here; they are not on the open internet."

    /** The honest words when the wall is bare (the desktop's
     *  PLAZA_EMPTY_WORDS). */
    const val EMPTY_WORDS =
        "No pictures on the Plaza yet. Pictures the owner puts up from Photos will stand here."

    /** The badge a published picture wears in Photos (the
     *  desktop's PLAZA_PUBLISHED_BADGE). */
    const val PUBLISHED_BADGE = "On your Plaza"

    /** The publish act's own words, and the taking-down act's. */
    const val PUT_WORDS = "Put this picture on your Plaza"
    const val TAKE_WORDS = "Take it off your Plaza"

    private val UNSTRIPPABLE_EXTENSIONS = setOf("heic", "heif", "webp", "gif")

    /** The honest up-front words for a kind the strip cannot
     *  cover, known from the picture's ending as the music
     *  face knows WMA — or null when there is nothing to say
     *  up front (a JPEG or PNG carries no up-front refusal;
     *  the Core still has the last word at publish time). */
    fun unstrippableWords(nameOrPath: String): String? =
        if (LibraryWords.musicExtension(nameOrPath) in UNSTRIPPABLE_EXTENSIONS) {
            UNSTRIPPABLE_WORDS
        } else {
            null
        }

    /** One wall entry's line: its name, its size, and who put
     *  it up. */
    fun entryLine(entry: PlazaEntry): String {
        val parts = mutableListOf<String>()
        parts += entry.name.ifBlank { entry.path }
        parts += LibraryWords.sizeWords(entry.size)
        if (entry.by.isNotBlank()) parts += "put up by ${entry.by}"
        LibraryWords.dateWords(entry.publishedAt).takeIf { it.isNotBlank() }?.let { parts += it }
        return parts.joinToString(" · ")
    }
}
