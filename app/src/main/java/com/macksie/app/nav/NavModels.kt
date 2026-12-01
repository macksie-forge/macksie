package com.macksie.app.nav

import kotlin.math.asin
import kotlin.math.cos
import kotlin.math.sin
import kotlin.math.sqrt

/** A point on the Earth, in the road's own tongue. */
data class GeoPoint(val lat: Double, val lon: Double)

/** One GPS fix, as the road sees it. */
data class Fix(
    val at: GeoPoint,
    val speedKmh: Double?,
    val accuracyM: Double,
    val atMillis: Long,
)

/** A region pack as the home node's shelf describes it. */
data class PackInfo(
    val id: String,
    val name: String,
    val sizeBytes: Long,
    val builtAtSeconds: Long,
    val profiles: List<String>,
    val placesIndexed: Int,
)

/** One answer from a pack's search index. */
data class PlaceHit(
    val name: String,
    val kind: String,
    val lat: Double,
    val lon: Double,
    val distanceM: Double?,
)

/** One spoken step of a route. */
data class NavStep(
    val words: String,
    val name: String,
    val distanceM: Double,
    val at: GeoPoint,
    /** Distance along the route where this maneuver happens. */
    val alongM: Double,
)

/** One road segment's stretch of a route: the GraphHopper edge
 *  id and the distance-along span it covers. Traffic speaks in
 *  these ids — the phone and the node share the pack's graph,
 *  so an id here is an id there. */
data class EdgeStretch(
    val edgeId: Int,
    val fromM: Double,
    val toM: Double,
    /** The graph's own time for this stretch, when it answered. */
    val graphTimeS: Double?,
    /** The road's posted/free speed from the graph, km/h, when known. */
    val freeSpeedKmh: Double?,
) {
    val lengthM: Double get() = toM - fromM
}

/** A whole route, computed on the phone from the pack's graph:
 *  the line, the spoken steps, and the segment stretches. */
data class NavRoute(
    val distanceM: Double,
    val durationS: Double,
    val points: List<GeoPoint>,
    /** Cumulative distance at each point (same size as points). */
    val cumulativeM: List<Double>,
    val steps: List<NavStep>,
    val edges: List<EdgeStretch>,
) {
    /** The segment under a distance along the route, if any. */
    fun edgeAt(alongM: Double): EdgeStretch? =
        edges.firstOrNull { alongM >= it.fromM && alongM < it.toM }
            ?: edges.lastOrNull()?.takeIf { alongM >= it.fromM }
}

/** One live-traffic reading for a segment: the median speed of
 *  at least three distinct trips, or nothing at all. */
data class TrafficSegment(
    val edgeId: Int,
    val speedKmh: Int,
    val probes: Int,
)

/**
 * One region ask at the founder's bench, as the asker sees
 * it: what was asked for, and whether the shelf has answered.
 * The status word is the Core's own — "waiting" or "built".
 */
data class RegionRequest(
    val id: String,
    val region: String,
    val note: String,
    val createdAtSeconds: Long,
    val status: String,
) {
    val built: Boolean get() = status == "built"

    companion object {
        fun fromJson(entry: org.json.JSONObject): RegionRequest? {
            val id = entry.optString("id").takeIf { it.isNotBlank() } ?: return null
            val region = entry.optString("region").takeIf { it.isNotBlank() } ?: return null
            return RegionRequest(
                id = id,
                region = region,
                note = entry.optString("note"),
                createdAtSeconds = entry.optLong("created_at"),
                status = entry.optString("status").ifBlank { "waiting" },
            )
        }

        fun parseList(root: org.json.JSONObject): List<RegionRequest> {
            val requests = root.optJSONArray("requests") ?: return emptyList()
            return (0 until requests.length()).mapNotNull { index ->
                requests.optJSONObject(index)?.let { fromJson(it) }
            }
        }
    }
}

/** One anonymous movement probe, exactly as it rides the open
 *  channel: a segment, a speed, a five-minute bucket, and the
 *  trip's salt hash. There is no field here that could hold a
 *  name, a token, or a place — that is the design, not luck. */
data class Probe(
    val edgeId: Int,
    val speedKmh: Int,
    val bucket: Long,
    val salt: String,
)

/** The road's small mathematics — pure, so the tests can hold
 *  them to the same standard as the Core's. */
object NavMath {

    /** Five minutes, the probe bucket and the Core's window unit. */
    const val BUCKET_SECONDS: Long = 300

    /** Probes never speak for the first or last stretch of a
     *  trip: the road learns how a segment moves, never where
     *  a drive began or ended. */
    const val TRIM_M: Double = 400.0

    fun haversineM(a: GeoPoint, b: GeoPoint): Double {
        val lat1 = Math.toRadians(a.lat)
        val lat2 = Math.toRadians(b.lat)
        val dLat = lat2 - lat1
        val dLon = Math.toRadians(b.lon - a.lon)
        val h = sin(dLat / 2) * sin(dLat / 2) +
            cos(lat1) * cos(lat2) * sin(dLon / 2) * sin(dLon / 2)
        return 2.0 * 6_371_000.0 * asin(sqrt(h))
    }

    /** Distance from a point to a segment of the road's line. */
    fun pointToSegmentM(p: GeoPoint, a: GeoPoint, b: GeoPoint): Double {
        val cosLat = cos(Math.toRadians(p.lat)).coerceAtLeast(0.2)
        val ax = (a.lon - p.lon) * cosLat
        val ay = a.lat - p.lat
        val bx = (b.lon - p.lon) * cosLat
        val by = b.lat - p.lat
        val dx = bx - ax
        val dy = by - ay
        val lenSq = dx * dx + dy * dy
        val t = if (lenSq == 0.0) 0.0 else
            (((-ax) * dx + (-ay) * dy) / lenSq).coerceIn(0.0, 1.0)
        val px = ax + t * dx
        val py = ay + t * dy
        // One degree of latitude ≈ 111,195 m; longitude scaled above.
        return sqrt(px * px + py * py) * 111_195.0
    }

    /** Speeds ride in 5 km/h steps: fine enough to know a road
     *  is crawling, too coarse to fingerprint a driver. */
    fun quantizeSpeedKmh(kmh: Double): Int =
        (kmh / 5.0).toInt().coerceIn(0, 50) * 5

    /** The trim law, in one place so it cannot drift: a probe
     *  may speak only from the middle of a trip. */
    fun probeAllowed(alongM: Double, totalM: Double): Boolean =
        alongM >= TRIM_M && (totalM - alongM) >= TRIM_M

    /** A driver's distances: feet while close, miles beyond. */
    fun formatDist(m: Double): String {
        val feet = m * 3.28084
        return if (feet < 1_000) {
            "${(feet / 10).toInt() * 10} ft"
        } else {
            val miles = m / 1609.34
            if (miles < 10) String.format(java.util.Locale.US, "%.1f mi", miles)
            else "${kotlin.math.round(miles).toInt()} mi"
        }
    }

    /** A driver's durations: minutes, then hours and minutes. */
    fun formatDuration(totalSeconds: Double): String {
        val minutes = (totalSeconds / 60).toInt()
        return if (minutes < 60) "$minutes min"
        else "${minutes / 60} hr ${minutes % 60} min"
    }
}
