package com.macksie.app.planner

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.ZoneOffset

/** The on-device reminder clock's pure logic (run 7, item 2). */
class ReminderPlannerTest {

    private val zone = ZoneOffset.UTC
    private fun at(day: LocalDate, hour: Int = 9): Long =
        LocalDateTime.of(day, java.time.LocalTime.of(hour, 0)).toEpochSecond(ZoneOffset.UTC)

    // Mon 30 Nov 2026, 08:00 UTC.
    private val monday = LocalDate.of(2026, 11, 30)
    private val now = at(monday, 8)

    private fun item(
        remind: Long?,
        repeat: String = "none",
        done: Boolean = false,
        days: List<String> = emptyList(),
        weekdays: List<Int> = emptyList(),
    ) = PlannerItem(
        id = "i-1", listId = "l-1", words = "Water",
        done = done, remindAt = remind, repeat = repeat,
        days = days, weekdays = weekdays,
    )

    @Test fun oneShotAheadFires() {
        assertEquals(at(monday, 10), ReminderPlanner.nextFire(item(at(monday, 10)), false, now, zone))
    }

    @Test fun pastOneShotSchedulesNothing() {
        assertNull(ReminderPlanner.nextFire(item(at(monday, 7)), false, now, zone))
        assertNull(ReminderPlanner.nextFire(item(at(monday, 8)), false, now, zone))
    }

    @Test fun doneItemSchedulesNothing() {
        assertNull(ReminderPlanner.nextFire(item(at(monday, 10), done = true), false, now, zone))
    }

    @Test fun noRemindTimeSchedulesNothing() {
        assertNull(ReminderPlanner.nextFire(item(null), false, now, zone))
    }

    @Test fun dailyRollsForwardToTodayThenTomorrow() {
        // Remind stood yesterday at 9: today 9 is still ahead.
        assertEquals(
            at(monday, 9),
            ReminderPlanner.nextFire(item(at(monday.minusDays(1), 9), repeat = "daily"), false, now, zone),
        )
        // Remind stood today at 7 (passed): tomorrow at 7.
        assertEquals(
            at(monday.plusDays(1), 7),
            ReminderPlanner.nextFire(item(at(monday, 7), repeat = "daily"), false, now, zone),
        )
    }

    @Test fun weeklyRollsForwardByWeeks() {
        assertEquals(
            at(monday.plusDays(7), 7),
            ReminderPlanner.nextFire(item(at(monday, 7), repeat = "weekly"), false, now, zone),
        )
        assertEquals(
            at(monday.plusDays(3), 9),
            ReminderPlanner.nextFire(item(at(monday.minusDays(4), 9), repeat = "weekly"), false, now, zone),
        )
    }

    @Test fun habitEveryDayUsesRemindTimeOfDay() {
        // No weekdays = every day: today at 9 still ahead.
        assertEquals(at(monday, 9), ReminderPlanner.nextFire(item(at(monday, 9)), true, now, zone))
        // Passed today: tomorrow.
        assertEquals(
            at(monday.plusDays(1), 7),
            ReminderPlanner.nextFire(item(at(monday, 7)), true, now, zone),
        )
    }

    @Test fun habitPatternMonWedFriRollsToNextPatternDay() {
        val mwf = listOf(1, 3, 5)
        // Monday (today) at 9, ahead: fires today.
        assertEquals(
            at(monday, 9),
            ReminderPlanner.nextFire(item(at(monday, 9), weekdays = mwf), true, now, zone),
        )
        // Monday at 7 passed: next pattern day is Wednesday.
        assertEquals(
            at(LocalDate.of(2026, 12, 2), 7),
            ReminderPlanner.nextFire(item(at(monday, 7), weekdays = mwf), true, now, zone),
        )
        // From Wednesday at 7 passed: Friday.
        val wedNow = at(LocalDate.of(2026, 12, 2), 8)
        assertEquals(
            at(LocalDate.of(2026, 12, 4), 7),
            ReminderPlanner.nextFire(item(at(monday, 7), weekdays = mwf), true, wedNow, zone),
        )
        // From Friday at 7 passed: Monday.
        val friNow = at(LocalDate.of(2026, 12, 4), 8)
        assertEquals(
            at(LocalDate.of(2026, 12, 7), 7),
            ReminderPlanner.nextFire(item(at(monday, 7), weekdays = mwf), true, friNow, zone),
        )
    }

    @Test fun habitDoneTodayRollsToNextPatternDay() {
        val stamped = item(
            at(monday, 9),
            days = listOf("2026-11-30"),
            weekdays = listOf(1, 3, 5),
        )
        assertEquals(
            at(LocalDate.of(2026, 12, 2), 9),
            ReminderPlanner.nextFire(stamped, true, now, zone),
        )
    }

    @Test fun planBoundsWindowAndCapAndSkipsDone() {
        val items = (1..40).map { n ->
            PlannerItem(
                id = "i-$n", listId = "l-1", words = "W$n",
                remindAt = now + n * 3600L,
            )
        }
        val planned = ReminderPlanner.plan(items, emptySet(), now, zone)
        assertEquals(ReminderPlanner.MAX_ALARMS, planned.size)
        assertTrue(planned.all { it.fireAtSeconds in (now + 1)..(now + 7 * 86_400L) })
        assertEquals(planned.sortedBy { it.fireAtSeconds }, planned)
        // Beyond the 7-day window: nothing.
        val far = listOf(PlannerItem(id = "x", listId = "l-1", words = "Far", remindAt = now + 8 * 86_400L))
        assertTrue(ReminderPlanner.plan(far, emptySet(), now, zone).isEmpty())
    }

    @Test fun weekdayIntsMatchTheWireShape() {
        assertEquals(0, ReminderPlanner.weekdayInt(LocalDate.of(2026, 11, 29))) // Sunday
        assertEquals(1, ReminderPlanner.weekdayInt(monday))
        assertEquals(6, ReminderPlanner.weekdayInt(LocalDate.of(2026, 12, 5))) // Saturday
    }
}
