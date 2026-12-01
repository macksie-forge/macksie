package com.macksie.app.nav

import java.io.File

/**
 * A pack's search index, read whole into memory: every named
 * place and road the extract knew (name, kind, point). Search
 * is the Core index's own ranking, kept in step with it — an
 * exact name first, then a name the query starts, then names
 * whose words the query's words start, then containment — and
 * the member's own position orders equals by closeness, since
 * every town has a Main Street and the member means theirs.
 */
class PlaceIndex private constructor(private val places: List<Entry>) {

    data class Entry(
        val name: String,
        val kind: String,
        val lat: Double,
        val lon: Double,
        val lower: String,
    )

    val size: Int get() = places.size

    fun search(query: String, near: GeoPoint?, limit: Int = 10): List<PlaceHit> =
        PlaceSearch.search(places, query, near, limit)

    companion object {
        /** Load a pack's places.tsv. A torn line is skipped,
         *  never fatal — the index is a built artifact. */
        fun load(file: File): PlaceIndex {
            val entries = ArrayList<Entry>()
            file.bufferedReader().useLines { lines ->
                for (line in lines) {
                    val fields = line.split('\t')
                    if (fields.size < 4) continue
                    val name = fields[0].trim()
                    val lat = fields[2].trim().toDoubleOrNull() ?: continue
                    val lon = fields[3].trim().toDoubleOrNull() ?: continue
                    if (name.isEmpty()) continue
                    entries.add(
                        Entry(
                            name = name,
                            kind = fields[1].trim().ifEmpty { "place" },
                            lat = lat,
                            lon = lon,
                            lower = name.lowercase(),
                        ),
                    )
                }
            }
            return PlaceIndex(entries)
        }
    }
}

/** The ranking itself, pure over the entries — the tests hold
 *  it to the Core's standard. */
object PlaceSearch {

    fun search(
        places: List<PlaceIndex.Entry>,
        query: String,
        near: GeoPoint?,
        limit: Int,
    ): List<PlaceHit> {
        val q = query.trim().lowercase()
        if (q.isEmpty() || limit == 0) return emptyList()
        val tokens = q.split(Regex("\\s+"))
        data class Scored(val rank: Int, val distance: Double, val entry: PlaceIndex.Entry)
        val scored = ArrayList<Scored>()
        for (entry in places) {
            val rank = matchRank(entry.lower, q, tokens) ?: continue
            val distance = near?.let {
                NavMath.haversineM(it, GeoPoint(entry.lat, entry.lon))
            } ?: Double.POSITIVE_INFINITY
            scored.add(Scored(rank, distance, entry))
        }
        scored.sortWith(compareBy({ it.rank }, { it.distance }, { it.entry.name }))
        return scored.take(limit).map { s ->
            PlaceHit(
                name = s.entry.name,
                kind = s.entry.kind,
                lat = s.entry.lat,
                lon = s.entry.lon,
                distanceM = if (s.distance.isFinite()) s.distance else null,
            )
        }
    }

    /** How well a name answers, best first — the Core's ladder. */
    fun matchRank(nameLower: String, queryLower: String, tokens: List<String>): Int? {
        if (nameLower == queryLower) return 0
        if (nameLower.startsWith(queryLower)) return 1
        val words = nameLower.split(Regex("\\s+"))
        if (tokens.all { token -> words.any { it.startsWith(token) } }) return 2
        if (nameLower.contains(queryLower)) return 3
        if (tokens.all { nameLower.contains(it) }) return 4
        return null
    }
}
