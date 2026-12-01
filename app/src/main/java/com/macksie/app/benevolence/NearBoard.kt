package com.macksie.app.benevolence

import com.macksie.app.nav.GeoPoint
import com.macksie.app.nav.PlaceHit
import kotlin.math.floor

/**
 * One region pack this phone carries (BENEVOLENCE.md §4.5):
 * its id on the phone's own shelf, and the name its manifest
 * speaks. A road we cannot name cannot be spoken of, so a
 * pack whose manifest name is blank never becomes one of
 * these.
 */
data class CarriedRoad(val packId: String, val packName: String)

/**
 * A standing board place resolved onto a carried road: the
 * name of the pack that resolved it, and the one point the
 * pack's own index answers for it. Held by the Hearthstone
 * as a map from the board's place name to this.
 */
data class NearPlace(val packName: String, val point: GeoPoint)

/**
 * THE NEAR BOARD (BENEVOLENCE.md §4.5 + §7-B4): the room
 * made to *feel* near, with no new Core state at all. The
 * suggestion is computed here, in the app, from the member's
 * own packs; the presence line reads the Bloom's aggregate
 * shape when it exists and shows nothing until it can.
 *
 * The Sentry law binds absolutely (§4.5): Benevolence never
 * reads, requests, or stores any member's location. The
 * geography here is the member's own map packs — files the
 * member chose to carry — and the presence is the Bloom's
 * published aggregate, a count of flowers the Bloom itself
 * only ever shows when at least three members have walked
 * a cell. No member's position is ever the datum.
 */
object NearBoard {

    /** §4.5's presence shape, whole: a k≥3 aggregate spoken
     *  as "a few", or nothing at all. */
    const val MEMBERS_ABOUT_WORDS = "Members about: a few."

    /**
     * The Bloom road's own widest look: the Core's bloom
     * refuses any radius past ten kilometres (NEAR_MAX_RADIUS_M
     * in the Core's game code — "the Field shows at most ten
     * kilometres"), so the Near Board asks for exactly that
     * and no more. This is the Bloom's number, not an
     * invented one.
     */
    const val BLOOM_LOOK_M = 10_000.0

    /**
     * The populated-place kind ladder: the OSM place kinds
     * as they stand in the packs' places.tsv, best first.
     * Only a populated place can hold a board; kinds outside
     * the ladder (road, building, restaurant, county, state…)
     * NEVER resolve a board place, however exact the name.
     */
    private val KIND_LADDER: List<String> = listOf(
        "city", "town",
        "village",
        "hamlet",
        "suburb",
        "neighbourhood",
        "quarter",
        "isolated_dwelling",
    )

    private fun kindRank(kind: String): Int? =
        KIND_LADDER.indexOf(kind.trim().lowercase()).takeIf { it >= 0 }

    /** The Bloom cell a point stands in, at the packs' own
     *  grain: a thousandth of a degree on each axis. */
    private fun cellOf(lat: Double, lon: Double): Pair<Long, Long> =
        floor(lat * 1000).toLong() to floor(lon * 1000).toLong()

    /**
     * Resolve a board's place name to the one point a pack
     * answers for it, or null. Pure, no IO.
     *
     * The rules, in order: keep only hits whose name folds
     * exactly to [placeName] (trim + lowercase — a prefix or
     * a longer name is a different place) AND whose kind
     * stands in the ladder; take the best (lowest) rank among
     * the survivors; dedupe those by Bloom cell; return the
     * point iff exactly ONE distinct point survives.
     * Ambiguity reads as absence — the Bloom's own ethic:
     * two towns of one name in one pack is no answer at all.
     */
    fun resolvePlace(hits: List<PlaceHit>, placeName: String): GeoPoint? {
        val wanted = placeName.trim().lowercase()
        if (wanted.isEmpty()) return null
        val ranked = hits.mapNotNull { hit ->
            if (hit.name.trim().lowercase() != wanted) return@mapNotNull null
            val rank = kindRank(hit.kind) ?: return@mapNotNull null
            rank to hit
        }
        if (ranked.isEmpty()) return null
        val best = ranked.minOf { it.first }
        val byCell = LinkedHashMap<Pair<Long, Long>, PlaceHit>()
        for ((rank, hit) in ranked) {
            if (rank != best) continue
            byCell.putIfAbsent(cellOf(hit.lat, hit.lon), hit)
        }
        if (byCell.size != 1) return null
        val hit = byCell.values.single()
        return GeoPoint(hit.lat, hit.lon)
    }

    /** §4.5's suggestion sentence, whole: the Road suggests;
     *  the member decides. Joining stays the self-declared
     *  act of §4.1 — this sentence only points at the door. */
    fun suggestionWords(packName: String, place: String): String =
        "You carry the $packName road. $place's board is on it — stand there?"

    /**
     * The Bloom's aggregate, read at the Near Board's grain:
     * the Bloom only ever publishes a flower for a cell at
     * least three members have walked, so a single flower IS
     * the k≥3 fact. One or more flowers — members are about.
     * None — the Bloom answers absence, and the board shows
     * nothing.
     */
    fun membersAbout(flowerCount: Int): Boolean = flowerCount >= 1
}
