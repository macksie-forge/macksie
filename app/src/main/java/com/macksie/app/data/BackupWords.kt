package com.macksie.app.data

import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale

/**
 * The backup face's plain words (run 9, lane D): the exact lines
 * the centre shows — "Last backup: …" and "Next backup: …" —
 * built from the member's own jewel. A standing that has never
 * run says so plainly instead of inventing a time.
 */
object BackupWords {

    private val formatter: DateTimeFormatter =
        DateTimeFormatter.ofPattern("MMM d, yyyy, h:mm a", Locale.US)

    private fun whenWords(epochSeconds: Long): String =
        formatter.format(Instant.ofEpochSecond(epochSeconds).atZone(ZoneId.systemDefault()))

    fun lastBackupLine(jewel: BackupJewel): String {
        val at = jewel.lastRunAt ?: return "Last backup: never yet"
        val whenText = whenWords(at)
        return when (jewel.lastOutcome) {
            "progressing" ->
                "Last backup: $whenText (still copying — the daily limit paused it; it resumes on its own)"
            "failed" ->
                "Last backup: $whenText (did not finish — it will try again on its own)"
            else -> "Last backup: $whenText"
        }
    }

    fun nextBackupLine(jewel: BackupJewel): String {
        val at = jewel.nextRunAt
            ?: return "Next backup: soon — it runs on its own, once a day"
        return "Next backup: ${whenWords(at)}"
    }
}
