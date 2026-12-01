package com.macksie.app.game

import java.security.MessageDigest
import kotlin.math.asin
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.floor
import kotlin.math.sin
import kotlin.math.sqrt

/**
 * The Field's pure machinery (GPS-GAME.md): the same geometry
 * the Core keeps, spoken identically on the phone — haversine,
 * bearing, the Bloom's cell and token shapes, and the dwell
 * stopwatch a stone asks for. No Android in here; every line
 * is unit-tested.
 */
object GameMath {

    /** Great-circle distance in metres (the Core's haversine). */
    fun haversineM(lat1: Double, lon1: Double, lat2: Double, lon2: Double): Double {
        val r = 6_371_000.0
        val p1 = Math.toRadians(lat1)
        val p2 = Math.toRadians(lat2)
        val dp = Math.toRadians(lat2 - lat1)
        val dl = Math.toRadians(lon2 - lon1)
        val a = sin(dp / 2).pow(2) + cos(p1) * cos(p2) * sin(dl / 2).pow(2)
        return 2.0 * r * asin(sqrt(a))
    }

    /** Initial bearing, degrees clockwise from north, 0..360. */
    fun bearingDeg(lat1: Double, lon1: Double, lat2: Double, lon2: Double): Double {
        val p1 = Math.toRadians(lat1)
        val p2 = Math.toRadians(lat2)
        val dl = Math.toRadians(lon2 - lon1)
        val y = sin(dl) * cos(p2)
        val x = cos(p1) * sin(p2) - sin(p1) * cos(p2) * cos(dl)
        return (Math.toDegrees(atan2(y, x)) + 360.0) % 360.0
    }

    private fun Double.pow(n: Int): Double = Math.pow(this, n.toDouble())

    /** The Bloom's cell for a place: degrees floored to
     *  thousandths (~100 m), computed on the device — the Core
     *  never sees a finer place than the cell. */
    fun cellOf(lat: Double, lon: Double): Pair<Long, Long> =
        floor(lat * 1000.0).toLong() to floor(lon * 1000.0).toLong()

    /** The cell's centre, where its flower stands. */
    fun cellCenter(cell: Pair<Long, Long>): Pair<Double, Double> =
        (cell.first + 0.5) / 1000.0 to (cell.second + 0.5) / 1000.0

    fun sha256Hex(text: String): String {
        val digest = MessageDigest.getInstance("SHA-256").digest(text.toByteArray(Charsets.UTF_8))
        return digest.joinToString("") { "%02x".format(it) }
    }

    /** The Bloom token for one cell: the phone's Bloom secret
     *  hashed with the cell. The same phone in the same cell is
     *  the same token forever — one walker can never bloom a
     *  cell alone; three members passing once each can. */
    fun bloomToken(secret: String, cell: Pair<Long, Long>): String =
        sha256Hex("$secret:${cell.first},${cell.second}")
}

/**
 * The dwell stopwatch (GPS-GAME.md §1): a stone may be planted
 * only after the member has stood at the spot — within
 * [DWELL_RADIUS_M] of the anchor — for [DWELL_MS]. Wandering
 * off moves the anchor and restarts the stand. Fed fixes; asks
 * nothing of the platform.
 */
class DwellTracker {
    private var anchorLat: Double? = null
    private var anchorLon: Double? = null
    private var sinceMs: Long = 0L

    var standing: Boolean = false
        private set

    fun feed(lat: Double, lon: Double, atMs: Long) {
        val aLat = anchorLat
        val aLon = anchorLon
        if (aLat == null || aLon == null ||
            GameMath.haversineM(aLat, aLon, lat, lon) > DWELL_RADIUS_M
        ) {
            anchorLat = lat
            anchorLon = lon
            sinceMs = atMs
        }
        standing = atMs - sinceMs >= DWELL_MS
    }

    /** 0f..1f of the stand completed at [atMs]. */
    fun progress(atMs: Long): Float {
        if (anchorLat == null) return 0f
        return ((atMs - sinceMs).toFloat() / DWELL_MS).coerceIn(0f, 1f)
    }

    /** Whole seconds stood at the anchor at [atMs] — the claim
     *  the plant carries to the Core. */
    fun dwellSeconds(atMs: Long): Long =
        if (anchorLat == null) 0L else ((atMs - sinceMs) / 1000L).coerceAtLeast(0L)

    fun reset() {
        anchorLat = null
        anchorLon = null
        sinceMs = 0L
        standing = false
    }

    companion object {
        const val DWELL_MS: Long = 180_000L
        const val DWELL_RADIUS_M: Double = 25.0
    }
}
