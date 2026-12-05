package com.macksie.app.planner

import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId

/** The Reminders channel, shared by the wake ear and the
 *  on-device alarm receiver: one channel, plain name. */
object PlannerReminderChannel {
    const val ID = "reminders"
    const val NAME = "Reminders"
}

/** One alarm to arm: which item, its own words, when it fires
 *  (unix seconds). */
data class PlannedAlarm(val itemId: String, val words: String, val fireAtSeconds: Long)

/**
 * The on-device reminder clock's pure logic (run 7, item 2).
 *
 * The reliable path for a reminder is an alarm THIS phone holds,
 * computed from the planner data already on the phone — not the
 * Core's knock, which can only say "a reminder is due" and only
 * while the wake ear stands open. This object decides, for one
 * item, the next moment its remind time fires:
 *
 *  - a done plain item, an item with no remind time, and a
 *    one-shot item whose time has passed: nothing.
 *  - a daily/weekly item: its remind time rolled forward by its
 *    own period until it stands ahead of now.
 *  - a habit: its remind time-of-day carried to the next pattern
 *    day (weekdays; empty = every day), skipping a day already
 *    stamped done.
 *
 * [plan] bounds the armed set sanely: only fires inside the next
 * [WINDOW_DAYS] days, at most [MAX_ALARMS] alarms, soonest first.
 * Rebuild-on-refresh is the scheduler's rule (see
 * PlannerAlarmScheduler): every planner load or mutation re-plans
 * the whole set from current data, so a stale alarm never stands.
 */
object ReminderPlanner {

    const val WINDOW_DAYS = 7L
    const val MAX_ALARMS = 32
    private const val DAY_SECONDS = 86_400L

    /** Weekday int for a date, in the wire's shape: 0=Sunday..6=Saturday. */
    fun weekdayInt(date: LocalDate): Int = date.dayOfWeek.value % 7

    /** Is [date] one of the habit's pattern days? Empty = every day. */
    fun isPatternDay(weekdays: List<Int>, date: LocalDate): Boolean =
        weekdays.isEmpty() || weekdayInt(date) in weekdays

    fun nextFire(
        item: PlannerItem,
        isHabit: Boolean,
        nowSeconds: Long,
        zone: ZoneId = ZoneId.systemDefault(),
    ): Long? {
        val remind = item.remindAt ?: return null
        if (!isHabit && item.done) return null
        if (isHabit) return nextHabitFire(item, remind, nowSeconds, zone)
        return when (item.repeat) {
            "daily" -> rollForward(remind, nowSeconds, DAY_SECONDS)
            "weekly" -> rollForward(remind, nowSeconds, 7 * DAY_SECONDS)
            else -> remind.takeIf { it > nowSeconds }
        }
    }

    private fun rollForward(base: Long, nowSeconds: Long, step: Long): Long {
        if (base > nowSeconds) return base
        val steps = (nowSeconds - base) / step + 1
        return base + steps * step
    }

    private fun nextHabitFire(
        item: PlannerItem,
        remind: Long,
        nowSeconds: Long,
        zone: ZoneId,
    ): Long? {
        val remindZoned = Instant.ofEpochSecond(remind).atZone(zone)
        val timeOfDay = remindZoned.toLocalTime()
        val today = Instant.ofEpochSecond(nowSeconds).atZone(zone).toLocalDate()
        var date = maxOf(remindZoned.toLocalDate(), today)
        // A pattern repeats weekly at the widest, so a year of
        // looking is far more than enough; the bound only guards
        // a pattern that can never match (already filtered to
        // 0..6 at the wire, so it always matches within 7 days).
        repeat(370) {
            val candidate = date.atTime(timeOfDay).atZone(zone).toEpochSecond()
            val stampedDone = HabitDays.stampOf(date) in item.days
            if (candidate > nowSeconds && isPatternDay(item.weekdays, date) && !stampedDone) {
                return candidate
            }
            date = date.plusDays(1)
        }
        return null
    }

    /** The whole armed set from current on-device data. [habitListIds]
     *  names the lists whose items are habits. */
    fun plan(
        items: List<PlannerItem>,
        habitListIds: Set<String>,
        nowSeconds: Long,
        zone: ZoneId = ZoneId.systemDefault(),
    ): List<PlannedAlarm> {
        val horizon = nowSeconds + WINDOW_DAYS * DAY_SECONDS
        return items.mapNotNull { item ->
            nextFire(item, item.listId in habitListIds, nowSeconds, zone)
                ?.takeIf { it in (nowSeconds + 1)..horizon }
                ?.let { PlannedAlarm(item.id, item.words, it) }
        }.sortedBy { it.fireAtSeconds }.take(MAX_ALARMS)
    }
}
