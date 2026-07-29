package com.macksie.home

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.Service
import android.content.Intent
import android.os.Build
import android.os.IBinder
import android.util.Log
import androidx.core.app.NotificationCompat
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import uniffi.macksie_core_ffi.startCore
import uniffi.macksie_core_ffi.stopCore

/**
 * Keeps a Macksie Core running embedded in this app for as long as the app
 * is alive, so this phone is a real node of the network — not just a client
 * of some other machine's Core — the way [uniffi.macksie_core_ffi] wraps
 * the same portable `macksie-core` library the desktop binary and the
 * Linux app use.
 */
class MacksieCoreForegroundService : Service() {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)

    override fun onCreate() {
        super.onCreate()

        startForeground(NOTIFICATION_ID, buildNotification())

        scope.launch {
            runCatching {
                startCore(applicationContext.filesDir.absolutePath, "android")
            }.onFailure { error ->
                Log.e(TAG, "Failed to start embedded Macksie Core", error)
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

    private fun buildNotification(): Notification {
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
            .setContentTitle("Macksie is online")
            .setContentText("This phone is reachable as a Macksie node.")
            .setSmallIcon(android.R.drawable.ic_menu_info_details)
            .setOngoing(true)
            .build()
    }

    companion object {
        private const val TAG = "MacksieCoreService"
        private const val CHANNEL_ID = "macksie_core"
        private const val NOTIFICATION_ID = 1
    }
}
