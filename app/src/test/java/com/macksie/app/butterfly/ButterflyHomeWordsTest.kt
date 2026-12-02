package com.macksie.app.butterfly

import com.macksie.app.ui.butterfly.ButterflyHomeWords
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Test

/**
 * The member home's grid heading (founder wording order
 * 2026-12-01: the fancy name, Via Lactea — never "Your
 * butterfly" as the heading; the desktop home settled the same
 * way in the sibling tree, f9765c4). The plain explaining
 * sentence standing with the grid is kept word-for-word.
 */
class ButterflyHomeWordsTest {

    @Test
    fun theGridHeadingIsViaLactea() {
        assertEquals("Via Lactea", ButterflyHomeWords.GRID_HEADING)
        assertFalse(ButterflyHomeWords.GRID_HEADING.contains("butterfly", ignoreCase = true))
    }

    @Test
    fun thePlainSentenceStandsKeptWhole() {
        assertEquals("33 spaces. Choose one.", ButterflyHomeWords.GRID_SENTENCE)
    }
}
