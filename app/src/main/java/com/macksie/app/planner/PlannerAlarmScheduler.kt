package com.macksie.app.planner

import android.Manifest
import android.app.AlarmManager
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import androidx.core.app.NotificationCompat
import androidx.core.content.ContextCompat
import com.macksie.app.MainActivity
import com.macksie.app.MacksieApp
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import org.json.JSONArray
import org.json.JSONObject

/**
 * The on-device reminder alarms (run 7, item 2) — the reliable
 * path, following the DVR's RecordAlarm pattern.
 *
 * REBUILD-ON-REFRESH is the standing choice: whenever planner
 * data is loaded or mutated, [refreshAndArm] re-reads every list
 * from the repository, [ReminderPlanner] re-plans the whole armed
 * set from that current data, and [armAll] cancels every
 * planner-owned PendingIntent before arming the new set. No
 * alarm is ever patched in place, so an edited or removed item
 * can never leave a stale alarm standing. The armed set is also
 * cached on the phone (ids, words, fire times — the member's own
 * data on their own phone) so a reboot can re-arm it without a
 * network round trip; the next refresh rebuilds it anyway.
 *
 * Exact when the phone allows exact alarms
 * (setExactAndAllowWhileIdle, RTC_WAKEUP); when it does not, the
 * alarm is set inexactly (setAndAllowWhileIdle) and the planner
 * face says so in plain words — reminders may arrive late. An
 * alarm whose time passed while the phone was off is dropped at
 * re-arm, never fired late in silence.
 */
object PlannerAlarmScheduler {

    const val ACTION_FIRE = "com.macksie.app.planner.REMINDER_FIRE"
    const val EXTRA_ID = "id"
    const val EXTRA_WORDS = "words"
    private const val PREFS = "planner-alarms"
    private const val KEY_CACHE = "cache"
    private const val NOTIFICATION_BASE = 7400

    fun exactAlarmsAllowed(context: Context): Boolean {
        if (Build.VERSION.SDK_INT < 31) return true
        val manager = context.getSystemService(AlarmManager::class.java)
        return runCatching { manager.canScheduleExactAlarms() }.getOrDefault(false)
    }

    private const val KEY_MISSED_COUNT = "missed-count"
    private const val KEY_MISSED_WORDS = "missed-words"

    /** Can this phone actually SHOW a reminder knock right now?
     *  Two gates, either can close it: the member switched the
     *  app's notifications off (any Android version), or — from
     *  Android 13 — the POST_NOTIFICATIONS permission was never
     *  granted. Before run 16 the planner never asked for that
     *  permission, so on Android 13+ every knock was dropped by
     *  the phone in silence. */
    fun notificationsAllowed(context: Context): Boolean {
        val manager = context.getSystemService(NotificationManager::class.java)
        if (!manager.areNotificationsEnabled()) return false
        val granted = Build.VERSION.SDK_INT < 33 ||
            ContextCompat.checkSelfPermission(
                context, Manifest.permission.POST_NOTIFICATIONS,
            ) == PackageManager.PERMISSION_GRANTED
        return ReminderPermissionPolicy.standing(Build.VERSION.SDK_INT, granted) !=
            ReminderPermissionPolicy.Standing.OFF
    }

    /** A knock that came due while it could not be shown. */
    data class MissedKnocks(val count: Int, val lastWords: String)

    fun missedKnocks(context: Context): MissedKnocks? {
        val prefs = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        val count = prefs.getInt(KEY_MISSED_COUNT, 0)
        if (count <= 0) return null
        return MissedKnocks(count, prefs.getString(KEY_MISSED_WORDS, "") ?: "")
    }

    fun clearMissedKnocks(context: Context) {
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
            .edit().remove(KEY_MISSED_COUNT).remove(KEY_MISSED_WORDS).apply()
    }

    private fun recordMissedKnock(context: Context, words: String) {
        val prefs = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        val count = prefs.getInt(KEY_MISSED_COUNT, 0)
        prefs.edit()
            .putInt(KEY_MISSED_COUNT, count + 1)
            .putString(KEY_MISSED_WORDS, words)
            .apply()
    }

    /** Fetch every list's items through the app's repository and
     *  rebuild the armed set from them. Quiet on any failure —
     *  the cached set stands until a refresh succeeds. */
    suspend fun refreshAndArm(app: MacksieApp) {
        runCatching {
            val lists = app.plannerRepository.lists()
            val habitIds = lists.filter { it.isHabits }.map { it.id }.toSet()
            val items = lists.flatMap { list ->
                runCatching { app.plannerRepository.detail(list.id).items }
                    .getOrDefault(emptyList())
            }
            val planned = ReminderPlanner.plan(
                items, habitIds, System.currentTimeMillis() / 1000,
            )
            armAll(app, planned)
        }
    }

    /** Cancel every planner-owned alarm, then arm [planned] and
     *  cache it for the boot road. */
    fun armAll(context: Context, planned: List<PlannedAlarm>) {
        val manager = context.getSystemService(AlarmManager::class.java)
        for (old in readCache(context)) {
            runCatching { manager.cancel(pending(context, old.itemId, old.words)) }
        }
        writeCache(context, planned)
        for (alarm in planned) armOne(context, manager, alarm)
    }

    /** Re-arm from the on-phone cache (the boot road): fires
     *  still ahead are re-armed; fires that passed while the
     *  phone was off are dropped, not fired late. */
    fun rearmFromCache(context: Context) {
        val nowSeconds = System.currentTimeMillis() / 1000
        val standing = readCache(context).filter { it.fireAtSeconds > nowSeconds }
        writeCache(context, standing)
        val manager = context.getSystemService(AlarmManager::class.java)
        for (alarm in standing) armOne(context, manager, alarm)
    }

    private fun armOne(context: Context, manager: AlarmManager, alarm: PlannedAlarm) {
        val intent = pending(context, alarm.itemId, alarm.words)
        val atMillis = alarm.fireAtSeconds * 1000
        if (exactAlarmsAllowed(context)) {
            val exact = runCatching {
                manager.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, atMillis, intent)
            }.isSuccess
            if (exact) return
        }
        runCatching { manager.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, atMillis, intent) }
    }

    private fun pending(context: Context, id: String, words: String): PendingIntent =
        PendingIntent.getBroadcast(
            context, id.hashCode(),
            Intent(context, PlannerReminderReceiver::class.java).apply {
                action = ACTION_FIRE
                putExtra(EXTRA_ID, id)
                putExtra(EXTRA_WORDS, words)
            },
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )

    private fun readCache(context: Context): List<PlannedAlarm> {
        val raw = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
            .getString(KEY_CACHE, null) ?: return emptyList()
        return runCatching {
            val array = JSONArray(raw)
            (0 until array.length()).mapNotNull { i ->
                val obj = array.optJSONObject(i) ?: return@mapNotNull null
                val id = obj.optString("id")
                val fire = obj.optLong("fire")
                if (id.isBlank() || fire <= 0) null
                else PlannedAlarm(id, obj.optString("words"), fire)
            }
        }.getOrDefault(emptyList())
    }

    private fun writeCache(context: Context, planned: List<PlannedAlarm>) {
        val array = JSONArray()
        for (alarm in planned) {
            array.put(
                JSONObject()
                    .put("id", alarm.itemId)
                    .put("words", alarm.words)
                    .put("fire", alarm.fireAtSeconds),
            )
        }
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
            .edit().putString(KEY_CACHE, array.toString()).apply()
    }

    /** The Reminders channel + the raise itself, shared with the
     *  wake ear. This path HAS the item's own words on-device, so
     *  the notification carries them — they never left the phone.
     *
     *  Never silent (run 16): if this phone cannot show the knock
     *  — notifications off, or the raise itself refused — the miss
     *  is written down where the planner face reads it back in
     *  plain words, instead of vanishing into a swallowed failure. */
    fun raiseReminder(context: Context, words: String, notificationKey: String) {
        if (!notificationsAllowed(context)) {
            recordMissedKnock(context, words)
            return
        }
        val manager = context.getSystemService(NotificationManager::class.java)
        manager.createNotificationChannel(
            NotificationChannel(
                PlannerReminderChannel.ID,
                PlannerReminderChannel.NAME,
                NotificationManager.IMPORTANCE_DEFAULT,
            ).apply { description = "A knock when one of your reminders is due." },
        )
        val open = Intent(context, MainActivity::class.java).apply {
            flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP
            putExtra(MainActivity.EXTRA_OPEN, MainActivity.OPEN_PLANNER)
        }
        val contentIntent = PendingIntent.getActivity(
            context, notificationKey.hashCode(), open,
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        val notification = NotificationCompat.Builder(context, PlannerReminderChannel.ID)
            .setSmallIcon(android.R.drawable.stat_notify_chat)
            .setContentTitle("Reminder")
            .setContentText(words)
            .setContentIntent(contentIntent)
            .setAutoCancel(true)
            .build()
        try {
            manager.notify(NOTIFICATION_BASE + notificationKey.hashCode().mod(1000), notification)
        } catch (denied: SecurityException) {
            // The permission was there at the check and gone at
            // the raise (revoked in between): the knock counts as
            // missed, never as silently swallowed.
            recordMissedKnock(context, words)
        }
    }
}

/** An alarm fires: raise the item's own words, then re-arm from
 *  fresh planner data (a repeating item's next fire is planned
 *  by the same rebuild every refresh performs). */
class PlannerReminderReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action != PlannerAlarmScheduler.ACTION_FIRE) return
        val id = intent.getStringExtra(PlannerAlarmScheduler.EXTRA_ID) ?: return
        val words = intent.getStringExtra(PlannerAlarmScheduler.EXTRA_WORDS)
            ?.ifBlank { null } ?: "A reminder is due"
        PlannerAlarmScheduler.raiseReminder(context, words, id)
        val app = context.applicationContext as? MacksieApp ?: return
        val pending = goAsync()
        CoroutineScope(Dispatchers.IO).launch {
            try {
                PlannerAlarmScheduler.refreshAndArm(app)
            } finally {
                pending.finish()
            }
        }
    }
}

/** A reboot re-arms the planner's alarms from the on-phone
 *  cache, beside the DVR's own boot re-arm. */
class PlannerBootReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action == Intent.ACTION_BOOT_COMPLETED) {
            PlannerAlarmScheduler.rearmFromCache(context)
        }
    }
}
