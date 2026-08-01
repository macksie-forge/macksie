package com.macksie.home

import android.app.NotificationChannel
import android.app.NotificationManager
import android.content.Context
import androidx.core.app.NotificationCompat

/**
 * Posts Android system notifications for Kin events the phone's Core has
 * surfaced (requests awaiting decision, pending revocations). Only *new*
 * notifications are posted — the last-seen set lives in SharedPreferences so
 * a refresh doesn't re-alert on things already shown.
 */
class MacksieNotifications(private val context: Context) {
    private val manager =
        context.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager

    private val preferences = context.getSharedPreferences(
        "macksie_android_notifications",
        Context.MODE_PRIVATE,
    )

    init {
        val channel = NotificationChannel(
            CHANNEL_ID,
            "Macksie Kin",
            NotificationManager.IMPORTANCE_DEFAULT,
        )

        manager.createNotificationChannel(channel)
    }

    /** Posts Android notifications for unread items we haven't alerted on yet. */
    fun alertNew(items: List<MacksieNotification>) {
        val seen = preferences.getStringSet("seen", emptySet()).orEmpty().toMutableSet()
        var posted = 0

        items
            .filter { !it.read }
            .sortedBy { it.createdAtUnix }
            .forEach { item ->
                if (item.id !in seen) {
                    post(item)
                    seen.add(item.id)
                    posted += 1
                }
            }

        if (posted > 0) {
            preferences.edit()
                .putStringSet("seen", seen)
                .apply()
        }
    }

    private fun post(item: MacksieNotification) {
        val notification = NotificationCompat.Builder(context, CHANNEL_ID)
            .setSmallIcon(android.R.drawable.ic_dialog_info)
            .setContentTitle(titleFor(item.kind))
            .setContentText(item.summary)
            .setStyle(
                NotificationCompat.BigTextStyle().bigText(item.summary),
            )
            .setAutoCancel(true)
            .build()

        manager.notify(item.id.hashCode(), notification)
    }

    private fun titleFor(kind: String): String = when (kind) {
        "kin_proposal", "relationship_proposal" -> "New Kin relationship request"
        "kin_revocation" -> "Grant revoked"
        "kin_grant" -> "New Kin grant"
        else -> "Macksie"
    }
}

private const val CHANNEL_ID = "macksie_kin"
