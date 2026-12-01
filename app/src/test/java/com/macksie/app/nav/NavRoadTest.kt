package com.macksie.app.nav

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** THE ROAD's small mathematics and search ranking, held to
 *  the same standard as the Core's index tests. */
class NavRoadTest {

    @Test
    fun haversineKnowsADegree() {
        val d = NavMath.haversineM(GeoPoint(30.0, -86.0), GeoPoint(31.0, -86.0))
        assertTrue("got $d", kotlin.math.abs(d - 111_195.0) < 500.0)
        assertEquals(0.0, NavMath.haversineM(GeoPoint(30.0, -86.0), GeoPoint(30.0, -86.0)), 0.001)
    }

    @Test
    fun speedsQuantizeCoarsely() {
        assertEquals(0, NavMath.quantizeSpeedKmh(2.0))
        assertEquals(35, NavMath.quantizeSpeedKmh(37.0))
        assertEquals(35, NavMath.quantizeSpeedKmh(39.9))
        assertEquals(40, NavMath.quantizeSpeedKmh(40.0))
        assertEquals(250, NavMath.quantizeSpeedKmh(400.0))
    }

    @Test
    fun probesNeverSpeakForTripEnds() {
        val total = 10_000.0
        assertFalse(NavMath.probeAllowed(0.0, total))
        assertFalse(NavMath.probeAllowed(399.0, total))
        assertTrue(NavMath.probeAllowed(400.0, total))
        assertTrue(NavMath.probeAllowed(5_000.0, total))
        assertFalse(NavMath.probeAllowed(9_601.0, total))
        assertFalse(NavMath.probeAllowed(10_000.0, total))
        // A short hop has no middle at all — and that is fine.
        assertFalse(NavMath.probeAllowed(500.0, 700.0))
    }

    @Test
    fun distancesSpeakAmerican() {
        assertEquals("100 ft", NavMath.formatDist(30.48))
        assertEquals("0.5 mi", NavMath.formatDist(804.67))
        assertEquals("12 mi", NavMath.formatDist(19_312.0))
    }

    private fun entry(name: String, kind: String, lat: Double, lon: Double) =
        PlaceIndex.Entry(name, kind, lat, lon, name.lowercase())

    @Test
    fun searchRanksAndPrefersNear() {
        val places = listOf(
            entry("Crestview", "city", 30.7626, -86.5709),
            entry("Main Street", "road", 30.7610, -86.5700),
            entry("Main Street", "road", 30.4000, -86.6000),
            entry("Walmart Supercenter", "shop", 30.7700, -86.5600),
            entry("Northwood Elementary School", "amenity", 30.7550, -86.5750),
        )
        val exact = PlaceSearch.search(places, "Crestview", null, 10)
        assertEquals("Crestview", exact.first().name)

        val mains = PlaceSearch.search(places, "main street", GeoPoint(30.7626, -86.5709), 10)
        assertEquals(2, mains.size)
        assertEquals(30.7610, mains.first().lat, 1e-9)

        val school = PlaceSearch.search(places, "northwood", null, 10)
        assertEquals(1, school.size)
        assertEquals("amenity", school.first().kind)

        assertTrue(PlaceSearch.search(places, "zzzz", null, 10).isEmpty())
        assertTrue(PlaceSearch.search(places, "  ", null, 10).isEmpty())
    }

    @Test
    fun pointToSegmentMeasuresTheMiss() {
        val a = GeoPoint(30.0, -86.0)
        val b = GeoPoint(30.0, -85.99)
        // ~111 m north of the segment's middle.
        val p = GeoPoint(30.001, -85.995)
        val d = NavMath.pointToSegmentM(p, a, b)
        assertTrue("got $d", d in 100.0..125.0)
        // On the line is on the line.
        assertTrue(NavMath.pointToSegmentM(GeoPoint(30.0, -85.995), a, b) < 1.0)
    }
}
