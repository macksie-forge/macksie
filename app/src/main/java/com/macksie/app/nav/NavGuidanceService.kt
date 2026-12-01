package com.macksie.app.nav

import android.Manifest
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Intent
import android.content.pm.PackageManager
import android.content.pm.ServiceInfo
import android.location.Location
import android.location.LocationListener
import android.location.LocationManager
import android.os.Build
import android.os.IBinder
import android.speech.tts.TextToSpeech
import androidx.core.app.NotificationCompat
import androidx.core.app.ServiceCompat
import androidx.core.content.ContextCompat
import com.macksie.app.MainActivity
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import java.util.Locale

/**
 * THE ROAD — guidance with the screen dark.
 *
 * While a drive stands, this foreground service is the
 * drive's body: it holds the location watch the room lets go
 * of when the glass sleeps, lends the GuidanceHost its voice
 * (the house TTS), and wears the ongoing notification that
 * says where the road is going and what it asks next. The
 * engine itself lives in the host — the service feeds it
 * fixes and speaks its counsel, exactly as the room does
 * while lit; the two never disagree because there is only
 * one machine.
 *
 * The service starts only from the driver's own START, and
 * it ends when the drive ends — by the room's END, by the
 * notification's END, or by arrival followed by dismissal.
 * It never starts itself, and a start with no drive standing
 * stops it again at once.
 */
class NavGuidanceService : Service() {

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main)
    private var locationManager: LocationManager? = null
    private var listening = false
    private var tts: TextToSpeech? = null
    private var ttsReady = false
    private val speechQueue = ArrayDeque<String>()
    private var sawDrive = false

    private val listener = LocationListener { location: Location ->
        GuidanceHost.onFix(location.toFix())
    }

    override fun onCreate() {
        super.onCreate()
        createChannel()
        locationManager = getSystemService(LocationManager::class.java)
        tts = TextToSpeech(applicationContext) { status ->
            if (status == TextToSpeech.SUCCESS) {
                tts?.language = Locale.US
                ttsReady = true
                synchronized(speechQueue) {
                    while (speechQueue.isNotEmpty()) {
                        speakNow(speechQueue.removeFirst())
                    }
                }
            }
        }
        GuidanceHost.attachSpeaker { words ->
            if (ttsReady) {
                speakNow(words)
            } else {
                synchronized(speechQueue) { speechQueue.addLast(words) }
            }
        }
        scope.launch {
            GuidanceHost.state.collect { state ->
                if (state != null) {
                    sawDrive = true
                    notify(state)
                } else if (sawDrive) {
                    stopSelf()
                }
            }
        }
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent?.action == ACTION_END) {
            GuidanceHost.stop()
            stopSelf()
            return START_NOT_STICKY
        }
        if (!GuidanceHost.active || !hasLocationPermission()) {
            stopSelf()
            return START_NOT_STICKY
        }
        ServiceCompat.startForeground(
            this,
            GUIDANCE_NOTIFICATION_ID,
            guidanceNotification(GuidanceHost.state.value),
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
                ServiceInfo.FOREGROUND_SERVICE_TYPE_LOCATION
            } else {
                0
            },
        )
        beginListening()
        return START_NOT_STICKY
    }

    override fun onDestroy() {
        stopListening()
        GuidanceHost.detachSpeaker()
        tts?.shutdown()
        tts = null
        scope.cancel()
        super.onDestroy()
    }

    override fun onBind(intent: Intent?): IBinder? = null

    private fun speakNow(words: String) {
        tts?.speak(words, TextToSpeech.QUEUE_ADD, null, words.hashCode().toString())
    }

    private fun beginListening() {
        if (listening || !hasLocationPermission()) return
        val manager = locationManager ?: return
        var any = false
        runCatching {
            manager.requestLocationUpdates(
                LocationManager.GPS_PROVIDER, 1000L, 5f, listener, mainLooper,
            )
            any = true
        }
        runCatching {
            manager.requestLocationUpdates(
                LocationManager.NETWORK_PROVIDER, 3000L, 10f, listener, mainLooper,
            )
            any = true
        }
        // The last known fix seeds the machine at once — the
        // counsel should not wait for the sky to warm up.
        val known = listOf(LocationManager.GPS_PROVIDER, LocationManager.NETWORK_PROVIDER)
            .mapNotNull { provider -> runCatching { manager.getLastKnownLocation(provider) }.getOrNull() }
            .maxByOrNull { it.time }
        known?.let { GuidanceHost.onFix(it.toFix()) }
        listening = any
    }

    private fun stopListening() {
        runCatching { locationManager?.removeUpdates(listener) }
        listening = false
    }

    private fun hasLocationPermission(): Boolean =
        ContextCompat.checkSelfPermission(
            this, Manifest.permission.ACCESS_FINE_LOCATION,
        ) == PackageManager.PERMISSION_GRANTED

    // ---- Notifications ----

    private fun createChannel() {
        getSystemService(NotificationManager::class.java).createNotificationChannel(
            NotificationChannel(
                GUIDANCE_CHANNEL,
                "Road guidance",
                NotificationManager.IMPORTANCE_LOW,
            ).apply { description = "Shown while the Road is guiding you." },
        )
    }

    private fun notify(state: GuidanceUiState) {
        getSystemService(NotificationManager::class.java)
            .notify(GUIDANCE_NOTIFICATION_ID, guidanceNotification(state))
    }

    private fun guidanceNotification(state: GuidanceUiState?): android.app.Notification {
        val snapshot = state?.snapshot
        val title: String
        val text: String
        when {
            snapshot == null -> {
                title = "The Road is guiding"
                text = "Finding the way…"
            }
            snapshot.arrived -> {
                title = "You've arrived"
                text = snapshot.destName
            }
            snapshot.rerouting -> {
                title = "Re-routing…"
                text = "To ${snapshot.destName} · ${NavMath.formatDist(snapshot.remainingM)} left"
            }
            snapshot.nextStepWords != null -> {
                title = "${NavMath.formatDist(snapshot.toNextStepM ?: 0.0)} · ${snapshot.nextStepWords}"
                text = "To ${snapshot.destName} · ${NavMath.formatDist(snapshot.remainingM)} left"
            }
            else -> {
                title = "Guiding to ${snapshot.destName}"
                text = "${NavMath.formatDist(snapshot.remainingM)} left"
            }
        }
        val openHouse = Intent(this, MainActivity::class.java).apply {
            flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP
        }
        val endIntent = Intent(this, NavGuidanceService::class.java).apply {
            action = ACTION_END
        }
        return NotificationCompat.Builder(this, GUIDANCE_CHANNEL)
            .setSmallIcon(android.R.drawable.ic_menu_directions)
            .setContentTitle(title)
            .setContentText(text)
            .setContentIntent(
                PendingIntent.getActivity(
                    this, 0, openHouse,
                    PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
                ),
            )
            .addAction(
                0, "END",
                PendingIntent.getService(
                    this, 1, endIntent,
                    PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
                ),
            )
            .setOngoing(true)
            .build()
    }

    companion object {
        const val ACTION_END = "com.macksie.app.nav.END"
        private const val GUIDANCE_CHANNEL = "road-guidance"
        private const val GUIDANCE_NOTIFICATION_ID = 7336
    }
}

/** The room's own fix shape, from the platform's. */
private fun Location.toFix(): Fix = Fix(
    at = GeoPoint(latitude, longitude),
    speedKmh = if (hasSpeed()) speed * 3.6 else null,
    accuracyM = if (hasAccuracy()) accuracy.toDouble() else 999.0,
    atMillis = time,
)
