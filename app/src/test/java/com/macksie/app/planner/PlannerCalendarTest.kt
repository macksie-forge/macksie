package com.macksie.app.planner

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.YearMonth
import java.time.ZoneOffset

/** The planner calendar's pure math (run 7, item 6). */
class PlannerCalendarTest {

    private val zone = ZoneOffset.UTC
    private fun at(day: LocalDate, hour: Int = 20): Long =
        LocalDateTime.of(day, java.time.LocalTime.of(hour, 0)).toEpochSecond(ZoneOffset.UTC)

    private fun dueItem(id: String, dueDay: LocalDate, listId: String = "l-1") =
        PlannerItem(id = id, listId = listId, words = id, dueAt = at(dueDay))

    private fun habit(id: String, weekdays: List<Int>, listId: String = "h-1") =
        PlannerItem(id = id, listId = listId, words = id, weekdays = weekdays)

    @Test fun monthGridIsWholeMondayWeeks() {
        // November 2026 starts on a Sunday: the grid opens Mon 26 Oct.
        val cells = PlannerCalendar.monthGrid(
            YearMonth.of(2026, 11), emptyList(), emptySet(),
            today = LocalDate.of(2026, 11, 15), zone = zone,
        )
        assertEquals(0, cells.size % 7)
        assertEquals(LocalDate.of(2026, 10, 26), cells.first().date)
        assertEquals(1, cells.first().date.dayOfWeek.value) // Monday
        assertFalse(cells.first().inMonth)
        assertTrue(cells.any { it.date == LocalDate.of(2026, 11, 30) && it.inMonth })
        assertEquals(1, cells.count { it.isToday })
        // February 2027 starts on a Monday and has 28 days: exactly 4 weeks.
        val feb = PlannerCalendar.monthGrid(
            YearMonth.of(2027, 2), emptyList(), emptySet(),
            today = LocalDate.of(2027, 2, 1), zone = zone,
        )
        assertEquals(28, feb.size)
        assertEquals(LocalDate.of(2027, 2, 1), feb.first().date)
        assertEquals(LocalDate.of(2027, 2, 28), feb.last().date)
    }

    @Test fun dueDayMatchingCountsByLocalDay() {
        val day = LocalDate.of(2026, 11, 10)
        val items = listOf(
            dueItem("a", day), dueItem("b", day), dueItem("c", day.plusDays(1)),
            PlannerItem(id = "d", listId = "l-1", words = "d"),
        )
        val cells = PlannerCalendar.monthGrid(
            YearMonth.of(2026, 11), items, emptySet(), today = day, zone = zone,
        )
        assertEquals(2, cells.first { it.date == day }.dueCount)
        assertEquals(1, cells.first { it.date == day.plusDays(1) }.dueCount)
        assertEquals(0, cells.first { it.date == day.plusDays(2) }.dueCount)
        assertTrue(PlannerCalendar.dueOn(items[0], day, zone))
        assertFalse(PlannerCalendar.dueOn(items[0], day.plusDays(1), zone))
    }

    @Test fun habitPatternDaysMarkedFromWeekdays() {
        val mwf = habit("push", listOf(1, 3, 5))
        val cells = PlannerCalendar.monthGrid(
            YearMonth.of(2026, 11), listOf(mwf), setOf("h-1"),
            today = LocalDate.of(2026, 11, 15), zone = zone,
        )
        assertTrue(cells.first { it.date == LocalDate.of(2026, 11, 30) }.isHabitPatternDay) // Mon
        assertTrue(cells.first { it.date == LocalDate.of(2026, 11, 25) }.isHabitPatternDay) // Wed
        assertFalse(cells.first { it.date == LocalDate.of(2026, 11, 24) }.isHabitPatternDay) // Tue
    }

    @Test fun habitWithNoWeekdaysStandsEveryDay() {
        val daily = habit("walk", emptyList())
        val cells = PlannerCalendar.monthGrid(
            YearMonth.of(2026, 11), listOf(daily), setOf("h-1"),
            today = LocalDate.of(2026, 11, 15), zone = zone,
        )
        assertTrue(cells.all { it.isHabitPatternDay })
    }

    @Test fun agendaListsDueThenPatternHabitsOnce() {
        val day = LocalDate.of(2026, 11, 30) // Monday
        val dueHabit = habit("hd", listOf(1)).copy(dueAt = at(day))
        val patternHabit = habit("hp", listOf(1))
        val offHabit = habit("ho", listOf(2))
        val plainDue = dueItem("pd", day)
        val items = listOf(dueHabit, patternHabit, offHabit, plainDue)
        val agenda = PlannerCalendar.agendaForDay(items, setOf("h-1"), day, zone)
        assertEquals(listOf("hd", "pd", "hp"), agenda.map { it.id })
    }
}
