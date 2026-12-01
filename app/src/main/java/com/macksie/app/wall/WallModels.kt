package com.macksie.app.wall

import org.json.JSONArray
import org.json.JSONObject

/**
 * THE WALL (Kit Wall W1, the app half): the kingdom's own app
 * store. A kit is one of the kingdom's own rooms, bound to a
 * butterfly space (or to the Channels door, or to the Kart
 * board), carrying its maker's label whole — what it does,
 * what it asks, what it talks to, what it keeps, how it
 * updates, and how it leaves. Prices and tier words ride
 * exactly as written, in the Fair's house style: a missing
 * field is an empty one, never a crash.
 */

/** How a kit binds to the butterfly. */
sealed interface KitBinding {
    data class Space(val space: Int) : KitBinding
    data object ChannelsDoor : KitBinding
    data object KartBoard : KitBinding
}

/** One thing a kit asks on this phone, and what it is for. */
data class KitPermission(val name: String, val forText: String)

/** The maker's label, whole. */
data class KitLabel(
    val does: List<String>,
    val permissions: List<KitPermission>,
    val talks: String,
    val keeps: String,
    val updates: String,
    val uninstall: String,
)

/** One kit on the Wall's shelf. */
data class WallKit(
    val id: String,
    val name: String,
    val oneWord: String,
    val sigil: String,
    val version: String,
    val maker: String,
    val tier: String,
    val tierWords: String,
    val open: Boolean,
    val price: String,
    val binding: KitBinding,
    val label: KitLabel,
    val publishedAt: Long,
    val fingerprint: String,
)

/** The shelf answer: the kits, the installed ids, and the
 *  index's hash, as the Core speaks them. */
data class WallShelf(
    val kits: List<WallKit>,
    val installed: Set<String>,
    val indexHash: String,
)

/** One night on the Kart board. */
data class KartNight(
    val date: String,
    val id: String,
    val raceCount: Long,
    val standings: List<KartStanding>,
    val winner: String?,
)

/**
 * One standings row, read defensively from the game server's
 * own objects: the name is "name", falling back to "kart";
 * the points are "points", falling back to "score". A row
 * with no name keeps its points only — it renders as its
 * count line.
 */
data class KartStanding(val name: String?, val points: String?)

/** The Kart board answer: a board, or the unlit sentence. */
sealed interface KartAnswer {
    data class Board(val nights: List<KartNight>, val trackNames: List<String>) : KartAnswer
    data class Unlit(val sentence: String) : KartAnswer
}

/** Plain words for the Wall and the Kart board. Pure, so the
 *  suites can hold every sentence to the design. */
object WallWords {

    /** The Wall's head sentence, standing at the top of the
     *  face, verbatim. */
    const val HEAD_SENTENCE =
        "The Wall is the kingdom's own app store. These kits are the kingdom's own rooms. " +
            "Take any of them off your butterfly, and take them back when you want them."

    /** The shelf's foot sentence, standing at its foot,
     *  verbatim. */
    const val FOOT_SENTENCE =
        "The kingdom vouches for the maker's identity, never for safety it did not test."

    /** The line an open kit carries, whole. */
    const val OPEN_SENTENCE =
        "Open. Its full source stands in the Forge for anyone to read."

    /** Said when a kit asks for nothing on this phone. */
    const val ASKS_NOTHING = "It asks for nothing on this phone."

    /** A kit card's title line: sigil + name + version. */
    fun titleWords(kit: WallKit): String =
        "${kit.sigil} ${kit.name} · version ${kit.version}".trim()

    /** One permission, as the label speaks it. */
    fun permissionWords(permission: KitPermission): String =
        "${permission.name} — ${permission.forText}"

    /** The shelf line where a room's door would stand, for a
     *  kit that is not on the butterfly: the Road, the Sentry,
     *  the Kart. */
    fun shelfLine(roomName: String): String =
        "The $roomName rests here. It is not on your butterfly."

    /** The Channels' shelf line (the Channels are plural). */
    const val CHANNELS_SHELF_LINE =
        "The Channels rest here. They are not on your butterfly."

    /** The Kart board's head sentence, verbatim. */
    const val KART_HEAD_SENTENCE =
        "Kingdom Kart is the kingdom's racing game. It runs on the kingdom's computers. " +
            "This is its board: every night, every race, and every winner the server saw."

    /** Standing when no race has reached the book. */
    const val KART_EMPTY_SENTENCE =
        "No races yet. The board keeps only what the server saw at the finish line."

    /** A night's race count, in plain words. */
    fun raceCountWords(raceCount: Long): String = when (raceCount) {
        0L -> "No races reached the book."
        1L -> "1 race"
        else -> "$raceCount races"
    }

    /** A night's winner, in plain words. */
    fun winnerWords(winner: String?): String =
        if (winner.isNullOrBlank()) "No winner." else "Won by $winner"

    /** One standings row: "<name> — <points>". A row with no
     *  name renders as its count line only — its points, with
     *  no name invented for it. */
    fun standingWords(standing: KartStanding): String {
        val name = standing.name?.takeIf { it.isNotBlank() }
        val points = standing.points?.takeIf { it.isNotBlank() }
        return when {
            name != null && points != null -> "$name — $points"
            name != null -> name
            points != null -> points
            else -> ""
        }
    }

    /** True when every night on the board is empty (or there
     *  are no nights): the standing empty line's condition. */
    fun boardIsEmpty(nights: List<KartNight>): Boolean =
        nights.all { it.raceCount <= 0L && it.standings.isEmpty() && it.winner.isNullOrBlank() }

    /** Nights newest first, by date. */
    fun nightsNewestFirst(nights: List<KartNight>): List<KartNight> =
        nights.sortedByDescending { it.date }

    /** Kits newest first, by published_at. */
    fun kitsNewestFirst(kits: List<WallKit>): List<WallKit> =
        kits.sortedByDescending { it.publishedAt }
}

object WallWire {

    private fun str(json: JSONObject, vararg names: String): String {
        for (name in names) {
            if (!json.isNull(name)) {
                val value = json.optString(name)
                if (value.isNotBlank()) return value
            }
        }
        return ""
    }

    private fun long(json: JSONObject, vararg names: String): Long {
        for (name in names) {
            if (!json.isNull(name)) {
                val raw = json.opt(name) ?: continue
                when (raw) {
                    is Number -> return raw.toLong()
                    is String -> raw.toLongOrNull()?.let { return it }
                }
            }
        }
        return 0L
    }

    /** A value carried exactly as written (a price, a points
     *  count): a string rides whole; a number rides in its
     *  plain form, whole numbers without a trailing fraction. */
    private fun asWritten(json: JSONObject, name: String): String {
        if (json.isNull(name)) return ""
        return when (val raw = json.opt(name)) {
            is String -> raw
            is Number -> {
                val d = raw.toDouble()
                if (d == d.toLong().toDouble()) d.toLong().toString() else raw.toString()
            }
            else -> raw?.toString() ?: ""
        }
    }

    fun parseBinding(json: JSONObject?): KitBinding {
        if (json == null) return KitBinding.Space(0)
        return when (str(json, "kind")) {
            "channels-door" -> KitBinding.ChannelsDoor
            "kart-board" -> KitBinding.KartBoard
            else -> KitBinding.Space(long(json, "space").toInt())
        }
    }

    fun parseLabel(json: JSONObject?): KitLabel {
        if (json == null) {
            return KitLabel(emptyList(), emptyList(), "", "", "", "")
        }
        val does = mutableListOf<String>()
        json.optJSONArray("does")?.let { array ->
            for (i in 0 until array.length()) {
                array.optString(i).takeIf { it.isNotBlank() }?.let { does += it }
            }
        }
        val permissions = mutableListOf<KitPermission>()
        json.optJSONArray("permissions")?.let { array ->
            for (i in 0 until array.length()) {
                val row = array.optJSONObject(i) ?: continue
                permissions += KitPermission(
                    name = str(row, "name"),
                    forText = str(row, "for"),
                )
            }
        }
        return KitLabel(
            does = does,
            permissions = permissions,
            talks = str(json, "talks"),
            keeps = str(json, "keeps"),
            updates = str(json, "updates"),
            uninstall = str(json, "uninstall"),
        )
    }

    /** One kit as the shelf answers it. The price and the
     *  tier words ride exactly as written. */
    fun parseKit(json: JSONObject): WallKit = WallKit(
        id = str(json, "id"),
        name = str(json, "name"),
        oneWord = str(json, "one_word", "oneWord"),
        sigil = str(json, "sigil"),
        version = asWritten(json, "version"),
        maker = str(json, "maker"),
        tier = str(json, "tier"),
        tierWords = str(json, "tier_words", "tierWords"),
        open = json.optBoolean("open"),
        price = asWritten(json, "price"),
        binding = parseBinding(json.optJSONObject("binding")),
        label = parseLabel(json.optJSONObject("label")),
        publishedAt = long(json, "published_at", "publishedAt"),
        fingerprint = str(json, "fingerprint"),
    )

    private fun kitsIn(array: JSONArray?): List<WallKit> {
        if (array == null) return emptyList()
        return (0 until array.length()).mapNotNull { index ->
            array.optJSONObject(index)?.let { parseKit(it) }
        }
    }

    /** The installed ids in an answer: {"installed":[...]} —
     *  the shape of the shelf answer and of both act answers. */
    fun parseInstalled(root: JSONObject): Set<String> {
        val ids = linkedSetOf<String>()
        root.optJSONArray("installed")?.let { array ->
            for (i in 0 until array.length()) {
                array.optString(i).takeIf { it.isNotBlank() }?.let { ids += it }
            }
        }
        return ids
    }

    /** The shelf answer: {kits, installed, index_hash}. */
    fun parseWall(root: JSONObject): WallShelf = WallShelf(
        kits = kitsIn(root.optJSONArray("kits")),
        installed = parseInstalled(root),
        indexHash = str(root, "index_hash", "indexHash"),
    )

    /** The install body, exactly as the Core takes it. */
    fun buildInstallBody(kit: String): JSONObject = JSONObject().put("kit", kit)

    /** The remove body, exactly as the Core takes it. */
    fun buildRemoveBody(kit: String): JSONObject = JSONObject().put("kit", kit)

    // ---- Kingdom Kart ----

    /** One standings row, defensively: "name" then "kart";
     *  "points" then "score". */
    fun parseStanding(json: JSONObject): KartStanding {
        val name = str(json, "name").ifBlank { str(json, "kart") }
        val points = asWritten(json, "points").ifBlank { asWritten(json, "score") }
        return KartStanding(
            name = name.ifBlank { null },
            points = points.ifBlank { null },
        )
    }

    private fun standingsIn(array: JSONArray?): List<KartStanding> {
        if (array == null) return emptyList()
        return (0 until array.length()).mapNotNull { index ->
            array.optJSONObject(index)?.let { parseStanding(it) }
        }
    }

    /** A night's winner: a name as written, or a row object
     *  carrying one ("name" then "kart"); null when none. */
    private fun winnerOf(json: JSONObject): String? {
        if (json.isNull("winner")) return null
        return when (val raw = json.opt("winner")) {
            is String -> raw.ifBlank { null }
            is JSONObject -> str(raw, "name").ifBlank { str(raw, "kart") }.ifBlank { null }
            else -> null
        }
    }

    fun parseNight(json: JSONObject): KartNight = KartNight(
        date = str(json, "date"),
        id = str(json, "id"),
        raceCount = long(json, "race_count", "raceCount"),
        standings = standingsIn(json.optJSONArray("standings")),
        winner = winnerOf(json),
    )

    /**
     * The Kart board answer. The `unlit` sentence is checked
     * FIRST: a node with no board answers with that sentence
     * whole, and it stands as the face.
     */
    fun parseKart(root: JSONObject): KartAnswer {
        if (!root.isNull("unlit")) {
            val sentence = root.optString("unlit")
            if (sentence.isNotBlank()) return KartAnswer.Unlit(sentence)
        }
        val nights = mutableListOf<KartNight>()
        root.optJSONArray("nights")?.let { array ->
            for (i in 0 until array.length()) {
                array.optJSONObject(i)?.let { nights += parseNight(it) }
            }
        }
        val tracks = mutableListOf<String>()
        root.optJSONObject("tracks")?.let { obj ->
            val keys = obj.keys()
            while (keys.hasNext()) tracks += keys.next()
        }
        return KartAnswer.Board(nights = nights, trackNames = tracks)
    }
}
