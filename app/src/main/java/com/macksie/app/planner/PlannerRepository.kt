package com.macksie.app.planner

/**
 * The planner roads on the home Core. Every road rides the
 * member session and acts only on the caller's own lists;
 * another member's id answers the same 404 sentence as an id
 * that does not stand. A refusal arrives in the Core's own
 * plain words and is carried back whole.
 */
interface PlannerRepository {
    suspend fun lists(): List<PlannerList>
    suspend fun createList(name: String, kind: String): PlannerList
    suspend fun detail(listId: String): PlannerDetail
    suspend fun addItem(
        listId: String,
        words: String,
        dueAt: Long? = null,
        remindAt: Long? = null,
        repeat: String? = null,
        weekdays: List<Int>? = null,
    ): PlannerItem
    /** Edit one item (run 7): any field the edit names changes;
     *  the rest stand. The answer is the updated item — and the
     *  face re-reads the list after mutating, per house lesson. */
    suspend fun editItem(itemId: String, edit: PlannerItemEdit): PlannerItem
    /** Done: a plain item stands done; a repeating item's next
     *  instance answers as `next`; a habit gets today stamped. */
    suspend fun markDone(itemId: String): PlannerDoneAnswer
    suspend fun markUndone(itemId: String): PlannerItem
    suspend fun removeItem(itemId: String)
    suspend fun renameList(listId: String, name: String): PlannerList
    suspend fun removeList(listId: String)
}
