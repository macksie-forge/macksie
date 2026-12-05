package com.macksie.app.planner

import kotlinx.coroutines.runBlocking
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.time.LocalDate
import java.time.ZoneOffset

class PlannerWireTest {

    private val listJson = """{"id":"l-1","name":"Bills","kind":"list","open":2,"created_at":1796000000}"""
    private val habitsJson = """{"id":"l-2","name":"Habits","kind":"habits","open":1,"created_at":1796000100}"""

    @Test fun listParses() {
        val list = PlannerWire.parseList(JSONObject(listJson))
        assertEquals("l-1", list.id); assertEquals("Bills", list.name)
        assertEquals("list", list.kind); assertEquals(2, list.open); assertFalse(list.isHabits)
    }

    @Test fun listsParseWithOpenCounts() {
        val lists = PlannerWire.parseLists(JSONObject("""{"lists":[$listJson,$habitsJson]}"""))
        assertEquals(2, lists.size); assertTrue(lists[1].isHabits); assertEquals(1, lists[1].open)
    }

    @Test fun plainItemParses() {
        val item = PlannerWire.parseItem(JSONObject(
            """{"id":"i-1","list_id":"l-1","words":"Pay the bill","done":true,"done_at":1796000200,"due_at":1796100000,"remind_at":null,"repeat":"weekly","created_at":1796000000}"""
        ))
        assertEquals("Pay the bill", item.words); assertTrue(item.done)
        assertEquals(1796000200L, item.doneAt); assertEquals(1796100000L, item.dueAt)
        assertNull(item.remindAt); assertEquals("weekly", item.repeat); assertTrue(item.days.isEmpty())
    }

    @Test fun habitItemParsesDaysAndDoneToday() {
        val item = PlannerWire.parseItem(JSONObject(
            """{"id":"i-2","list_id":"l-2","words":"Push-ups","days":["2026-11-28","2026-11-29"],"done_today":true,"due_at":null,"remind_at":null,"repeat":"none","created_at":1796000000}"""
        ))
        assertEquals(listOf("2026-11-28", "2026-11-29"), item.days); assertTrue(item.doneTodayCore)
        assertFalse(item.done)
    }

    @Test fun detailParses() {
        val detail = PlannerWire.parseDetail(JSONObject(
            """{"list":$habitsJson,"items":[{"id":"i-2","list_id":"l-2","words":"Push-ups","days":[],"done_today":false,"repeat":"none"}]}"""
        ))
        assertEquals("Habits", detail.list.name); assertEquals(1, detail.items.size)
    }

    @Test fun doneAnswerParsesNextInstance() {
        val answer = PlannerWire.parseDone(JSONObject(
            """{"item":{"id":"i-1","list_id":"l-1","words":"Water plants","done":true,"done_at":1796000200,"due_at":1796100000,"remind_at":null,"repeat":"daily","created_at":1},"next":{"id":"i-9","list_id":"l-1","words":"Water plants","done":false,"done_at":null,"due_at":1796186400,"remind_at":null,"repeat":"daily","created_at":2}}"""
        ))
        assertTrue(answer.item.done); assertEquals("i-9", answer.next?.id)
        assertEquals(1796186400L, answer.next?.dueAt)
    }

    @Test fun doneAnswerNullNext() {
        val answer = PlannerWire.parseDone(JSONObject(
            """{"item":{"id":"i-1","list_id":"l-1","words":"One off","done":true,"repeat":"none"},"next":null}"""
        ))
        assertNull(answer.next)
    }

    @Test fun bodiesArePlain() {
        val create = PlannerWire.buildCreateListBody("Bills", "list")
        assertEquals("Bills", create.getString("name")); assertEquals("list", create.getString("kind"))
        val add = PlannerWire.buildAddItemBody("Pay", dueAt = 123L, remindAt = null, repeat = "daily")
        assertEquals("Pay", add.getString("words")); assertEquals(123L, add.getLong("due_at"))
        assertFalse(add.has("remind_at")); assertEquals("daily", add.getString("repeat"))
        val plain = PlannerWire.buildAddItemBody("Pay")
        assertEquals(1, plain.length())
        val rename = PlannerWire.buildRenameBody("New name")
        assertEquals("New name", rename.getString("name"))
    }

    @Test fun habitRowRendersLast14DaysFromStamps() {
        val today = LocalDate.of(2026, 11, 29)
        val stones = HabitDays.lastDays(listOf("2026-11-29", "2026-11-27", "2026-11-16", "2020-01-01"), today)
        assertEquals(14, stones.size)
        assertEquals(LocalDate.of(2026, 11, 16), stones.first().date); assertTrue(stones.first().lit)
        assertEquals(today, stones.last().date); assertTrue(stones.last().isToday); assertTrue(stones.last().lit)
        assertEquals(3, stones.count { it.lit })
        assertFalse(stones[1].lit)
    }

    @Test fun localDayDecidesTheStones() {
        val today = LocalDate.of(2026, 11, 30)
        // The member's own day decides the stones: the phone offers
        // that day to the Core, and the Core stamps and counts by it,
        // so the local reading from the stamps is the one reading.
        assertFalse(HabitDays.doneTodayLocal(listOf("2026-11-29"), today))
        assertTrue(HabitDays.doneTodayLocal(listOf("2026-11-30"), today))
    }

    @Test fun dayPathOffersThePhonesDay() {
        assertEquals(
            "/api/v1/planner/lists?today=2026-11-30",
            PlannerWire.dayPath("/api/v1/planner/lists", LocalDate.of(2026, 11, 30)),
        )
        assertEquals(
            "/api/v1/planner/lists/l-1?today=2026-11-30",
            PlannerWire.dayPath("/api/v1/planner/lists/l-1", LocalDate.of(2026, 11, 30)),
        )
    }

    @Test fun pickedWordsReadBackPlainly() {
        // 1796068800 is Mon 30 Nov 2026, 20:00 in UTC.
        assertEquals("Mon 30 Nov 2026, 20:00", PlannerWords.pickedWords(1796068800L, ZoneOffset.UTC))
    }

    @Test fun wordsArePlain() {
        assertEquals("MY LISTS", PlannerWords.TITLE)
        assertEquals("Your lists and habits. Only you can see them.", PlannerWords.INTRO)
        assertEquals(
            "Your day is the day where you are. Your habits are counted by your day, not by a far-away clock.",
            PlannerWords.DAY_RULE,
        )
        assertTrue(PlannerWords.REMINDER_NOTE.contains("one knock"))
        assertEquals("Nothing open.", PlannerWords.openWords(0))
        assertEquals("2 open.", PlannerWords.openWords(2))
    }

    @Test fun habitWeekdaysParseAndRideTheBodies() {
        val item = PlannerWire.parseItem(JSONObject(
            """{"id":"i-3","list_id":"l-2","words":"Push-ups","weekdays":[5,1,3,3],"repeat":"none"}"""
        ))
        assertEquals(listOf(1, 3, 5), item.weekdays)
        val noDays = PlannerWire.parseItem(JSONObject(
            """{"id":"i-4","list_id":"l-2","words":"Walk","repeat":"none"}"""
        ))
        assertTrue(noDays.weekdays.isEmpty())
        val add = PlannerWire.buildAddItemBody("Push-ups", weekdays = listOf(5, 1, 3))
        val days = add.getJSONArray("weekdays")
        assertEquals(listOf(1, 3, 5), (0 until days.length()).map { days.getInt(it) })
        // No weekdays named: the field stays off the wire entirely.
        assertFalse(PlannerWire.buildAddItemBody("Walk").has("weekdays"))
        assertFalse(PlannerWire.buildAddItemBody("Walk", weekdays = emptyList()).has("weekdays"))
    }

    @Test fun editBodyCarriesOnlyWhatTheEditNames() {
        val wordsOnly = PlannerWire.buildEditItemBody(PlannerItemEdit(words = "New words"))
        assertEquals(1, wordsOnly.length())
        assertEquals("New words", wordsOnly.getString("words"))
        val full = PlannerWire.buildEditItemBody(
            PlannerItemEdit(dueAt = 111L, remindAt = 222L, repeat = "daily", weekdays = listOf(2, 4)),
        )
        assertEquals(111L, full.getLong("due_at")); assertEquals(222L, full.getLong("remind_at"))
        assertEquals("daily", full.getString("repeat"))
        assertEquals(2, full.getJSONArray("weekdays").length())
        // Clearing a time sends an explicit null.
        val cleared = PlannerWire.buildEditItemBody(PlannerItemEdit(clearDue = true, clearRemind = true))
        assertTrue(cleared.isNull("due_at")); assertTrue(cleared.isNull("remind_at"))
        // The answer reads bare or wrapped.
        val bare = PlannerWire.parseEditAnswer(JSONObject(
            """{"id":"i-1","list_id":"l-1","words":"Edited","repeat":"none"}"""
        ))
        assertEquals("Edited", bare.words)
        val wrapped = PlannerWire.parseEditAnswer(JSONObject(
            """{"item":{"id":"i-1","list_id":"l-1","words":"Wrapped","repeat":"none"}}"""
        ))
        assertEquals("Wrapped", wrapped.words)
    }

    @Test fun fakeEditChangesOnlyWhatItNames() = runBlocking {
        val fake = FakePlannerRepository()
        val habits = fake.createList("Habits", "habits")
        val habit = fake.addItem(habits.id, "Push-ups", remindAt = 500L)
        val edited = fake.editItem(habit.id, PlannerItemEdit(words = "Sit-ups", weekdays = listOf(1, 3, 5)))
        assertEquals("Sit-ups", edited.words)
        assertEquals(listOf(1, 3, 5), edited.weekdays)
        assertEquals(500L, edited.remindAt)
        val cleared = fake.editItem(habit.id, PlannerItemEdit(clearRemind = true))
        assertNull(cleared.remindAt)
        assertEquals("Sit-ups", cleared.words)
    }

    @Test fun reminderStandingLineIsPlain() {
        assertEquals("Reminders are set on this phone.", PlannerWords.reminderStandingLine(true))
        assertEquals(
            "Reminders may arrive late — exact alarms are off for Macksie.",
            PlannerWords.reminderStandingLine(false),
        )
    }

    @Test fun fakeRepeatBirthsNextAndHabitStampsOnce() = runBlocking {
        val fake = FakePlannerRepository()
        val list = fake.createList("Home", "list")
        val item = fake.addItem(list.id, "Water", dueAt = 1000L, repeat = "daily")
        val answer = fake.markDone(item.id)
        assertTrue(answer.item.done); assertEquals(87400L, answer.next?.dueAt)
        val detail = fake.detail(list.id)
        assertEquals(2, detail.items.size)
        val habits = fake.createList("Habits", "habits")
        val habit = fake.addItem(habits.id, "Walk")
        fake.markDone(habit.id); val second = fake.markDone(habit.id)
        assertEquals(1, second.item.days.size)
    }
}
