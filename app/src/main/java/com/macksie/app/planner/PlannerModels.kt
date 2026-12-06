package com.macksie.app.planner

import org.json.JSONObject
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale

/**
 * MY LISTS — the member's own day-book (completion item (i)):
 * plain lists and habits lists, held by the home Core at
 * /api/v1/planner. Only the owner can see them. A kid's lists
 * are the kid's own private business — there is no family gate
 * on these roads, in the Core or here.
 *
 * Wire shapes (core/src/routes/planner.rs + planner.rs):
 *  list  {id, name, kind: "list"|"habits", open, created_at}
 *  lists {lists: [list]}
 *  detail {list, items: [item]}
 *  plain item {id, list_id, words, done, done_at, due_at,
 *              remind_at, repeat, created_at}
 *  habit item {id, list_id, words, days: ["YYYY-MM-DD"],
 *              done_today, due_at, remind_at, repeat, created_at}
 *  done answer {item, next: item|null} — a repeating item's
 *              next instance stands as `next`.
 * Times are unix seconds. Parsed null-tolerantly, house style.
 */

data class PlannerList(
    val id: String,
    val name: String,
    val kind: String,
    val open: Int,
    val createdAt: Long,
) {
    val isHabits: Boolean get() = kind == "habits"
}

data class PlannerItem(
    val id: String,
    val listId: String,
    val words: String,
    val done: Boolean = false,
    val doneAt: Long? = null,
    val dueAt: Long? = null,
    val remindAt: Long? = null,
    val repeat: String = "none",
    val days: List<String> = emptyList(),
    /** Habit pattern days (run 7, additive): ints 0=Sunday..
     *  6=Saturday. Absent/empty = every day. Plain items ignore
     *  this; the Core stores it on habit items. */
    val weekdays: List<Int> = emptyList(),
    /** The Core's done_today, which now reads the member's own
     *  day — the day the phone offered it (see HabitDays). */
    val doneTodayCore: Boolean = false,
    val createdAt: Long = 0L,
) {
    /** Done today by THIS phone's own day, read from the stamps. */
    fun doneTodayLocal(today: LocalDate = LocalDate.now()): Boolean =
        HabitDays.doneTodayLocal(days, today)
}

data class PlannerDetail(val list: PlannerList, val items: List<PlannerItem>)

data class PlannerDoneAnswer(val item: PlannerItem, val next: PlannerItem?)

/** One day stone in a habit's row: a day, lit when stamped. */
data class DayStone(val date: LocalDate, val stamp: String, val lit: Boolean, val isToday: Boolean)

/**
 * The habit day-row logic, pure so the suites can pin it.
 * The row is the LAST [count] days ending on the member's OWN
 * local today. One day rule stands on both halves: a member's
 * day is the day where they are, as their phone reports it.
 * The phone offers its day to the Core (PlannerWire.dayPath),
 * the Core stamps and counts by that day, and the stones here
 * read the same day — so the stones and the Core agree.
 */
object HabitDays {
    private val FORMAT: DateTimeFormatter = DateTimeFormatter.ISO_LOCAL_DATE

    fun stampOf(date: LocalDate): String = date.format(FORMAT)

    fun parseStamp(stamp: String): LocalDate? =
        runCatching { LocalDate.parse(stamp.trim(), FORMAT) }.getOrNull()

    fun doneTodayLocal(days: Collection<String>, today: LocalDate = LocalDate.now()): Boolean =
        days.any { it.trim() == stampOf(today) }

    /** The last [count] days as stones, oldest first, today last. */
    fun lastDays(
        days: Collection<String>,
        today: LocalDate = LocalDate.now(),
        count: Int = 14,
    ): List<DayStone> {
        val stamped = days.map { it.trim() }.toSet()
        val first = today.minusDays((count - 1).toLong())
        return (0 until count).map { offset ->
            val date = first.plusDays(offset.toLong())
            val stamp = stampOf(date)
            DayStone(date = date, stamp = stamp, lit = stamp in stamped, isToday = date == today)
        }
    }
}

/** Plain words for the face, pinned by the suites. */
object PlannerWords {
    const val TITLE = "MY LISTS"
    const val INTRO = "Your lists and habits. Only you can see them."
    const val REMINDER_NOTE =
        "If you set a remind time, you get one knock when that time passes and the item is not done. The knock says no words."
    const val HABITS_INTRO = "Your days are shown as stones. A lit stone is a day you did it."
    const val DAY_RULE =
        "Your day is the day where you are. Your habits are counted by your day, not by a far-away clock."
    const val LIST_INTRO = "Your list. Only you can see it."
    /** The planner's honesty line (run 7): how reminders reach
     *  THIS phone, in plain words, read from whether exact
     *  alarms stand permitted for Macksie right now. */
    const val REMINDERS_ON_PHONE = "Reminders are set on this phone."
    const val REMINDERS_MAY_BE_LATE =
        "Reminders may arrive late — exact alarms are off for Macksie."

    fun reminderStandingLine(exactAlarmsAllowed: Boolean): String =
        if (exactAlarmsAllowed) REMINDERS_ON_PHONE else REMINDERS_MAY_BE_LATE

    /** The notification standing words (run 16): a reminder whose
     *  knock cannot be shown is a reminder that silently fails, so
     *  the planner says so in plain words, offers the allow button,
     *  and reads back any knocks that came due while it was off. */
    const val NOTIFICATIONS_OFF_LINE =
        "Notifications are off for Macksie on this phone, so a reminder cannot knock when its time comes. " +
            "Allow notifications and your reminders will reach you."
    const val NOTIFICATIONS_ALLOW = "ALLOW NOTIFICATIONS"
    const val NOTIFICATIONS_ON_NOTE = "Notifications are on. Your reminders will knock."
    const val NOTIFICATIONS_OFF_NOTE =
        "Notifications stayed off. The reminder is saved, but it cannot knock until notifications are allowed."

    fun missedKnocksWords(count: Int, lastWords: String): String =
        if (count == 1) {
            "One reminder came due while notifications were off, so it could not knock: \"$lastWords\"."
        } else {
            "$count reminders came due while notifications were off, so they could not knock. " +
                "The last one was: \"$lastWords\"."
        }

    /** A picked day and time, read back in plain words:
     *  "Mon 30 Nov 2026, 20:00". */
    fun pickedWords(epochSeconds: Long, zone: ZoneId = ZoneId.systemDefault()): String =
        Instant.ofEpochSecond(epochSeconds).atZone(zone)
            .format(DateTimeFormatter.ofPattern("EEE d MMM yyyy, HH:mm", Locale.US))

    fun openWords(open: Int): String = when (open) {
        0 -> "Nothing open."
        1 -> "1 open."
        else -> "$open open."
    }

    fun kindWords(kind: String): String = if (kind == "habits") "A habits list." else "A list."
}

/**
 * The notification-permission decision, pure so the suites can
 * pin it (run 16). Before Android 13 (API 33) an app showed its
 * notifications unless the member switched them off in Settings —
 * there is no permission to ask for. From Android 13 the app must
 * hold POST_NOTIFICATIONS or every knock is silently dropped by
 * the phone, so the planner asks at the one moment the member
 * plainly expects a knock: when a reminder is saved.
 */
object ReminderPermissionPolicy {

    enum class Standing { NOT_NEEDED, ALLOWED, OFF }

    fun standing(sdkInt: Int, permissionGranted: Boolean): Standing = when {
        sdkInt < 33 -> Standing.NOT_NEEDED
        permissionGranted -> Standing.ALLOWED
        else -> Standing.OFF
    }

    /** Ask when a reminder was just saved and the knock for it
     *  could not be shown. Saving anything else never asks. */
    fun shouldAskOnSave(sdkInt: Int, permissionGranted: Boolean, remindAt: Long?): Boolean =
        remindAt != null && standing(sdkInt, permissionGranted) == Standing.OFF
}

/**
 * The centre's buttons, in one place so the suites can pin
 * that MY LISTS stands in BOTH modes and the grown-up centre
 * is otherwise unchanged: grown-ups keep MY DEVICES and
 * MY FAMILY exactly as before, with MY LISTS beside them;
 * the kid's centre gains MY LISTS (a kid's lists are their
 * own private business).
 */
object CentreLists {
    val GROWN_UP_BUTTONS: List<String> =
        listOf("MY DEVICES", "MY FAMILY", "MY LISTS", "MY CONTACTS", "NOTIFICATIONS")
    val KID_BUTTONS: List<String> = listOf("MY LISTS", "NOTIFICATIONS")
}

object PlannerWire {

    /** A road that reads or counts by the day, with the phone's
     *  own day offered to the Core: path + "?today=YYYY-MM-DD".
     *  The Core stamps and counts by the day it is offered. */
    fun dayPath(path: String, today: LocalDate = LocalDate.now()): String =
        path + "?today=" + HabitDays.stampOf(today)

    private fun optLong(json: JSONObject, key: String): Long? =
        if (json.isNull(key)) null else json.optLong(key).takeIf { it > 0 }

    fun parseList(json: JSONObject): PlannerList = PlannerList(
        id = json.optString("id"),
        name = json.optString("name"),
        kind = json.optString("kind").ifBlank { "list" },
        open = if (json.isNull("open")) 0 else json.optInt("open"),
        createdAt = optLong(json, "created_at") ?: 0L,
    )

    fun parseLists(root: JSONObject): List<PlannerList> {
        val array = root.optJSONArray("lists") ?: return emptyList()
        return (0 until array.length()).mapNotNull { i ->
            array.optJSONObject(i)?.let { parseList(it) }
        }.filter { it.id.isNotBlank() }
    }

    fun parseItem(json: JSONObject): PlannerItem {
        val daysArray = json.optJSONArray("days")
        val days = if (daysArray == null) emptyList() else
            (0 until daysArray.length()).map { daysArray.optString(it) }.filter { it.isNotBlank() }
        val weekdaysArray = json.optJSONArray("weekdays")
        val weekdays = if (weekdaysArray == null) emptyList() else
            (0 until weekdaysArray.length()).map { weekdaysArray.optInt(it) }
                .filter { it in 0..6 }.distinct().sorted()
        return PlannerItem(
            id = json.optString("id"),
            listId = json.optString("list_id"),
            words = json.optString("words"),
            done = json.optBoolean("done"),
            doneAt = optLong(json, "done_at"),
            dueAt = optLong(json, "due_at"),
            remindAt = optLong(json, "remind_at"),
            repeat = json.optString("repeat").ifBlank { "none" },
            days = days,
            weekdays = weekdays,
            doneTodayCore = json.optBoolean("done_today"),
            createdAt = optLong(json, "created_at") ?: 0L,
        )
    }

    fun parseDetail(root: JSONObject): PlannerDetail {
        val list = parseList(root.optJSONObject("list") ?: JSONObject())
        val array = root.optJSONArray("items")
        val items = if (array == null) emptyList() else
            (0 until array.length()).mapNotNull { i -> array.optJSONObject(i)?.let { parseItem(it) } }
        return PlannerDetail(list, items)
    }

    /** The done answer: {item, next} — next is null when no
     *  new instance was born. */
    fun parseDone(root: JSONObject): PlannerDoneAnswer {
        val item = parseItem(root.optJSONObject("item") ?: root)
        val nextJson = if (root.isNull("next")) null else root.optJSONObject("next")
        return PlannerDoneAnswer(item, nextJson?.let { parseItem(it) })
    }

    fun buildCreateListBody(name: String, kind: String): JSONObject =
        JSONObject().put("name", name).put("kind", kind)

    fun buildRenameBody(name: String): JSONObject =
        JSONObject().put("name", name)

    /** Add-item body: words always; due/remind/repeat only
     *  when they stand (the Core reads absent as none). */
    fun buildAddItemBody(
        words: String,
        dueAt: Long? = null,
        remindAt: Long? = null,
        repeat: String? = null,
        weekdays: List<Int>? = null,
    ): JSONObject {
        val body = JSONObject().put("words", words)
        if (dueAt != null) body.put("due_at", dueAt)
        if (remindAt != null) body.put("remind_at", remindAt)
        if (!repeat.isNullOrBlank() && repeat != "none") body.put("repeat", repeat)
        if (!weekdays.isNullOrEmpty()) {
            val array = org.json.JSONArray()
            weekdays.filter { it in 0..6 }.distinct().sorted().forEach { array.put(it) }
            if (array.length() > 0) body.put("weekdays", array)
        }
        return body
    }

    /**
     * The edit body (run 7): POST /api/v1/planner/items/{id}/edit
     * with any of {words, due_at, remind_at, repeat, weekdays}.
     * A field the edit does not mention is not sent, and the Core
     * leaves it standing. Clearing a due/remind time sends an
     * explicit JSON null — the same null the read side already
     * treats as "no time stands".
     */
    fun buildEditItemBody(edit: PlannerItemEdit): JSONObject {
        val body = JSONObject()
        edit.words?.let { body.put("words", it) }
        if (edit.clearDue) body.put("due_at", JSONObject.NULL)
        else edit.dueAt?.let { body.put("due_at", it) }
        if (edit.clearRemind) body.put("remind_at", JSONObject.NULL)
        else edit.remindAt?.let { body.put("remind_at", it) }
        edit.repeat?.let { body.put("repeat", it) }
        edit.weekdays?.let { days ->
            val array = org.json.JSONArray()
            days.filter { it in 0..6 }.distinct().sorted().forEach { array.put(it) }
            body.put("weekdays", array)
        }
        return body
    }

    /** An edit answer is the updated item — bare, or wrapped as
     *  {item: ...}; both readings stand. */
    fun parseEditAnswer(root: JSONObject): PlannerItem =
        parseItem(root.optJSONObject("item") ?: root)
}

/**
 * One item edit, as the face builds it (run 7). A null field
 * means "leave it standing"; [clearDue]/[clearRemind] mean
 * "take the time away". [weekdays] is the habit's whole new
 * pattern (empty = every day), sent whenever it stands non-null.
 */
data class PlannerItemEdit(
    val words: String? = null,
    val dueAt: Long? = null,
    val clearDue: Boolean = false,
    val remindAt: Long? = null,
    val clearRemind: Boolean = false,
    val repeat: String? = null,
    val weekdays: List<Int>? = null,
)
