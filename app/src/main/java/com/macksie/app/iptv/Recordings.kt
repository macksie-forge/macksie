package com.macksie.app.iptv

import org.json.JSONArray
import org.json.JSONObject
import java.io.File

/**
 * The DVR's books (completion item (b)): what was recorded, and
 * what is set to record. Both rest in the app's own files beside
 * the recordings themselves.
 *
 * The sync standing, spoken plainly (founder ruling, 2026-11-29):
 * a recording is a large piece of media on the device that made
 * it. It stands in ONE indexed store here, playable and deletable
 * from the Channels room; lifting it into the member's synced
 * storage is the Files road's work (item (f), built): a kept
 * recording carries a LIFT TO THE HOUSE button, and its row
 * remembers where it came to rest ([Recording.liftedPath]). The
 * INDEX is small and honest: title,
 * channel, when, how long the wall clock ran, how many bytes,
 * and the recorder's closing note when it has one.
 */
data class Recording(
    val id: String,
    val title: String,
    val channel: String,
    val file: String,
    val startedAtMs: Long,
    val wallSec: Long,
    val bytes: Long,
    val note: String?,
    /** Where the recording rests in the house library after a
     *  lift (item (f), PHOTOS-AND-FILES.md §4), as a files-shelf
     *  path — null while it stands on this phone only. Old
     *  indexes carry no such field and read as unlifted. */
    val liftedPath: String? = null,
)

data class RecordSchedule(
    val id: String,
    val title: String,
    val channel: String,
    val streamUrl: String,
    val origin: String?,
    val startAtMs: Long,
    val durationMs: Long,
    /** True when the phone granted an exact alarm; false means
     *  the start may drift a few minutes and the row says so. */
    val exact: Boolean,
)

class RecordingsStore(filesDir: File) {

    val dir = File(filesDir, "recordings").apply { mkdirs() }
    private val indexFile = File(dir, "recordings.json")
    private val scheduleFile = File(filesDir, "iptv/schedules.json")

    fun recordingFile(id: String): File = File(dir, "$id.ts")

    @Synchronized
    fun recordings(): List<Recording> = runCatching {
        if (!indexFile.isFile) return@runCatching emptyList()
        val array = JSONArray(indexFile.readText())
        (0 until array.length()).map { index ->
            val row = array.getJSONObject(index)
            Recording(
                id = row.optString("id"),
                title = row.optString("title"),
                channel = row.optString("channel"),
                file = row.optString("file"),
                startedAtMs = row.optLong("startedAtMs"),
                wallSec = row.optLong("wallSec"),
                bytes = row.optLong("bytes"),
                note = row.optString("note").ifBlank { null },
                liftedPath = row.optString("liftedPath").ifBlank { null },
            )
        }.sortedByDescending { it.startedAtMs }
    }.getOrDefault(emptyList())

    @Synchronized
    fun addRecording(recording: Recording) {
        val rows = recordings().toMutableList()
        rows.removeAll { it.id == recording.id }
        rows += recording
        writeIndex(rows)
    }

    /** Mark a recording lifted: its house path is written into
     *  the index, and the shelf reads it from there. The phone
     *  copy is untouched — the lift is a copy into the sync,
     *  never a move the member didn't choose. */
    @Synchronized
    fun markLifted(id: String, path: String) {
        writeIndex(recordings().map { if (it.id == id) it.copy(liftedPath = path) else it })
    }

    @Synchronized
    fun removeRecording(id: String) {
        writeIndex(recordings().filter { it.id != id })
        runCatching { recordingFile(id).delete() }
    }

    private fun writeIndex(rows: List<Recording>) {
        val array = JSONArray()
        for (row in rows) {
            array.put(
                JSONObject()
                    .put("id", row.id)
                    .put("title", row.title)
                    .put("channel", row.channel)
                    .put("file", row.file)
                    .put("startedAtMs", row.startedAtMs)
                    .put("wallSec", row.wallSec)
                    .put("bytes", row.bytes)
                    .put("note", row.note ?: JSONObject.NULL)
                    .put("liftedPath", row.liftedPath ?: JSONObject.NULL),
            )
        }
        val tmp = File(dir, "recordings.json.tmp")
        tmp.writeText(array.toString())
        tmp.renameTo(indexFile)
    }

    @Synchronized
    fun schedules(): List<RecordSchedule> = runCatching {
        if (!scheduleFile.isFile) return@runCatching emptyList()
        val array = JSONArray(scheduleFile.readText())
        (0 until array.length()).map { index ->
            val row = array.getJSONObject(index)
            RecordSchedule(
                id = row.optString("id"),
                title = row.optString("title"),
                channel = row.optString("channel"),
                streamUrl = row.optString("streamUrl"),
                origin = row.optString("origin").ifBlank { null },
                startAtMs = row.optLong("startAtMs"),
                durationMs = row.optLong("durationMs"),
                exact = row.optBoolean("exact", true),
            )
        }.sortedBy { it.startAtMs }
    }.getOrDefault(emptyList())

    @Synchronized
    fun putSchedule(schedule: RecordSchedule) {
        val rows = schedules().toMutableList()
        rows.removeAll { it.id == schedule.id }
        rows += schedule
        writeSchedules(rows)
    }

    @Synchronized
    fun takeSchedule(id: String): RecordSchedule? {
        val rows = schedules()
        val found = rows.firstOrNull { it.id == id } ?: return null
        writeSchedules(rows.filter { it.id != id })
        return found
    }

    @Synchronized
    fun removeSchedule(id: String) {
        writeSchedules(schedules().filter { it.id != id })
    }

    private fun writeSchedules(rows: List<RecordSchedule>) {
        scheduleFile.parentFile?.mkdirs()
        val array = JSONArray()
        for (row in rows) {
            array.put(
                JSONObject()
                    .put("id", row.id)
                    .put("title", row.title)
                    .put("channel", row.channel)
                    .put("streamUrl", row.streamUrl)
                    .put("origin", row.origin ?: JSONObject.NULL)
                    .put("startAtMs", row.startAtMs)
                    .put("durationMs", row.durationMs)
                    .put("exact", row.exact),
            )
        }
        val tmp = File(scheduleFile.parentFile, "schedules.json.tmp")
        tmp.writeText(array.toString())
        tmp.renameTo(scheduleFile)
    }
}
