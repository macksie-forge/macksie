package com.macksie.app.location

import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The Sentry words (space 27): canon calls Sentry the
 * camera node, but the camera is not built — what stands
 * today is location sharing, and every face that presents
 * the Sentry must say so in words (the audit's ruling).
 * These pins hold the sentences the faces speak.
 */
class SentryWordsTest {

    @Test
    fun theSentryFaceSaysLocationSharingInWords() {
        assertTrue(SENTRY_SHARING_SENTENCE.contains("location sharing"))
        assertTrue(SENTRY_SHARING_SENTENCE.contains("camera is not built"))
        assertTrue(SENTRY_SHARING_SENTENCE.contains("nothing here watches"))
    }

    @Test
    fun theSharingWordsStillStand() {
        assertTrue(accuracyWords(20.0).contains("20 m"))
        org.junit.Assert.assertEquals("just now", ageWords(100, 150))
    }
}
