package com.macksie.app.planner

import java.time.Instant
import java.time.LocalDate
import java.time.YearMonth
import java.time.ZoneId

/** One cell of the planner's month grid. */
data class CalendarCell(
    val date: LocalDate,
    val inMonth: Boolean,
    val dueCount: Int,
    val isHabitPatternDay: Boolean,
    val isToday: Boolean,
)

/**
 * The planner calendar's pure math (run 7, item 6): a month grid
 * over the planner data already on the phone — no new roads.
 * Weeks start on Monday; the grid is whole weeks, so its first
 * and last cells may stand in the neighbouring months (flagged
 * [CalendarCell.inMonth]). A day's marker is its count of items
 * DUE that day (by this phone's own day, the house day rule);
 * habit pattern days are marked apart, from the habit's weekdays
 * (empty = every day). Tapping a day lists its agenda: the items
 * due that day, plus the habits whose pattern day it is.
 */
object PlannerCalendar {

    fun monthGrid(
        month: YearMonth,
        items: List<PlannerItem>,
        habitListIds: Set<String>,
        today: LocalDate = LocalDate.now(),
        zone: ZoneId = ZoneId.systemDefault(),
    ): List<CalendarCell> {
        val first = month.atDay(1)
        // Monday-start: DayOfWeek.value is 1 (Mon) .. 7 (Sun).
        val start = first.minusDays((first.dayOfWeek.value - 1).toLong())
        val cells = ArrayList<CalendarCell>(42)
        var date = start
        while (true) {
            cells += CalendarCell(
                date = date,
                inMonth = YearMonth.from(date) == month,
                dueCount = items.count { dueOn(it, date, zone) },
                isHabitPatternDay = items.any {
                    it.listId in habitListIds && ReminderPlanner.isPatternDay(it.weekdays, date)
                },
                isToday = date == today,
            )
            date = date.plusDays(1)
            if (date.dayOfWeek.value == 1 && date.isAfter(month.atEndOfMonth())) break
        }
        return cells
    }

    /** Due on [date], by the phone's own local day. */
    fun dueOn(item: PlannerItem, date: LocalDate, zone: ZoneId = ZoneId.systemDefault()): Boolean {
        val due = item.dueAt ?: return false
        return Instant.ofEpochSecond(due).atZone(zone).toLocalDate() == date
    }

    /** The day's agenda: items due that day, then habits whose
     *  pattern day it is (a habit also due that day stands once,
     *  in its due place). */
    fun agendaForDay(
        items: List<PlannerItem>,
        habitListIds: Set<String>,
        date: LocalDate,
        zone: ZoneId = ZoneId.systemDefault(),
    ): List<PlannerItem> {
        val due = items.filter { dueOn(it, date, zone) }
        val habits = items.filter {
            it.listId in habitListIds && it !in due &&
                ReminderPlanner.isPatternDay(it.weekdays, date)
        }
        return due + habits
    }
}
