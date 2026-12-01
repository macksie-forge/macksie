package com.macksie.app.player

import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Intent
import android.os.IBinder
import androidx.core.app.NotificationCompat
import com.macksie.app.MacksieApp
import com.macksie.app.MainActivity
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.launch

/**
 * The player's shadow (completion item (b)): a mediaPlayback
 * foreground service in the house pattern (WakeService,
 * LocationSharingService, NavGuidanceService are its elders). It
 * holds no player of its own — it watches the PlayerHost and keeps
 * a notification standing while sound does, with pause and stop
 * in the member's hand from the shade.
 */
class PlaybackService : Service() {

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main)

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        val manager = getSystemService(NotificationManager::class.java)
        manager.createNotificationChannel(
            NotificationChannel(
                CHANNEL_ID, "Playing", NotificationManager.IMPORTANCE_LOW,
            ).apply { description = "What the house player is playing." },
        )
        val host = (application as MacksieApp).playerHost
        scope.launch {
            host.state.collectLatest { state ->
                val now = state.now
                if (now == null) {
                    stopSelf()
                } else {
                    startForeground(NOTIFICATION_ID, build(state))
                }
            }
        }
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val host = (application as MacksieApp).playerHost
        when (intent?.action) {
            ACTION_TOGGLE -> host.toggle()
            ACTION_STOP -> host.stop()
        }
        return START_STICKY
    }

    override fun onDestroy() {
        scope.cancel()
        super.onDestroy()
    }

    private fun build(state: PlayerHost.UiState) =
        NotificationCompat.Builder(this, CHANNEL_ID)
            .setSmallIcon(android.R.drawable.ic_media_play)
            .setContentTitle(state.now?.title ?: "Playing")
            .setContentText(state.now?.subtitle ?: "")
            .setContentIntent(
                PendingIntent.getActivity(
                    this, 0,
                    Intent(this, MainActivity::class.java),
                    PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
                ),
            )
            .addAction(
                if (state.playing) android.R.drawable.ic_media_pause
                else android.R.drawable.ic_media_play,
                if (state.playing) "Pause" else "Play",
                serviceIntent(ACTION_TOGGLE, 1),
            )
            .addAction(
                android.R.drawable.ic_menu_close_clear_cancel, "Stop",
                serviceIntent(ACTION_STOP, 2),
            )
            .setOngoing(state.playing)
            .build()

    private fun serviceIntent(action: String, requestCode: Int): PendingIntent =
        PendingIntent.getService(
            this, requestCode,
            Intent(this, PlaybackService::class.java).setAction(action),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )

    companion object {
        const val CHANNEL_ID = "playback"
        const val NOTIFICATION_ID = 4207
        const val ACTION_TOGGLE = "com.macksie.app.playback.TOGGLE"
        const val ACTION_STOP = "com.macksie.app.playback.STOP"
    }
}
