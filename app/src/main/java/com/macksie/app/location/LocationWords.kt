package com.macksie.app.location

import kotlin.math.asin
import kotlin.math.cos
import kotlin.math.pow
import kotlin.math.sin
import kotlin.math.sqrt

/**
 * What the Sentry IS today, said in words on every face that
 * presents it: canon calls Sentry the camera node, but the
 * camera is not built — what stands is location sharing, and
 * the faces say so (the audit's ruling). Behaviour is
 * unchanged by the words.
 */
const val SENTRY_SHARING_SENTENCE =
    "This room is location sharing. Sentry's camera is not built yet — " +
        "nothing here watches or records pictures. This room only shares " +
        "where your phone is, with your circle, while your switch is on."

/**
 * The Sentry's plain words and plain sums: how long ago a fix
 * was, and how far one place is from another. Pure functions —
 * the room speaks them, the tests pin them.
 */

/** "just now", "12 min ago", "3 h ago", "2 d ago" — a fix's age,
 *  said the way a person says it. Future fixes (a clock adrift)
 *  read as "just now": the Sentry does not accuse. */
fun ageWords(atSeconds: Long, nowSeconds: Long): String {
    val seconds = (nowSeconds - atSeconds).coerceAtLeast(0)
    return when {
        seconds < 90 -> "just now"
        seconds < 3600 -> "${seconds / 60} min ago"
        seconds < 86_400 -> "${seconds / 3600} h ago"
        else -> "${seconds / 86_400} d ago"
    }
}

/** The great-circle distance between two fixes, in metres
 *  (haversine — honest at every distance this house will meet). */
fun distanceMeters(aLat: Double, aLon: Double, bLat: Double, bLon: Double): Double {
    val earthRadiusM = 6_371_000.0
    val dLat = Math.toRadians(bLat - aLat)
    val dLon = Math.toRadians(bLon - aLon)
    val lat1 = Math.toRadians(aLat)
    val lat2 = Math.toRadians(bLat)
    val h = sin(dLat / 2).pow(2) + cos(lat1) * cos(lat2) * sin(dLon / 2).pow(2)
    return 2 * earthRadiusM * asin(sqrt(h).coerceAtMost(1.0))
}

/** A distance said plainly: "about 340 m", "about 1.2 km",
 *  "about 26 km". */
fun distanceWords(meters: Double): String = when {
    meters < 1000 -> "about ${meters.toInt()} m"
    meters < 10_000 -> "about ${(Math.round(meters / 100.0) / 10.0)} km"
    else -> "about ${Math.round(meters / 1000.0)} km"
}

/** An accuracy said plainly: "within about 20 m". A fix with no
 *  accuracy worth the name (0 from a coarse provider) still gets
 *  honest words. */
fun accuracyWords(accuracyM: Double): String = when {
    accuracyM < 1 -> "within a few metres, as the phone tells it"
    accuracyM < 1000 -> "within about ${accuracyM.toInt()} m"
    else -> "within about ${(Math.round(accuracyM / 100.0) / 10.0)} km"
}
