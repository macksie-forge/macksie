package com.macksie.app.talk

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** The voice cap's arithmetic (item (c) §1a): at 128 kbit/s AAC,
 *  a 3 MiB Core cap with a 64 KiB margin leaves 192 whole seconds. */
class VoiceCapTest {

    @Test
    fun capMathMatchesTheRecorder() {
        assertEquals(192, VoiceCap.maxSeconds(128_000))
        assertEquals(192, VoiceRecorder.MAX_SECONDS)
    }

    @Test
    fun worstCaseAtTheCapStaysUnderTheCoreCap() {
        val atCap = VoiceCap.worstCaseBytes(VoiceRecorder.MAX_SECONDS, 128_000)
        assertTrue(atCap <= VoiceCap.CORE_CAP_BYTES - VoiceCap.MARGIN_BYTES)
        assertTrue(atCap + VoiceCap.MARGIN_BYTES <= VoiceCap.CORE_CAP_BYTES)
        // One second more would break the margin budget.
        val over = VoiceCap.worstCaseBytes(VoiceRecorder.MAX_SECONDS + 1, 128_000)
        assertTrue(over > VoiceCap.CORE_CAP_BYTES - VoiceCap.MARGIN_BYTES)
    }

    @Test
    fun atCapBoundary() {
        assertFalse(VoiceCap.atCap(VoiceRecorder.MAX_SECONDS - 1, 128_000))
        assertTrue(VoiceCap.atCap(VoiceRecorder.MAX_SECONDS, 128_000))
        assertTrue(VoiceCap.atCap(VoiceRecorder.MAX_SECONDS + 30, 128_000))
    }

    @Test
    fun slowerRatesBuyMoreTime() {
        assertTrue(VoiceCap.maxSeconds(64_000) > VoiceCap.maxSeconds(128_000))
        assertTrue(VoiceCap.maxSeconds(256_000) < VoiceCap.maxSeconds(128_000))
    }
}
