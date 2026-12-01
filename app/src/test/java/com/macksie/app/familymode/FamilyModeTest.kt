package com.macksie.app.familymode

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The family version's map (KIDS-MODE.md §2), pinned whole:
 * every space's family state, and the honesty words of §1.3
 * pinned word for word — a paraphrase here is a broken promise
 * to a child, so the suite holds the exact text.
 */
class FamilyModeTest {

    @Test
    fun everySpaceHasItsFamilyState() {
        val expectedAbsent = setOf(6, 8, 10, 14, 15, 16, 17, 21, 23, 24, 25, 26, 27, 29, 31)
        val expectedTransformed = setOf(1, 2, 5, 11, 13, 19, 20, 28, 30, 33)
        val expectedPresent = setOf(3, 4, 7, 9, 12, 18, 22, 32)
        assertEquals(33, expectedAbsent.size + expectedTransformed.size + expectedPresent.size)
        for (space in 1..33) {
            val want = when (space) {
                in expectedAbsent -> FamilyMode.State.ABSENT
                in expectedTransformed -> FamilyMode.State.TRANSFORMED
                else -> FamilyMode.State.PRESENT
            }
            assertEquals("space $space", want, FamilyMode.state(space))
        }
        assertEquals(expectedAbsent, FamilyMode.ABSENT)
        assertEquals(expectedTransformed, FamilyMode.TRANSFORMED)
    }

    @Test
    fun absentSpacesAreNeverTheCompanionTheCentreOrTheRoad() {
        // Dù (22) is every child's companion; the centre (33) is
        // the kid's own face; the Road (28) works as a tool.
        assertFalse(22 in FamilyMode.ABSENT)
        assertFalse(33 in FamilyMode.ABSENT)
        assertFalse(28 in FamilyMode.ABSENT)
        // The sensing cluster stands absent whole: 24–27.
        for (space in 24..27) assertTrue(space in FamilyMode.ABSENT)
    }

    @Test
    fun honestyWordsForKidsAreVerbatim() {
        assertEquals(
            "Your grown-up can see: who your friends are, the things you share with " +
                "everybody, and anything you tap 'this feels bad' on. Your grown-up cannot " +
                "see your private talks with your friends. If you show them a talk by " +
                "reporting it, then they can see that talk. That's all. Nobody sneaks.",
            FamilyMode.HONESTY_KID,
        )
    }

    @Test
    fun honestyWordsForParentsCarryTheSameFacts() {
        // The adult wording promises nothing the kid wording
        // does not: the same three things seen, the same one
        // thing not seen, the same single exception.
        val text = FamilyMode.HONESTY_PARENT
        assertTrue(text.contains("who your child's friends are"))
        assertTrue(text.contains("shares with everybody"))
        assertTrue(text.contains("'this feels bad'"))
        assertTrue(text.contains("cannot see your child's private talks"))
        assertTrue(text.contains("by reporting it, then you can see that talk"))
        assertTrue(text.endsWith("Nobody sneaks."))
    }

    @Test
    fun stonesSpeakPlainly() {
        assertEquals("We got it.", FamilyMode.stoneWords("received"))
        assertEquals("A grown-up is looking.", FamilyMode.stoneWords("looking"))
        assertEquals("It is handled.", FamilyMode.stoneWords("handled"))
        assertEquals("We got it.", FamilyMode.stoneWords("some-future-stone"))
    }

    @Test
    fun reportChoicesMatchTheWireWords() {
        assertEquals(
            listOf("talk", "creation", "member", "other"),
            FamilyMode.REPORT_KINDS.map { it.first },
        )
        assertEquals(
            listOf("stranger", "scares", "mean"),
            FamilyMode.REPORT_WHYS.map { it.first },
        )
    }
}
