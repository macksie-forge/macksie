package com.macksie.app.iptv

import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.os.IBinder
import androidx.core.app.NotificationCompat
import com.macksie.app.MacksieApp
import com.macksie.app.MainActivity
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import java.io.FileOutputStream
import java.net.HttpURLConnection
import java.net.URL

/**
 * The DVR's hands (completion item (b)): a dataSync foreground
 * service that keeps a channel the member chose. It polls the
 * stream's playlist through the gate's token road and appends
 * each fresh segment, in order, to one .ts in the recordings
 * store.
 *
 * The plain words, enforced here: a protected stream (keyed
 * segments) is refused out loud — "can be watched, but not
 * recorded" — and writes nothing. A playlist token that ages out
 * mid-recording is re-minted from the channel the member chose
 * (its address never rested anywhere but this service's hands).
 * A stream that goes quiet ends the recording with its note in
 * the index, the partial file kept and named as partial.
 */
class RecordingService : Service() {

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val jobs = mutableMapOf<String, Job>()

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        val manager = getSystemService(NotificationManager::class.java)
        manager.createNotificationChannel(
            NotificationChannel(
                CHANNEL_ID, "Recording", NotificationManager.IMPORTANCE_LOW,
            ).apply { description = "Channels the house DVR is keeping." },
        )
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val app = application as MacksieApp
        when (intent?.action) {
            ACTION_RECORD -> {
                val id = intent.getStringExtra(EXTRA_ID) ?: return START_NOT_STICKY
                if (jobs.containsKey(id)) return START_STICKY
                val request = RecordRequest(
                    id = id,
                    title = intent.getStringExtra(EXTRA_TITLE) ?: "Recording",
                    channel = intent.getStringExtra(EXTRA_CHANNEL) ?: "",
                    streamUrl = intent.getStringExtra(EXTRA_STREAM_URL) ?: "",
                    origin = intent.getStringExtra(EXTRA_ORIGIN),
                    stopAtMs = intent.getLongExtra(EXTRA_STOP_AT, 0L),
                )
                startForeground(NOTIFICATION_ID, note("● Keeping ${request.title}"))
                jobs[id] = scope.launch { record(app, request) }
            }
            ACTION_STOP -> {
                val id = intent.getStringExtra(EXTRA_ID)
                if (id != null) jobs.remove(id)?.cancel() else jobs.values.forEach { it.cancel() }
            }
        }
        return START_STICKY
    }

    override fun onDestroy() {
        scope.cancel()
        super.onDestroy()
    }

    private data class RecordRequest(
        val id: String,
        val title: String,
        val channel: String,
        val streamUrl: String,
        val origin: String?,
        val stopAtMs: Long,
    )

    private suspend fun record(app: MacksieApp, request: RecordRequest) {
        val store = app.recordingsStore
        val file = store.recordingFile(request.id)
        val startedAt = System.currentTimeMillis()
        var note: String? = null
        var segmentsKept = 0
        try {
            val repository = IptvRepository(app.entranceBaseUrl())
            var playlistAddress = repository.playAddress(request.streamUrl, request.origin)
            var mediaAddress: String? = null
            val tracker = SegmentTracker()
            var failures = 0
            var targetSec = 5.0
            FileOutputStream(file, false).use { out ->
                while (scope.isActive) {
                    if (request.stopAtMs > 0 && System.currentTimeMillis() >= request.stopAtMs) {
                        break
                    }
                    val text = try {
                        fetchText(mediaAddress ?: playlistAddress)
                    } catch (e: FetchClosed) {
                        // The token aged out (the gate keeps one for
                        // an hour): mint a fresh road and go on.
                        playlistAddress = repository.playAddress(request.streamUrl, request.origin)
                        mediaAddress = null
                        failures += 1
                        if (failures >= 3) {
                            note = "The gate would not reopen for this stream; the keeping stopped early."
                            break
                        }
                        continue
                    }
                    val playlist = parseHls(text, mediaAddress ?: playlistAddress)
                    when (playlist) {
                        is HlsPlaylist.Master -> {
                            mediaAddress = playlist.variantUrls.firstOrNull()
                            if (mediaAddress == null) {
                                note = "The stream named no picture to keep."
                                break
                            }
                        }
                        is HlsPlaylist.Media -> {
                            if (playlist.encrypted) {
                                note = "This stream is protected: it can be watched, but not recorded."
                                break
                            }
                            failures = 0
                            targetSec = playlist.targetDurationSec
                            for (segment in tracker.fresh(playlist)) {
                                val bytes = try {
                                    fetchBytes(segment)
                                } catch (e: Exception) {
                                    null
                                }
                                if (bytes == null) {
                                    note = "A piece of the stream would not come; the keeping stopped early."
                                    break
                                }
                                out.write(bytes)
                                segmentsKept += 1
                            }
                            if (note != null) break
                            if (playlist.endList) break
                        }
                    }
                    delay((targetSec * 500).toLong().coerceIn(1_000, 10_000))
                }
            }
        } catch (e: Exception) {
            if (note == null) note = "The keeping stopped early: ${e.message ?: "the road closed."}"
        } finally {
            jobs.remove(request.id)
            val bytes = if (file.isFile) file.length() else 0L
            if (segmentsKept == 0 || bytes == 0L) {
                // Nothing was kept — leave no empty shell behind;
                // the note rides a zero-byte index row only when
                // there is something to explain. A refusal with no
                // file is spoken by the room, not stored.
                runCatching { file.delete() }
                if (note?.contains("protected") == true) {
                    store.addRecording(
                        Recording(
                            id = request.id,
                            title = request.title,
                            channel = request.channel,
                            file = file.name,
                            startedAtMs = startedAt,
                            wallSec = (System.currentTimeMillis() - startedAt) / 1000,
                            bytes = 0,
                            note = note,
                        ),
                    )
                }
            } else {
                store.addRecording(
                    Recording(
                        id = request.id,
                        title = request.title,
                        channel = request.channel,
                        file = file.name,
                        startedAtMs = startedAt,
                        wallSec = (System.currentTimeMillis() - startedAt) / 1000,
                        bytes = bytes,
                        note = note,
                    ),
                )
            }
            if (jobs.isEmpty()) {
                stopForeground(STOP_FOREGROUND_REMOVE)
                stopSelf()
            }
        }
    }

    private class FetchClosed : Exception()

    private fun fetchText(address: String): String {
        val connection = URL(address).openConnection() as HttpURLConnection
        try {
            connection.connectTimeout = 10_000
            connection.readTimeout = 15_000
            val code = connection.responseCode
            if (code == 401 || code == 403 || code == 404) throw FetchClosed()
            if (code !in 200..299) throw Exception("The stream answered $code.")
            return connection.inputStream.bufferedReader().readText()
        } finally {
            connection.disconnect()
        }
    }

    private fun fetchBytes(address: String): ByteArray {
        val connection = URL(address).openConnection() as HttpURLConnection
        try {
            connection.connectTimeout = 10_000
            connection.readTimeout = 20_000
            if (connection.responseCode !in 200..299) {
                throw Exception("A piece answered ${connection.responseCode}.")
            }
            return connection.inputStream.readBytes()
        } finally {
            connection.disconnect()
        }
    }

    private fun note(text: String) =
        NotificationCompat.Builder(this, CHANNEL_ID)
            .setSmallIcon(android.R.drawable.ic_menu_camera)
            .setContentTitle("Channels — keeping")
            .setContentText(text)
            .setContentIntent(
                PendingIntent.getActivity(
                    this, 0,
                    Intent(this, MainActivity::class.java),
                    PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
                ),
            )
            .setOngoing(true)
            .build()

    companion object {
        const val CHANNEL_ID = "recording"
        const val NOTIFICATION_ID = 4208
        const val ACTION_RECORD = "com.macksie.app.recording.RECORD"
        const val ACTION_STOP = "com.macksie.app.recording.STOP"
        const val EXTRA_ID = "id"
        const val EXTRA_TITLE = "title"
        const val EXTRA_CHANNEL = "channel"
        const val EXTRA_STREAM_URL = "streamUrl"
        const val EXTRA_ORIGIN = "origin"
        const val EXTRA_STOP_AT = "stopAtMs"

        fun recordNow(
            context: Context,
            id: String,
            title: String,
            channel: String,
            streamUrl: String,
            origin: String?,
            stopAtMs: Long = 0L,
        ) {
            val intent = Intent(context, RecordingService::class.java).apply {
                action = ACTION_RECORD
                putExtra(EXTRA_ID, id)
                putExtra(EXTRA_TITLE, title)
                putExtra(EXTRA_CHANNEL, channel)
                putExtra(EXTRA_STREAM_URL, streamUrl)
                putExtra(EXTRA_ORIGIN, origin)
                putExtra(EXTRA_STOP_AT, stopAtMs)
            }
            androidx.core.content.ContextCompat.startForegroundService(context, intent)
        }

        fun stop(context: Context, id: String) {
            val intent = Intent(context, RecordingService::class.java).apply {
                action = ACTION_STOP
                putExtra(EXTRA_ID, id)
            }
            context.startService(intent)
        }
    }
}
