package com.macksie.app.location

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
import androidx.core.app.NotificationCompat
import androidx.core.app.ServiceCompat
import androidx.core.content.ContextCompat
import com.macksie.app.MainActivity
import com.macksie.app.MacksieApp
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/**
 * The Sentry's legs: while a member's sharing stands on, this
 * foreground service carries the phone's position home to the
 * Core at a slow beat — a fix when it starts, then no more
 * often than every quarter hour from the platform's own
 * location machinery, and never a constant GPS watch. The
 * battery is told the truth: between fixes, nothing polls.
 *
 * The consent law rides here too:
 * - The service starts only from the member's own switch (or
 *   Android's sticky return, where its first act is to re-read
 *   the Core's word and stop if the word is off).
 * - Every publish is gated on the Core's flag as last read; the
 *   Core's refusal (403 — sharing is off) stops the service
 *   outright. The server's word is final.
 * - Its ongoing notification stands the whole time it runs:
 *   the member never shares unknowing.
 */
class LocationSharingService : Service() {

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private var locationManager: LocationManager? = null
    private var listening = false

    @Volatile
    private var lastPublishedMillis: Long = 0

    private val listener = object : LocationListener {
        override fun onLocationChanged(location: Location) {
            offer(location, force = false)
        }

        override fun onProviderDisabled(provider: String) {}
        override fun onProviderEnabled(provider: String) {}
    }

    override fun onCreate() {
        super.onCreate()
        createChannel()
        locationManager = getSystemService(LocationManager::class.java)
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (!hasLocationPermission()) {
            stopSelf()
            return START_NOT_STICKY
        }
        ServiceCompat.startForeground(
            this,
            SHARING_NOTIFICATION_ID,
            sharingNotification(),
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
                ServiceInfo.FOREGROUND_SERVICE_TYPE_LOCATION
            } else {
                0
            },
        )
        if (intent?.action == ACTION_NUDGE) {
            scope.launch { if (verifyStanding()) freshFixAndPublish() }
        } else if (!listening) {
            scope.launch {
                if (verifyStanding()) {
                    beginListening()
                    // A first fix rides immediately: last known,
                    // if it is fresh enough to be honest.
                    lastKnown()?.let { offer(it, force = true) }
                }
            }
        }
        return START_STICKY
    }

    override fun onDestroy() {
        stopListening()
        scope.cancel()
        super.onDestroy()
    }

    override fun onBind(intent: Intent?): IBinder? = null

    private fun app(): MacksieApp? = application as? MacksieApp

    /** Re-read the Core's word before anything is carried. Off
     *  there means stop here — the sticky return after a reboot
     *  or a process death must never resurrect a sharing the
     *  member has since ended. Unreachable Core: hold position
     *  and say so (the standing was on when we were last told;
     *  the next publish's answer will judge). */
    private suspend fun verifyStanding(): Boolean {
        val app = app() ?: run {
            stopSelf()
            return false
        }
        val me = runCatching { app.locationRepository.me() }.getOrNull()
            ?: return true
        if (!me.sharing) {
            app.locationController.noteServiceStanding(false)
            stopSelf()
            return false
        }
        app.locationController.noteServiceStanding(true)
        return true
    }

    private fun beginListening() {
        if (listening || !hasLocationPermission()) return
        val manager = locationManager ?: return
        var any = false
        for (provider in listOf(LocationManager.GPS_PROVIDER, LocationManager.NETWORK_PROVIDER)) {
            runCatching {
                if (manager.isProviderEnabled(provider)) {
                    manager.requestLocationUpdates(
                        provider,
                        MIN_TIME_MS,
                        MIN_DISTANCE_M,
                        listener,
                        mainLooper,
                    )
                    any = true
                }
            }
        }
        listening = any
    }

    private fun stopListening() {
        runCatching { locationManager?.removeUpdates(listener) }
        listening = false
    }

    private fun lastKnown(): Location? {
        if (!hasLocationPermission()) return null
        val manager = locationManager ?: return null
        val candidates = listOf(LocationManager.GPS_PROVIDER, LocationManager.NETWORK_PROVIDER)
            .mapNotNull { provider ->
                runCatching { manager.getLastKnownLocation(provider) }.getOrNull()
            }
        return candidates.maxByOrNull { it.time }
    }

    /** One fresh fix, awaited briefly, for the room's nudge. */
    private suspend fun freshFixAndPublish() {
        val known = lastKnown()
        if (known != null && System.currentTimeMillis() - known.time < FRESH_ENOUGH_MS) {
            offer(known, force = true)
            return
        }
        if (!hasLocationPermission()) return
        val manager = locationManager ?: return
        val oneShot = object : LocationListener {
            override fun onLocationChanged(location: Location) {
                runCatching { manager.removeUpdates(this) }
                offer(location, force = true)
            }

            override fun onProviderDisabled(provider: String) {}
            override fun onProviderEnabled(provider: String) {}
        }
        var registered = false
        for (provider in listOf(LocationManager.GPS_PROVIDER, LocationManager.NETWORK_PROVIDER)) {
            runCatching {
                if (manager.isProviderEnabled(provider)) {
                    manager.requestLocationUpdates(provider, 0L, 0f, oneShot, mainLooper)
                    registered = true
                }
            }
        }
        if (registered) {
            scope.launch {
                delay(ONE_SHOT_TIMEOUT_MS)
                runCatching { manager.removeUpdates(oneShot) }
            }
        } else if (known != null) {
            offer(known, force = true)
        }
    }

    /** Carry a fix home, at the standing beat: forced fixes (the
     *  first, a nudge) always ride; the listener's ride no more
     *  often than the publish interval, however chatty the
     *  providers are. */
    private fun offer(location: Location, force: Boolean) {
        val now = System.currentTimeMillis()
        if (!force && now - lastPublishedMillis < PUBLISH_INTERVAL_MS) return
        lastPublishedMillis = now
        val fix = PositionFix(
            lat = location.latitude,
            lon = location.longitude,
            accuracyM = if (location.hasAccuracy()) location.accuracy.toDouble() else 0.0,
            atSeconds = location.time / 1000,
        )
        scope.launch {
            val app = app() ?: return@launch
            runCatching { app.locationRepository.publish(fix) }
                .onFailure { error ->
                    if (error is LocationRefusal && error.code == 403) {
                        // The Core says sharing is off. Its word
                        // is final: stop, and let the mirror know.
                        app.locationController.noteServiceStanding(false)
                        stopListening()
                        stopSelf()
                    }
                    // Any other failure is weather: the next fix
                    // tries again. Nothing is queued, nothing is
                    // stored on the phone to retry later.
                }
        }
    }

    private fun hasLocationPermission(): Boolean {
        val fine = ContextCompat.checkSelfPermission(
            this, Manifest.permission.ACCESS_FINE_LOCATION,
        ) == PackageManager.PERMISSION_GRANTED
        val coarse = ContextCompat.checkSelfPermission(
            this, Manifest.permission.ACCESS_COARSE_LOCATION,
        ) == PackageManager.PERMISSION_GRANTED
        return fine || coarse
    }

    // ---- Notifications ----

    private fun createChannel() {
        getSystemService(NotificationManager::class.java).createNotificationChannel(
            NotificationChannel(
                SHARING_CHANNEL,
                "Location sharing",
                NotificationManager.IMPORTANCE_LOW,
            ).apply { description = "Shown while you share your location with your circle." },
        )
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

    private fun sharingNotification() =
        NotificationCompat.Builder(this, SHARING_CHANNEL)
            .setSmallIcon(android.R.drawable.ic_menu_mylocation)
            .setContentTitle("Location sharing is on.")
            .setContentText("Your circle can see where you are. The Sentry (space 27) turns it off.")
            .setContentIntent(openHouseIntent())
            .setOngoing(true)
            .build()

    companion object {
        const val ACTION_NUDGE = "com.macksie.app.location.NUDGE"
        private const val SHARING_CHANNEL = "location-sharing"
        private const val SHARING_NOTIFICATION_ID = 7335
        /** The platform ask: a fix every quarter hour at most. */
        private const val MIN_TIME_MS = 15 * 60 * 1000L
        private const val MIN_DISTANCE_M = 25f
        /** And the publish gate, slightly inside the ask, so a
         *  provider's eagerness never becomes a chattier road. */
        private const val PUBLISH_INTERVAL_MS = 10 * 60 * 1000L
        private const val FRESH_ENOUGH_MS = 2 * 60 * 1000L
        private const val ONE_SHOT_TIMEOUT_MS = 20_000L
    }
}
