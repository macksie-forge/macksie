package com.macksie.app.wake

import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder
import androidx.core.app.NotificationCompat
import androidx.core.app.ServiceCompat
import com.macksie.app.BuildConfig
import com.macksie.app.MainActivity
import com.macksie.app.MacksieApp
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL

/**
 * The ear itself: a foreground service holding this phone's
 * subscription to the member's own ntfy topic
 * (core/src/wake.rs is the other end).
 *
 * The connection is ntfy's JSON event stream —
 * `GET <base>/<topic>/json` — one flat JSON object per line.
 * Only `message` events on the member's topic whose body is a
 * wake (`talk:<id>`, see [WakeCodec]) count. A new knock raises
 * the "A word waits." notification and sends the Talk
 * repository to fetch the words from the Core; the knock itself
 * never carries words. Knocks are deduped by id, so a replayed
 * or stale wake never knocks twice.
 *
 * Android 14 shape: a `remoteMessaging` foreground service (the
 * type made for exactly this — a messaging app's own persistent
 * connection) with its ongoing notification always up while the
 * ear is open. The honest limit stands: if the phone's maker
 * kills this service, the words wait until the member next opens
 * the house. Nothing here pretends otherwise.
 */
class WakeService : Service() {

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private var listenJob: Job? = null

    @Volatile
    private var connection: HttpURLConnection? = null

    @Volatile
    private var lastKnockId: Long = -1

    /** The last reminder knock heard, by its ntfy message id —
     *  `reminder:due` carries no id of its own, so a replayed
     *  stream line must not knock twice. */
    @Volatile
    private var lastReminderMessageId: String? = null

    override fun onCreate() {
        super.onCreate()
        createChannels()
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        ServiceCompat.startForeground(
            this,
            EAR_NOTIFICATION_ID,
            earNotification(),
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
                ServiceInfo.FOREGROUND_SERVICE_TYPE_REMOTE_MESSAGING
            } else {
                0
            },
        )
        if (listenJob?.isActive != true) {
            listenJob = scope.launch { listenLoop() }
        }
        return START_STICKY
    }

    override fun onDestroy() {
        listenJob?.cancel()
        connection?.disconnect()
        scope.cancel()
        runtime()?.noteEar(WakeEar.CLOSED)
        super.onDestroy()
    }

    override fun onBind(intent: Intent?): IBinder? = null

    private fun runtime(): WakeRuntime? =
        (application as? MacksieApp)?.wakeRuntime

    private suspend fun listenLoop() {
        val runtime = runtime() ?: run {
            stopSelf()
            return
        }
        var backoffMillis = FIRST_RETRY_MS
        while (scope.isActive) {
            try {
                runtime.noteEar(WakeEar.OPENING)
                val standing = runtime.standingProvider()
                val secret = standing.secret
                if (secret.isNullOrBlank()) {
                    // No wake secret, no topic: this house has no
                    // wake for this member yet. Reach slowly rather
                    // than spin — a later /me may draw one.
                    runtime.noteEar(WakeEar.REACHING)
                    delay(SLOW_RETRY_MS)
                    continue
                }
                val base = (standing.baseUrl ?: BuildConfig.MACKSIE_WAKE_BASE_URL)
                    .trimEnd('/')
                val topic = standing.topic ?: WakeCodec.topicForSecret(secret)
                subscribeOnce(base, topic, standing.authToken, runtime)
                backoffMillis = FIRST_RETRY_MS
            } catch (error: Exception) {
                if (error is kotlinx.coroutines.CancellationException) throw error
                runtime.noteEar(WakeEar.REACHING)
            }
            if (!scope.isActive) break
            runtime.noteEar(WakeEar.REACHING)
            delay(backoffMillis)
            backoffMillis = (backoffMillis * 2).coerceAtMost(MAX_RETRY_MS)
        }
    }

    /** One subscription, held until it drops; returns on any failure.
     *  On the locked house the subscription carries the credential
     *  the Core handed this member's session — without it the house
     *  answers 401 and the ear honestly reports REACHING. */
    private suspend fun subscribeOnce(base: String, topic: String, authToken: String?, runtime: WakeRuntime) {
        val conn = URL("$base/$topic/json").openConnection() as HttpURLConnection
        connection = conn
        try {
            if (!authToken.isNullOrBlank()) {
                conn.setRequestProperty("Authorization", "Bearer $authToken")
            }
            conn.connectTimeout = CONNECT_TIMEOUT_MS
            // ntfy speaks a keepalive well inside this window; a
            // silent line for longer is a dead line, and we would
            // rather re-reach than hold a corpse.
            conn.readTimeout = READ_TIMEOUT_MS
            if (conn.responseCode !in 200..299) {
                throw IOException("the wake house answered ${conn.responseCode}")
            }
            runtime.noteEar(WakeEar.LISTENING)
            conn.inputStream.bufferedReader(Charsets.UTF_8).useLines { lines ->
                for (line in lines) {
                    if (!scope.isActive) return
                    when (val knock = WakeCodec.wakeFromStreamLine(line, topic)) {
                        is WakeCodec.WakePayload.Talk -> {
                            if (knock.id <= lastKnockId) continue
                            lastKnockId = knock.id
                            runtime.noteWake(System.currentTimeMillis())
                            runCatching { runtime.onWake() }
                            raiseWordWaits()
                        }
                        WakeCodec.WakePayload.ReminderDue -> {
                            val messageId = WakeCodec.streamMessageId(line)
                            if (messageId != null && messageId == lastReminderMessageId) continue
                            if (messageId != null) lastReminderMessageId = messageId
                            runtime.noteWake(System.currentTimeMillis())
                            runCatching { runtime.onReminderWake() }
                            raiseReminderDue()
                        }
                        null -> continue
                    }
                }
            }
        } finally {
            conn.disconnect()
            if (connection === conn) connection = null
        }
    }

    // ---- Notifications ----

    private fun createChannels() {
        val manager = getSystemService(NotificationManager::class.java)
        manager.createNotificationChannel(
            NotificationChannel(
                EAR_CHANNEL,
                "The ear",
                NotificationManager.IMPORTANCE_LOW,
            ).apply { description = "Shown while the wake ear is open." },
        )
        manager.createNotificationChannel(
            NotificationChannel(
                WORD_CHANNEL,
                "Words waiting",
                NotificationManager.IMPORTANCE_DEFAULT,
            ).apply { description = "A knock when a word waits in Talk." },
        )
        manager.createNotificationChannel(
            NotificationChannel(
                com.macksie.app.planner.PlannerReminderChannel.ID,
                com.macksie.app.planner.PlannerReminderChannel.NAME,
                NotificationManager.IMPORTANCE_DEFAULT,
            ).apply {
                description = "A knock when one of your reminders is due."
            },
        )
    }

    /** The planner door: MainActivity carries the extra, and
     *  MacksieApp's planner pulse opens MY LISTS over the grid. */
    private fun openPlannerIntent(): PendingIntent {
        val intent = Intent(this, MainActivity::class.java).apply {
            flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP
            putExtra(MainActivity.EXTRA_OPEN, MainActivity.OPEN_PLANNER)
        }
        return PendingIntent.getActivity(
            this,
            1,
            intent,
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
    }

    /**
     * A reminder knock raises this — and ONLY this. The knock
     * carries no item words (a knock is never a letter), so the
     * words here are honest and content-free: a reminder is due.
     * The item's own words wait at home, in the planner, which
     * the knock also refreshes (see WakeRuntime.onReminderWake).
     */
    private fun raiseReminderDue() {
        val notification = NotificationCompat.Builder(
            this, com.macksie.app.planner.PlannerReminderChannel.ID,
        )
            .setSmallIcon(android.R.drawable.stat_notify_chat)
            .setContentTitle("A reminder is due")
            .setContentText("One of your reminders is due. Open your lists to see it.")
            .setContentIntent(openPlannerIntent())
            .setAutoCancel(true)
            .build()
        runCatching {
            getSystemService(NotificationManager::class.java)
                .notify(REMINDER_NOTIFICATION_ID, notification)
        }
    }

    private fun openHouseIntent(): PendingIntent {
        val intent = Intent(this, MainActivity::class.java).apply {
            flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP
        }
        return PendingIntent.getActivity(
            this,
            0,
            intent,
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
    }

    private fun earNotification() =
        NotificationCompat.Builder(this, EAR_CHANNEL)
            .setSmallIcon(android.R.drawable.stat_notify_chat)
            .setContentTitle("The ear is open.")
            .setContentText("Listening for words, so they can knock when they land.")
            .setContentIntent(openHouseIntent())
            .setOngoing(true)
            .build()

    private fun raiseWordWaits() {
        val notification = NotificationCompat.Builder(this, WORD_CHANNEL)
            .setSmallIcon(android.R.drawable.stat_notify_chat)
            .setContentTitle("A word waits.")
            .setContentText("Someone has spoken in Talk. The words themselves are at home.")
            .setContentIntent(openHouseIntent())
            .setAutoCancel(true)
            .build()
        runCatching {
            getSystemService(NotificationManager::class.java)
                .notify(WORD_NOTIFICATION_ID, notification)
        }
    }

    private companion object {
        const val EAR_CHANNEL = "wake-ear"
        const val WORD_CHANNEL = "talk-wakes"
        const val EAR_NOTIFICATION_ID = 7333
        const val WORD_NOTIFICATION_ID = 7334
        const val REMINDER_NOTIFICATION_ID = 7335
        const val CONNECT_TIMEOUT_MS = 15_000
        const val READ_TIMEOUT_MS = 90_000
        const val FIRST_RETRY_MS = 5_000L
        const val MAX_RETRY_MS = 60_000L
        const val SLOW_RETRY_MS = 60_000L
    }
}
