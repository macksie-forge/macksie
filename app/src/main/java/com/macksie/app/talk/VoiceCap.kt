package com.macksie.app.talk

/**
 * The voice-note length cap, as pure arithmetic (completion item
 * (c) §1a). The recorder speaks AAC at [VoiceRecorder] bit rate;
 * the home Core refuses a note over 3 MiB. The longest note that
 * can ever fit is therefore:
 *
 *   seconds = (capBytes − marginBytes) × 8 / bitRate
 *
 * With cap = 3 MiB = 3,145,728 bytes, a 64 KiB margin for the
 * MPEG-4 wrapper and encoder padding, and 128,000 bit/s:
 * (3,145,728 − 65,536) × 8 / 128,000 = 192.512 → 192 seconds.
 * At the cap the recording stops and the note still sends —
 * a stopped-at-the-cap note is a whole note, not a failure.
 */
object VoiceCap {
    const val CORE_CAP_BYTES: Long = 3L * 1024 * 1024
    const val MARGIN_BYTES: Long = 64L * 1024

    /** Worst-case bytes for [seconds] of speech at [bitRate]. */
    fun worstCaseBytes(seconds: Int, bitRate: Int): Long =
        seconds.toLong() * bitRate.toLong() / 8L

    /** The longest whole seconds whose worst case stays under the cap. */
    fun maxSeconds(bitRate: Int, capBytes: Long = CORE_CAP_BYTES, marginBytes: Long = MARGIN_BYTES): Int {
        require(bitRate > 0)
        val budget = (capBytes - marginBytes).coerceAtLeast(0)
        return (budget * 8L / bitRate.toLong()).toInt()
    }

    fun atCap(elapsedSeconds: Int, bitRate: Int): Boolean =
        elapsedSeconds >= maxSeconds(bitRate)
}
