package com.macksie.app.iptv

import android.app.AlarmManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.os.Build
import com.macksie.app.MacksieApp

/**
 * The DVR's clock (completion item (b)): a scheduled keeping is
 * an alarm. Exact when the phone allows exact alarms; when it
 * does not, the schedule is set inexactly and its row in the
 * Channels room says plainly that the start may drift a few
 * minutes — the founder's honesty law applies to clocks too.
 * A reboot re-arms every schedule still ahead (the boot
 * receiver); a schedule whose hour passed while the phone slept
 * is dropped, not fired late in silence.
 */
object RecordAlarm {

    /** Arm the alarm for a schedule. Returns true when the alarm
     *  is exact. */
    fun arm(context: Context, schedule: RecordSchedule): Boolean {
        val manager = context.getSystemService(AlarmManager::class.java)
        val intent = pending(context, schedule.id)
        val exact = Build.VERSION.SDK_INT < 31 || manager.canScheduleExactAlarms()
        if (exact) {
            runCatching {
                manager.setExactAndAllowWhileIdle(
                    AlarmManager.RTC_WAKEUP, schedule.startAtMs, intent,
                )
                return true
            }
        }
        manager.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, schedule.startAtMs, intent)
        return false
    }

    fun disarm(context: Context, id: String) {
        val manager = context.getSystemService(AlarmManager::class.java)
        manager.cancel(pending(context, id))
    }

    fun rearmAll(context: Context) {
        val app = context.applicationContext as? MacksieApp ?: return
        val now = System.currentTimeMillis()
        for (schedule in app.recordingsStore.schedules()) {
            if (schedule.startAtMs > now) arm(context, schedule)
            else app.recordingsStore.removeSchedule(schedule.id)
        }
    }

    private fun pending(context: Context, id: String): PendingIntent =
        PendingIntent.getBroadcast(
            context, id.hashCode(),
            Intent(context, RecordAlarmReceiver::class.java).apply {
                action = ACTION_FIRE
                putExtra(EXTRA_ID, id)
            },
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )

    const val ACTION_FIRE = "com.macksie.app.recording.FIRE"
    const val EXTRA_ID = "id"
}

class RecordAlarmReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action != RecordAlarm.ACTION_FIRE) return
        val id = intent.getStringExtra(RecordAlarm.EXTRA_ID) ?: return
        val app = context.applicationContext as? MacksieApp ?: return
        val schedule = app.recordingsStore.takeSchedule(id) ?: return
        RecordingService.recordNow(
            context = context,
            id = schedule.id,
            title = schedule.title,
            channel = schedule.channel,
            streamUrl = schedule.streamUrl,
            origin = schedule.origin,
            stopAtMs = schedule.startAtMs + schedule.durationMs,
        )
    }
}

class RecordBootReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action == Intent.ACTION_BOOT_COMPLETED) {
            RecordAlarm.rearmAll(context)
        }
    }
}
