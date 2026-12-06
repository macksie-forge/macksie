package com.macksie.home

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder
import android.util.Log
import androidx.core.app.NotificationCompat
import java.net.HttpURLConnection
import java.net.URL
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import uniffi.macksie_core_ffi.startCore
import uniffi.macksie_core_ffi.startCoreWithKeySecret
import uniffi.macksie_core_ffi.stopCore

/**
 * Keeps a Macksie Core running embedded in this app for as long as the app
 * is alive, so this phone is a real node of the network — not just a client
 * of some other machine's Core. The same portable `macksie-core` library the
 * desktop binary and Linux app use, wrapped by `core-ffi` (uniffi).
 *
 * The Core is started and then verified reachable on its loopback HTTP API
 * (127.0.0.1:7331). If it never comes up, the notification says so honestly
 * — the app falls back to a configured remote node rather than pretending
 * the phone is its own node.
 */
class MacksieCoreForegroundService : Service() {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)

    override fun onCreate() {
        super.onCreate()

        startForegroundWithType(
            NOTIFICATION_ID,
            buildNotification("Starting embedded Core…").build(),
        )

        scope.launch {
            val started = runCatching {
                val keySecret = AndroidKeySecretStore(applicationContext).secretForCoreStart()
                if (keySecret == null) {
                    startCore(applicationContext.filesDir.absolutePath, "android")
                } else {
                    startCoreWithKeySecret(
                        applicationContext.filesDir.absolutePath,
                        "android",
                        keySecret,
                    )
                }
            }.isSuccess

            if (started && waitForEmbeddedHealth()) {
                updateNotification("Macksie is online", "This phone is its own Macksie node.")
                broadcastCoreStatus(true)
            } else {
                updateNotification(
                    "Embedded Core unavailable",
                    "Using a configured remote node instead.",
                )
                broadcastCoreStatus(false)
            }
        }
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        return START_STICKY
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onDestroy() {
        scope.launch {
            runCatching { stopCore() }
                .onFailure { error ->
                    Log.e(TAG, "Failed to stop embedded Macksie Core", error)
                }
        }

        super.onDestroy()
    }

    /** Polls the loopback health endpoint so UI never races the Core's bind. */
    private suspend fun waitForEmbeddedHealth(): Boolean {
        repeat(10) { attempt ->
            val healthy = runCatching {
                val connection = URL("$EMBEDDED_CORE_URL/api/v1/health")
                    .openConnection() as HttpURLConnection

                connection.connectTimeout = 1_000
                connection.readTimeout = 1_000

                try {
                    connection.responseCode in 200..299
                } finally {
                    connection.disconnect()
                }
            }.getOrDefault(false)

            if (healthy) {
                return true
            }

            delay(500L)
        }

        Log.w(TAG, "Embedded Core did not answer /api/v1/health after 10 attempts")
        return false
    }

    private fun startForegroundWithType(id: Int, notification: Notification) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            startForeground(
                id,
                notification,
                ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC,
            )
        } else {
            startForeground(id, notification)
        }
    }

    private fun updateNotification(title: String, text: String) {
        val notification = buildNotification(text)
            .setContentTitle(title)
            .build()

        getSystemService(NotificationManager::class.java)
            .notify(NOTIFICATION_ID, notification)
    }

    private fun broadcastCoreStatus(embeddedUp: Boolean) {
        sendBroadcast(
            Intent(ACTION_CORE_STATUS)
                .setPackage(packageName)
                .putExtra(EXTRA_EMBEDDED_UP, embeddedUp),
        )
    }

    private fun buildNotification(text: String): NotificationCompat.Builder {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val channel = NotificationChannel(
                CHANNEL_ID,
                "Macksie Core",
                NotificationManager.IMPORTANCE_MIN,
            )

            getSystemService(NotificationManager::class.java)
                .createNotificationChannel(channel)
        }

        return NotificationCompat.Builder(this, CHANNEL_ID)
            .setContentText(text)
            .setSmallIcon(android.R.drawable.ic_menu_info_details)
            .setOngoing(true)
    }

    companion object {
        private const val TAG = "MacksieCoreService"
        private const val CHANNEL_ID = "macksie_core"
        private const val NOTIFICATION_ID = 1

        const val ACTION_CORE_STATUS = "com.macksie.home.action.CORE_STATUS"
        const val EXTRA_EMBEDDED_UP = "com.macksie.home.extra.EMBEDDED_UP"

        fun start(context: Context) {
            context.startForegroundService(
                Intent(context, MacksieCoreForegroundService::class.java),
            )
        }
    }
}
