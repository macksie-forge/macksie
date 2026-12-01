package com.macksie.app.benevolence

import com.macksie.app.nav.GeoPoint
import com.macksie.app.nav.PlaceHit
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * THE NEAR BOARD (BENEVOLENCE.md §4.5 + §7-B4): the pure
 * resolution held to the packs' real shape. The Crestview
 * rows are the Florida pack's own — one name worn by an
 * Orlando neighbourhood, a road, a second neighbourhood,
 * and the town itself — and only the town may answer.
 */
class NearBoardTest {

    private fun hit(name: String, kind: String, lat: Double, lon: Double) =
        PlaceHit(name = name, kind = kind, lat = lat, lon = lon, distanceM = null)

    @Test
    fun floridaCrestviewResolvesToTheTown() {
        val hits = listOf(
            hit("Crestview", "neighbourhood", 28.529596, -81.701964),
            hit("Crestview", "road", 28.920630, -81.934203),
            hit("Crestview", "neighbourhood", 30.479126, -87.227433),
            hit("Crestview", "town", 30.762133, -86.570508),
        )
        assertEquals(
            GeoPoint(30.762133, -86.570508),
            NearBoard.resolvePlace(hits, "Crestview"),
        )
    }

    @Test
    fun roadKindOnlyNameResolvesNothing() {
        val hits = listOf(
            hit("Crestview", "road", 28.920630, -81.934203),
        )
        assertNull(NearBoard.resolvePlace(hits, "Crestview"))
    }

    @Test
    fun twoDistinctTownPointsResolveNothing() {
        val hits = listOf(
            hit("Crestview", "town", 30.762133, -86.570508),
            hit("Crestview", "town", 31.100000, -87.100000),
        )
        assertNull(NearBoard.resolvePlace(hits, "Crestview"))
    }

    @Test
    fun duplicateRowsAtOnePointResolve() {
        val hits = listOf(
            hit("Crestview", "town", 30.762133, -86.570508),
            hit("Crestview", "town", 30.762133, -86.570508),
        )
        assertEquals(
            GeoPoint(30.762133, -86.570508),
            NearBoard.resolvePlace(hits, "Crestview"),
        )
    }

    @Test
    fun caseFoldedQueryResolves() {
        val hits = listOf(
            hit("Crestview", "town", 30.762133, -86.570508),
        )
        assertEquals(
            GeoPoint(30.762133, -86.570508),
            NearBoard.resolvePlace(hits, "crestview"),
        )
    }

    @Test
    fun villageOnlyNameResolvesToTheVillage() {
        val hits = listOf(
            hit("Baker", "village", 30.796667, -86.679167),
        )
        assertEquals(
            GeoPoint(30.796667, -86.679167),
            NearBoard.resolvePlace(hits, "Baker"),
        )
    }

    @Test
    fun prefixOnlyHitResolvesNothing() {
        val hits = listOf(
            hit("Crestview Hills", "town", 30.762133, -86.570508),
        )
        assertNull(NearBoard.resolvePlace(hits, "Crestview"))
    }

    @Test
    fun suggestionWordsAreTheSentence() {
        assertEquals(
            "You carry the Florida road. Crestview's board is on it — stand there?",
            NearBoard.suggestionWords("Florida", "Crestview"),
        )
    }

    @Test
    fun membersAboutIsTheBloomShape() {
        assertFalse(NearBoard.membersAbout(0))
        assertTrue(NearBoard.membersAbout(1))
        assertTrue(NearBoard.membersAbout(3))
    }

    @Test
    fun spokenConstantsAreExact() {
        assertEquals("Members about: a few.", NearBoard.MEMBERS_ABOUT_WORDS)
        assertEquals(10_000.0, NearBoard.BLOOM_LOOK_M, 0.0)
    }
}
