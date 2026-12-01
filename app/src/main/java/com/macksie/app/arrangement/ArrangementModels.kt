package com.macksie.app.arrangement

import org.json.JSONObject

/**
 * THE ARRANGEMENT (Modules Plan Wave 1, the Android drawing
 * half): the member's layout file, as the Core's arrangement
 * roads carry it (core/src/routes/arrangement.rs; the same
 * file /accounts/me carries as its arrangement jewel).
 *
 *  GET /api/v1/arrangement -> {arrangement: {version: 1,
 *      spaces: {"<n>": {kit?, quiet, pinned}}, devices: {}}}
 *
 * Only spaces that differ from the house set stand in the
 * map. An entry's kit is a kit id hung in the space; quiet
 * draws the space quieter; pinned gathers the space into
 * the member's pinned row. Spaces 22 (Dù's post) and 33
 * (the Centre) are the fixed frame: the Core never hangs,
 * quiets, or pins them, and the drawing below never does
 * either, whatever a file says.
 *
 * This lane DRAWS the arrangement only. Arranging — hanging,
 * quieting, pinning — is made at the desktop's "Arrange my
 * butterfly" door for now, and the faces say so in words.
 * Parsed null-tolerantly, house style, in the desktop face's
 * own shaping discipline (linux-app faces.js arrangementView,
 * which is wire-proven against these roads).
 */

/** One space's entry in the arrangement: what hangs there,
 *  and how the space stands. An entry with nothing set is
 *  the house default and never stands in the file. */
data class ArrangementEntry(
    val kit: String? = null,
    val quiet: Boolean = false,
    val pinned: Boolean = false,
) {
    val isDefault: Boolean get() = kit == null && !quiet && !pinned
}

/** The member's whole arrangement. [devices] rides the file
 *  whole (per-device copies are the tinker drawer's business);
 *  the drawing reads [spaces] only. */
data class Arrangement(
    val version: Int = VERSION,
    val spaces: Map<Int, ArrangementEntry> = emptyMap(),
    val devices: JSONObject = JSONObject(),
) {
    /** One space's entry, or the house default. */
    fun entry(space: Int): ArrangementEntry = spaces[space] ?: ArrangementEntry()

    companion object {
        const val VERSION = 1

        /** The house set: no arrangement, or an empty file —
         *  the butterfly draws exactly as it always has. */
        val HOUSE = Arrangement()
    }
}

/** One space as the drawing reads it: the canonical name and
 *  line (which never change), the arrangement laid over them,
 *  and — when a kit hangs — the kit's name standing beside the
 *  space's own name, with the home room kept as the stack's
 *  first card, one hand-flip behind. */
data class ResolvedSpace(
    val n: Int,
    val name: String,
    val line: String,
    val kitId: String? = null,
    val kitName: String? = null,
    val quiet: Boolean = false,
    val pinned: Boolean = false,
    val centre: Boolean = false,
) {
    /** The home room's name: the space's own canonical name,
     *  standing whenever a kit hangs in front of it. */
    val homeName: String get() = name
}

/** The arrangement laid over the canonical table. Pure: the
 *  caller supplies the canonical (name, line) for every space
 *  and the kit directory (kit id -> the kit's name, from the
 *  Wall shelf). An unknown kit id hangs nothing — the space
 *  keeps its quiet and its pin and shows its home room, the
 *  desktop's own discipline. */
object ArrangementResolve {

    /** Spaces the fixed frame protects: Dù's post and the
     *  Centre are returned untouched, exactly as the house
     *  set draws them. */
    val FRAME_SPACES: Set<Int> = setOf(22, 33)

    fun resolve(
        arrangement: Arrangement,
        canonical: Map<Int, Pair<String, String>>,
        kitNames: Map<String, String>,
    ): List<ResolvedSpace> =
        (1..33).map { n ->
            val (name, line) = canonical[n] ?: ("" to "")
            val base = ResolvedSpace(n = n, name = name, line = line, centre = n == 33)
            if (n in FRAME_SPACES) return@map base
            val entry = arrangement.entry(n)
            if (entry.isDefault) return@map base
            val kitName = entry.kit?.let { kitNames[it] }
            base.copy(
                kitId = if (kitName != null) entry.kit else null,
                kitName = kitName,
                quiet = entry.quiet,
                pinned = entry.pinned,
            )
        }

    /** The pinned row: the resolved spaces that wear the
     *  accent, in butterfly order — the member's own pins,
     *  never a computed ranking. The Centre never stands in
     *  the row. */
    fun pinnedRow(resolved: List<ResolvedSpace>): List<ResolvedSpace> =
        resolved.filter { it.pinned && !it.centre }
}

/** The arrangement wire: shaping a Core answer into the one
 *  shape the faces read. Unknown spaces and malformed
 *  entries are dropped, never guessed at. */
object ArrangementWire {

    /** Parse a GET /api/v1/arrangement answer ({arrangement:
     *  {...}}) or a bare arrangement object. */
    fun parse(answer: JSONObject): Arrangement {
        val raw = answer.optJSONObject("arrangement") ?: answer
        val spacesJson = raw.optJSONObject("spaces") ?: JSONObject()
        val spaces = mutableMapOf<Int, ArrangementEntry>()
        val keys = spacesJson.keys()
        while (keys.hasNext()) {
            val key = keys.next()
            val n = key.toIntOrNull() ?: continue
            if (n !in 1..33) continue
            val entryJson = spacesJson.optJSONObject(key) ?: continue
            val kit = entryJson.optString("kit").ifBlank { null }
            val entry = ArrangementEntry(
                kit = kit,
                quiet = entryJson.optBoolean("quiet", false),
                pinned = entryJson.optBoolean("pinned", false),
            )
            if (!entry.isDefault) spaces[n] = entry
        }
        return Arrangement(
            version = raw.optInt("version", Arrangement.VERSION),
            spaces = spaces,
            devices = raw.optJSONObject("devices") ?: JSONObject(),
        )
    }
}

/** Plain words for the arrangement, standing on the faces.
 *  Pure, so the suites can hold every sentence. */
object ArrangementWords {

    /** The one plain sentence over a space with a kit hung:
     *  the kit stands in front, the home room is the stack's
     *  first card, one hand-flip behind — nothing rotates on
     *  its own, ever. */
    fun hungLine(kitName: String): String =
        "Hangs here: $kitName. The home room is one flip behind — nothing here turns on its own."

    /** Said of a quiet space, in words: quieter, still there,
     *  still opens. */
    const val QUIET_LINE =
        "Quiet — this space sits quieter on your butterfly. Its name is still here, and it still opens."

    /** Said of a pinned space, in words. */
    const val PINNED_LINE =
        "Pinned — this space wears your accent and stands in your pinned row, at thumb height."

    /** The pinned row's own label, in words. */
    const val PINNED_ROW_LABEL = "YOUR ROW — PINNED SPACES"

    /** The honest line for the phone's settings surface (the
     *  Centre): arranging is the desktop's door for now, and
     *  this phone draws the same arrangement. */
    const val MADE_ON_DESKTOP_LINE =
        "Your butterfly's arrangement — the kits hung in spaces, the quiet spaces, " +
            "your pinned row — is made on the desktop, under \u201CArrange my butterfly\u201D. " +
            "This phone draws the same arrangement."

    /** The list view's switch label for the butterfly. */
    const val VIEW_BUTTERFLY = "BUTTERFLY"

    /** The list view's switch label for the list. */
    const val VIEW_LIST = "LIST OF ROOMS"

    /** The list view's head sentence: the same rooms, in
     *  words, for anyone who would rather read than tap
     *  hexagons. */
    const val LIST_INTRO =
        "The same 33 rooms, in words. Every row opens its room exactly as the butterfly does."
}
