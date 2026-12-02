package com.macksie.app.library

import org.json.JSONArray
import org.json.JSONObject
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/**
 * The Library's wire shapes (PHOTOS-AND-FILES.md §2), parsed
 * null-tolerantly in the house pattern: the Core was built to
 * the same spec, so every parser takes the spec's shape first
 * and shrugs at the rest — a missing field is an empty one,
 * never a crash. Where the server disagrees with the spec, its
 * answer still parses, and the coordinator's wire proof names
 * the divergence.
 */

/** One shelf of the house library: lit, and what it holds. */
data class ShelfInfo(
    val lit: Boolean,
    val count: Int,
    val bytes: Long,
)

/** The library summary: three shelves, each honest. */
data class LibrarySummary(
    val pictures: ShelfInfo,
    val files: ShelfInfo,
    val music: ShelfInfo,
)

/** One entry on a shelf. [folder] entries carry a file count
 *  in place of a size reading. */
data class LibraryEntry(
    val path: String,
    val name: String,
    /** image | video | audio | other */
    val kind: String,
    val size: Long,
    /** Unix seconds. */
    val modified: Long,
    val folder: Boolean,
    val labels: List<String>,
)

/** A hand-made album: a name and the paths it gathers. */
data class LibraryAlbum(
    val id: String,
    val name: String,
    val paths: List<String>,
)

/** The upload road's answer: where the file came to rest, how
 *  large it stands, and what the door did to its metadata
 *  (yes | no-metadata | not-applicable — PHOTOS-AND-FILES §1). */
data class UploadAnswer(
    val path: String,
    val size: Long,
    val stripped: String,
)

/** One Workbench version of a file (§4.4, slice W3): a
 *  snapshot of the file's bytes as they stood when the
 *  version was taken, named by its maker in plain words.
 *  [shelf] says which shelf the path stands on (pictures |
 *  files); [takenAt] is unix seconds. A version rests in
 *  the node's own keeping, never in the synced tree. */
data class FileVersion(
    val id: String,
    val shelf: String,
    val path: String,
    val note: String,
    val size: Long,
    val sha256: String,
    val takenAt: Long,
    val by: String,
)

object LibraryWire {

    private fun str(json: JSONObject, vararg keys: String): String {
        for (key in keys) {
            if (!json.isNull(key)) {
                val value = json.optString(key)
                if (value.isNotBlank()) return value
            }
        }
        return ""
    }

    private fun shelf(json: JSONObject?): ShelfInfo {
        if (json == null) return ShelfInfo(lit = false, count = 0, bytes = 0)
        return ShelfInfo(
            lit = json.optBoolean("lit", false),
            count = json.optInt("count"),
            bytes = json.optLong("bytes"),
        )
    }

    fun parseSummary(json: JSONObject): LibrarySummary = LibrarySummary(
        pictures = shelf(json.optJSONObject("pictures")),
        files = shelf(json.optJSONObject("files")),
        music = shelf(json.optJSONObject("music")),
    )

    fun parseEntry(json: JSONObject): LibraryEntry {
        val labels = mutableListOf<String>()
        val array = json.optJSONArray("labels")
        if (array != null) {
            for (i in 0 until array.length()) {
                array.optString(i).takeIf { it.isNotBlank() }?.let { labels += it }
            }
        }
        return LibraryEntry(
            path = str(json, "path"),
            name = str(json, "name").ifBlank { str(json, "path").substringAfterLast('/') },
            kind = str(json, "kind").ifBlank { "other" },
            size = json.optLong("size"),
            modified = json.optLong("modified", json.optLong("modified_at")),
            folder = json.optBoolean("folder", false),
            labels = labels,
        )
    }

    fun parseEntries(json: JSONObject): Pair<List<LibraryEntry>, Int> {
        val items = mutableListOf<LibraryEntry>()
        val array = json.optJSONArray("items") ?: JSONArray()
        for (i in 0 until array.length()) {
            array.optJSONObject(i)?.let { items += parseEntry(it) }
        }
        return items to json.optInt("total", items.size)
    }

    fun parseAlbums(json: JSONObject): List<LibraryAlbum> {
        val albums = mutableListOf<LibraryAlbum>()
        val array = json.optJSONArray("albums") ?: return albums
        for (i in 0 until array.length()) {
            val row = array.optJSONObject(i) ?: continue
            val paths = mutableListOf<String>()
            val pathArray = row.optJSONArray("paths")
            if (pathArray != null) {
                for (j in 0 until pathArray.length()) {
                    pathArray.optString(j).takeIf { it.isNotBlank() }?.let { paths += it }
                }
            }
            albums += LibraryAlbum(
                id = str(row, "id"),
                name = str(row, "name"),
                paths = paths,
            )
        }
        return albums
    }

    fun parseUploadAnswer(json: JSONObject): UploadAnswer = UploadAnswer(
        path = str(json, "path"),
        size = json.optLong("size"),
        stripped = str(json, "stripped").ifBlank { "not-applicable" },
    )

    // -- the Workbench versions (§4.4, W3) --------------------

    fun parseVersion(json: JSONObject): FileVersion = FileVersion(
        id = str(json, "id"),
        shelf = str(json, "shelf").ifBlank { "files" },
        path = str(json, "path"),
        note = str(json, "note"),
        size = json.optLong("size"),
        sha256 = str(json, "sha256"),
        takenAt = json.optLong("taken_at", json.optLong("takenAt")),
        by = str(json, "by"),
    )

    /** One version, alone or under `version` (the take and
     *  restore answers speak the version itself). */
    fun parseVersionAnswer(root: JSONObject): FileVersion =
        parseVersion(root.optJSONObject("version") ?: root)

    /** The versions list answer: {path, versions}, newest
     *  first as the Core sends them. */
    fun parseVersionList(root: JSONObject): List<FileVersion> {
        val out = mutableListOf<FileVersion>()
        val array = root.optJSONArray("versions") ?: return out
        for (i in 0 until array.length()) {
            array.optJSONObject(i)?.let { out += parseVersion(it) }
        }
        return out
    }

    /** The forget answer: {forgotten: the version's card}. */
    fun parseForgotten(root: JSONObject): FileVersion =
        parseVersion(root.optJSONObject("forgotten") ?: root)

    /** The take-a-version body: the file's path, the maker's
     *  plain-words note, and the shelf when it must be said
     *  (a path that stands on both shelves is refused until
     *  the maker says which). */
    fun buildVersionBody(path: String, note: String, shelf: String?): JSONObject {
        val json = JSONObject().put("path", path).put("note", note)
        if (!shelf.isNullOrBlank()) json.put("shelf", shelf)
        return json
    }
}

/** The library's plain words: sizes, dates, and the door's
 *  stripping verdict, spoken the way the rooms speak them. */
object LibraryWords {

    /** The Core's family sentence for the Versions roads,
     *  verbatim (§5: the Workbench is a work room, and work
     *  rooms are absent in the family version). The shelves
     *  themselves stand for family accounts — only the
     *  versions refuse, and where /me does not name the
     *  standing, this sentence is the backstop on a file's
     *  face. */
    const val VERSIONS_FAMILY_SENTENCE =
        "A family member cannot use Versions. The family version has no Versions."

    /** The words for an upload refused for its size alone,
     *  when the refusal carries no words of its own. The door
     *  streams bodies both ways now, so a photo or a song goes
     *  up whole through the door, at home or away — there is
     *  no small door ceiling left to name. A 413 can still
     *  land for the bounds that remain (the shelves' own caps,
     *  which the Core speaks in its own words when it sends
     *  them), so these words say only that this file passed
     *  the size the house takes, with the whole-through-the-
     *  door truth standing beside it. */
    const val UPLOAD_TOO_LARGE_WORDS =
        "That file is too large to go up. " +
            "A photo or a song goes up whole through the door, at home or away — " +
            "this one passed the size the house takes."

    /** What a restore does, said before it is pressed: the
     *  file's words become the version's words. */
    fun restoreWords(version: FileVersion): String =
        "The file's words become the words of this version — " +
            "\"${version.note.ifBlank { "a version with no note" }}\", " +
            "taken on ${dateWords(version.takenAt)}. " +
            "The words the file holds now are set aside."

    /** One version's line: its note, its day, and its size. */
    fun versionLine(version: FileVersion): String {
        val parts = mutableListOf<String>()
        parts += version.note.ifBlank { "No note." }
        dateWords(version.takenAt).takeIf { it.isNotBlank() }?.let { parts += it }
        parts += sizeWords(version.size)
        if (version.by.isNotBlank()) parts += "taken by ${version.by}"
        return parts.joinToString(" · ")
    }

    fun sizeWords(bytes: Long): String = when {
        bytes < 1024 -> "$bytes bytes"
        bytes < 1024 * 1024 -> "${bytes / 1024} KB"
        bytes < 1024 * 1024 * 1024 -> "${bytes / (1024 * 1024)} MB"
        else -> String.format(Locale.US, "%.1f GB", bytes / (1024.0 * 1024 * 1024))
    }

    private val dayFormat = SimpleDateFormat("EEE d MMM yyyy", Locale.US)

    fun dateWords(modifiedSeconds: Long): String =
        if (modifiedSeconds <= 0) "" else dayFormat.format(Date(modifiedSeconds * 1000))

    fun kindWords(kind: String): String = when (kind) {
        "image" -> "a picture"
        "video" -> "a moving picture"
        "audio" -> "a sound"
        else -> "a file"
    }

    // -- the music shelf --------------------------------------
    //
    // A song's face turns on one honest question: can this
    // phone actually play it? Android's own player decodes mp3,
    // m4a, flac, ogg, opus and wav. It does NOT decode WMA —
    // over half the house library stands in that shape — so a
    // wma track lists and browses like any other, carries the
    // plain words below, and never wears a play control that
    // would fail in silence. Playing wma needs a conversion
    // step the house does not have yet; that is the founder's
    // call, not this face's.

    const val MUSIC_WMA_WORDS =
        "This song is in the WMA shape, which this app cannot play yet. " +
            "It stands on your shelf and syncs like the rest — it just cannot sing here for now."

    private val MUSIC_PLAYABLE_EXTENSIONS =
        setOf("mp3", "m4a", "flac", "ogg", "opus", "wav")

    /** A name's ending, lower-cased, without the dot — the
     *  shape word the play question turns on. */
    fun musicExtension(name: String): String =
        name.substringAfterLast('.', "").lowercase()

    /** True when this phone's player can sing this entry:
     *  a song (never a folder) in a shape Android decodes. */
    fun musicPlayable(entry: LibraryEntry): Boolean =
        !entry.folder && musicExtension(entry.name) in MUSIC_PLAYABLE_EXTENSIONS

    /** The honest words for a track this app cannot play, or
     *  null when there is nothing to confess (playable songs,
     *  folders, and plain files like cover art). */
    fun musicUnplayableWords(entry: LibraryEntry): String? =
        if (!entry.folder && musicExtension(entry.name) == "wma") MUSIC_WMA_WORDS else null

    /** The stripping verdict as a sentence for the ADD face:
     *  the door's work is always spoken, never silent. */
    fun strippedWords(stripped: String): String = when (stripped) {
        "yes" -> "Its location and camera marks were stripped at the door."
        "no-metadata" -> "It carried no location or camera marks to strip."
        else -> "This kind of file keeps its own marks — the door does not strip it."
    }
}
