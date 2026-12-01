package com.macksie.app.location

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** The Sentry's plain words, pinned: an age, a distance, an
 *  accuracy — said the way the room says them. */
class LocationWordsTest {

    @Test
    fun agesReadLikeSpeech() {
        assertEquals("just now", ageWords(1000, 1000))
        assertEquals("just now", ageWords(1000, 1060))
        assertEquals("12 min ago", ageWords(1000, 1000 + 12 * 60))
        assertEquals("3 h ago", ageWords(1000, 1000 + 3 * 3600))
        assertEquals("2 d ago", ageWords(1000, 1000 + 2 * 86_400))
        // A clock adrift into the future still reads kindly.
        assertEquals("just now", ageWords(2000, 1000))
    }

    @Test
    fun distancesAreHonest() {
        // One degree of latitude is about 111 km anywhere.
        val oneDegree = distanceMeters(30.0, -85.0, 31.0, -85.0)
        assertTrue(oneDegree > 110_000 && oneDegree < 112_000)
        // The same place is no distance at all.
        assertEquals(0.0, distanceMeters(30.0, -85.0, 30.0, -85.0), 0.001)
        assertEquals("about 340 m", distanceWords(340.0))
        assertEquals("about 1.2 km", distanceWords(1234.0))
        assertEquals("about 26 km", distanceWords(26_400.0))
    }

    @Test
    fun accuraciesArePlain() {
        assertEquals("within about 20 m", accuracyWords(20.4))
        assertTrue(accuracyWords(0.0).startsWith("within a few metres"))
    }
}
