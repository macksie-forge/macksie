package com.macksie.app.planner

import kotlinx.coroutines.delay
import java.time.LocalDate
import java.util.UUID

/** The sandbox planner: the whole road walked locally. */
class FakePlannerRepository : PlannerRepository {

    private val lists = mutableListOf<PlannerList>()
    private val items = mutableListOf<PlannerItem>()
    private var clock = 1_796_000_000L

    private fun openOf(list: PlannerList): Int {
        val today = LocalDate.now()
        return items.count { item ->
            item.listId == list.id &&
                if (list.isHabits) !item.doneTodayLocal(today) else !item.done
        }
    }

    private fun withOpen(list: PlannerList): PlannerList = list.copy(open = openOf(list))

    override suspend fun lists(): List<PlannerList> {
        delay(50)
        return lists.map { withOpen(it) }
    }

    override suspend fun createList(name: String, kind: String): PlannerList {
        delay(50)
        val clean = name.trim()
        require(clean.isNotEmpty()) { "A list's name is 1 to 60 letters." }
        require(kind == "list" || kind == "habits") { "A list's kind is list or habits." }
        val list = PlannerList(UUID.randomUUID().toString(), clean, kind, 0, ++clock)
        lists += list
        return list
    }

    override suspend fun detail(listId: String): PlannerDetail {
        delay(50)
        val list = lists.firstOrNull { it.id == listId }
            ?: throw IllegalStateException("No such list.")
        return PlannerDetail(withOpen(list), items.filter { it.listId == listId })
    }

    override suspend fun addItem(
        listId: String,
        words: String,
        dueAt: Long?,
        remindAt: Long?,
        repeat: String?,
        weekdays: List<Int>?,
    ): PlannerItem {
        delay(50)
        val list = lists.firstOrNull { it.id == listId }
            ?: throw IllegalStateException("No such list.")
        val clean = words.trim()
        require(clean.isNotEmpty()) { "An item's words are 1 to 200 letters." }
        if (list.isHabits && !repeat.isNullOrBlank() && repeat != "none") {
            throw IllegalStateException("A habit does not repeat. Its days are its record.")
        }
        val item = PlannerItem(
            id = UUID.randomUUID().toString(),
            listId = listId,
            words = clean,
            dueAt = dueAt,
            remindAt = remindAt,
            repeat = repeat ?: "none",
            weekdays = weekdays?.filter { it in 0..6 }?.distinct()?.sorted() ?: emptyList(),
            createdAt = ++clock,
        )
        items += item
        return item
    }

    override suspend fun editItem(itemId: String, edit: PlannerItemEdit): PlannerItem {
        delay(50)
        val index = items.indexOfFirst { it.id == itemId }
        if (index < 0) throw IllegalStateException("No such item.")
        val item = items[index]
        val clean = edit.words?.trim()
        if (clean != null) require(clean.isNotEmpty()) { "An item's words are 1 to 200 letters." }
        val updated = item.copy(
            words = clean ?: item.words,
            dueAt = if (edit.clearDue) null else edit.dueAt ?: item.dueAt,
            remindAt = if (edit.clearRemind) null else edit.remindAt ?: item.remindAt,
            repeat = edit.repeat ?: item.repeat,
            weekdays = edit.weekdays?.filter { it in 0..6 }?.distinct()?.sorted()
                ?: item.weekdays,
        )
        items[index] = updated
        return updated
    }

    override suspend fun markDone(itemId: String): PlannerDoneAnswer {
        delay(50)
        val index = items.indexOfFirst { it.id == itemId }
        if (index < 0) throw IllegalStateException("No such item.")
        val item = items[index]
        val list = lists.firstOrNull { it.id == item.listId }
        if (list?.isHabits == true) {
            val stamp = HabitDays.stampOf(LocalDate.now())
            val updated = item.copy(
                days = if (stamp in item.days) item.days else item.days + stamp,
                doneTodayCore = true,
            )
            items[index] = updated
            return PlannerDoneAnswer(updated, null)
        }
        val done = item.copy(done = true, doneAt = ++clock)
        items[index] = done
        var next: PlannerItem? = null
        if (item.repeat == "daily" || item.repeat == "weekly") {
            val step = if (item.repeat == "daily") 86_400L else 7 * 86_400L
            val base = item.dueAt ?: clock
            next = PlannerItem(
                id = UUID.randomUUID().toString(),
                listId = item.listId,
                words = item.words,
                dueAt = base + step,
                remindAt = item.remindAt?.plus(step),
                repeat = item.repeat,
                createdAt = ++clock,
            )
            items += next
        }
        return PlannerDoneAnswer(done, next)
    }

    override suspend fun markUndone(itemId: String): PlannerItem {
        delay(50)
        val index = items.indexOfFirst { it.id == itemId }
        if (index < 0) throw IllegalStateException("No such item.")
        val item = items[index]
        val list = lists.firstOrNull { it.id == item.listId }
        val updated = if (list?.isHabits == true) {
            val stamp = HabitDays.stampOf(LocalDate.now())
            item.copy(days = item.days - stamp, doneTodayCore = false)
        } else {
            item.copy(done = false, doneAt = null)
        }
        items[index] = updated
        return updated
    }

    override suspend fun removeItem(itemId: String) {
        delay(50)
        if (!items.removeAll { it.id == itemId }) throw IllegalStateException("No such item.")
    }

    override suspend fun renameList(listId: String, name: String): PlannerList {
        delay(50)
        val index = lists.indexOfFirst { it.id == listId }
        if (index < 0) throw IllegalStateException("No such list.")
        val clean = name.trim()
        require(clean.isNotEmpty()) { "A list's name is 1 to 60 letters." }
        val updated = lists[index].copy(name = clean)
        lists[index] = updated
        return withOpen(updated)
    }

    override suspend fun removeList(listId: String) {
        delay(50)
        if (!lists.removeAll { it.id == listId }) throw IllegalStateException("No such list.")
        items.removeAll { it.listId == listId }
    }
}
