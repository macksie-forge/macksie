package com.macksie.app.nav

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The guidance machine, walked down a synthetic road: it
 * speaks as maneuvers near, re-routes only on two honest
 * strikes, refuses a doubled fix, arrives once, and salts
 * its probes.
 */
class GuidanceEngineTest {

    private fun road(
        stepWords: List<Pair<Double, String>> = listOf(
            0.0 to "Head east on Main Street",
            950.0 to "Turn left onto Oak Avenue",
            1_900.0 to "Arrive at the store",
        ),
    ): NavRoute {
        val points = (0..20).map { GeoPoint(30.0, -86.0 + it * 0.001) }
        val cumulative = ArrayList<Double>()
        var total = 0.0
        for (i in points.indices) {
            if (i > 0) total += NavMath.haversineM(points[i - 1], points[i])
            cumulative.add(total)
        }
        return NavRoute(
            distanceM = total,
            durationS = 300.0,
            points = points,
            cumulativeM = cumulative,
            steps = stepWords.map { (along, words) ->
                NavStep(words = words, name = "Main Street", distanceM = 0.0, at = points[0], alongM = along)
            },
            edges = listOf(EdgeStretch(edgeId = 7, fromM = 0.0, toM = total, graphTimeS = 300.0, freeSpeedKmh = 50.0)),
        )
    }

    private fun fixAt(point: GeoPoint, atMillis: Long, speedKmh: Double? = 50.0) =
        Fix(at = point, speedKmh = speedKmh, accuracyM = 10.0, atMillis = atMillis)

    @Test
    fun beginSpeaksTheFirstStep() {
        val engine = GuidanceEngine(road(), GeoPoint(30.0, -85.98), "Store", "salt", trafficOn = false)
        val effects = engine.begin(0L)
        assertEquals(listOf(GuidanceEffect.Speak("Head east on Main Street")), effects)
    }

    @Test
    fun aDoubledFixNeverCountsTwice() {
        val route = road()
        val engine = GuidanceEngine(route, route.points.last(), "Store", "salt", trafficOn = false)
        engine.begin(0L)
        // One honest step east.
        engine.onFix(fixAt(route.points[1], 1_000L), 1_000L)
        // Off the line, ~200 m north — strike one.
        val offLine = GeoPoint(30.002, -85.999)
        val first = engine.onFix(fixAt(offLine, 2_000L), 2_000L)
        assertTrue(first.none { it is GuidanceEffect.Reroute })
        // The SAME fix again (the service's listener echoing
        // the room's): refused at the door, still one strike.
        val echo = engine.onFix(fixAt(offLine, 2_000L), 2_000L)
        assertTrue(echo.isEmpty())
        // A second, distinct off-line fix: the road re-draws.
        val second = engine.onFix(fixAt(offLine, 3_000L), 3_000L)
        assertTrue(second.any { it is GuidanceEffect.Reroute })
        assertTrue(second.any { it == GuidanceEffect.Speak("Re-routing") })
    }

    @Test
    fun maneuversAreAnnouncedOnceAsTheyNear() {
        val route = road()
        val engine = GuidanceEngine(route, route.points.last(), "Store", "salt", trafficOn = false)
        engine.begin(0L)
        var heard: List<GuidanceEffect> = emptyList()
        // Walk east; the Oak Avenue turn should be announced
        // once, from within 320 m, and never repeated.
        for (i in 1..12) {
            val effects = engine.onFix(fixAt(route.points[i], i * 1_000L), i * 1_000L)
            heard = heard + effects
        }
        val announcements = heard.filterIsInstance<GuidanceEffect.Speak>()
            .filter { it.words.contains("Oak Avenue") }
        assertEquals(1, announcements.size)
        assertTrue(announcements[0].words.startsWith("In "))
    }

    @Test
    fun arrivalSpeaksOnceAndEndsTheMachine() {
        val route = road()
        val engine = GuidanceEngine(route, route.points.last(), "Store", "salt", trafficOn = false)
        engine.begin(0L)
        val effects = engine.onFix(fixAt(route.points.last(), 5_000L), 5_000L)
        assertTrue(effects.any { it == GuidanceEffect.Speak("You've arrived") })
        assertTrue(effects.any { it is GuidanceEffect.Arrived })
        assertTrue(engine.arrived)
        assertTrue(engine.onFix(fixAt(route.points.last(), 6_000L), 6_000L).isEmpty())
    }

    @Test
    fun probesRideSaltedTrimmedAndBatched() {
        val route = road()
        val engine = GuidanceEngine(route, route.points.last(), "Store", "pepper", trafficOn = true)
        // The drive begins at 20 s, so the satchel's 60-second
        // flush rule cannot fire before the fourth probe lands
        // (at 84 s, 64 s in, the batch goes by size instead).
        engine.begin(20_000L)
        var batch: List<Probe>? = null
        // Mid-route fixes (the trimmed middle), 21 s apart.
        var millis = 0L
        for (i in listOf(9, 10, 11, 12)) {
            millis += 21_000L
            val effects = engine.onFix(fixAt(route.points[i], millis), millis)
            effects.filterIsInstance<GuidanceEffect.ProbesReady>().forEach { batch = it.batch }
        }
        val probes = batch ?: error("the satchel never emptied")
        assertEquals(4, probes.size)
        assertTrue(probes.all { it.salt == "pepper" })
        assertTrue(probes.all { it.edgeId == 7 })
        assertTrue(probes.all { it.speedKmh == NavMath.quantizeSpeedKmh(50.0) })
    }

    @Test
    fun aFreshRoadResetsTheCounsel() {
        val route = road()
        val engine = GuidanceEngine(route, route.points.last(), "Store", "salt", trafficOn = false)
        engine.begin(0L)
        engine.onFix(fixAt(route.points[1], 1_000L), 1_000L)
        val offLine = GeoPoint(30.002, -85.999)
        engine.onFix(fixAt(offLine, 2_000L), 2_000L)
        engine.onFix(fixAt(offLine, 3_000L), 3_000L)
        val fresh = road(listOf(0.0 to "Head west on Pine Street"))
        val effects = engine.onRerouted(fresh)
        assertEquals(listOf(GuidanceEffect.Speak("Head west on Pine Street")), effects)
        assertEquals(fresh, engine.route)
        assertEquals(false, engine.snapshot().rerouting)
    }
}
