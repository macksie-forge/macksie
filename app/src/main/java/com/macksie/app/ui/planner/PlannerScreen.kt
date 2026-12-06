package com.macksie.app.ui.planner
import com.macksie.app.ui.theme.MacksieTextField
import com.macksie.app.ui.theme.MacksieButton
import com.macksie.app.ui.theme.MacksieTextButton
import com.macksie.app.ui.theme.MacksieSecondaryButton

import android.Manifest
import android.app.DatePickerDialog
import android.app.TimePickerDialog
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.core.content.ContextCompat
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.dp
import com.macksie.app.MacksieApp
import com.macksie.app.planner.HabitDays
import com.macksie.app.planner.PlannerAlarmScheduler
import com.macksie.app.planner.PlannerCalendar
import com.macksie.app.planner.PlannerDetail
import com.macksie.app.planner.PlannerItem
import com.macksie.app.planner.PlannerItemEdit
import com.macksie.app.planner.PlannerList
import com.macksie.app.planner.PlannerWords
import com.macksie.app.planner.ReminderPermissionPolicy
import com.macksie.app.planner.ReminderPlanner
import java.time.YearMonth
import java.time.format.DateTimeFormatter
import com.macksie.app.ui.theme.GoldBright
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.VioletPale
import kotlinx.coroutines.launch
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.LocalTime
import java.time.ZoneId
import java.util.Calendar

/**
 * MY LISTS — the member's own day-book, at the centre.
 * "Your lists and habits. Only you can see them."
 * Lists stand as rows with their open counts. A list's items
 * stand as rows with a big DONE button (a button, not a box).
 * A habits list shows each habit's last 14 days as stones,
 * lit when stamped, read by this phone's own day.
 * If a remind time is set, the Core sends one knock when the
 * time passes and the item is not done — the app only sets
 * the time, and the face says so in plain words.
 */

private enum class DueChoice(val label: String) {
    NONE("NO DUE DAY"), TODAY("DUE TODAY"), TOMORROW("DUE TOMORROW"), WEEK("DUE IN 7 DAYS");

    fun at(): Long? = when (this) {
        NONE -> null
        TODAY -> atDay(LocalDate.now())
        TOMORROW -> atDay(LocalDate.now().plusDays(1))
        WEEK -> atDay(LocalDate.now().plusDays(7))
    }

    private fun atDay(day: LocalDate): Long =
        LocalDateTime.of(day, LocalTime.of(20, 0))
            .atZone(ZoneId.systemDefault()).toEpochSecond()
}

private enum class RemindChoice(val label: String) {
    NONE("NO REMINDER"), HOUR("IN 1 HOUR"), MORNING("TOMORROW AT 9 IN THE MORNING"), DAY("IN 1 DAY");

    fun at(): Long? = when (this) {
        NONE -> null
        HOUR -> System.currentTimeMillis() / 1000 + 3600
        MORNING -> LocalDateTime.of(LocalDate.now().plusDays(1), LocalTime.of(9, 0))
            .atZone(ZoneId.systemDefault()).toEpochSecond()
        DAY -> System.currentTimeMillis() / 1000 + 86_400
    }
}

private enum class RepeatChoice(val label: String, val wire: String?) {
    NONE("NO REPEAT", null), DAILY("EVERY DAY", "daily"), WEEKLY("EVERY WEEK", "weekly")
}

/** The day, then the clock — the system's own pickers (the
 *  meetings idiom). The clock opens at [seedHour]:[seedMinute]. */
private fun pickDayAndTime(
    context: Context,
    seedHour: Int,
    seedMinute: Int,
    onPicked: (Long) -> Unit,
) {
    val now = Calendar.getInstance()
    DatePickerDialog(
        context,
        { _, year, month, day ->
            TimePickerDialog(
                context,
                { _, hour, minute ->
                    val cal = Calendar.getInstance().apply {
                        set(year, month, day, hour, minute, 0)
                        set(Calendar.MILLISECOND, 0)
                    }
                    onPicked(cal.timeInMillis / 1000)
                },
                seedHour, seedMinute, true,
            ).show()
        },
        now.get(Calendar.YEAR), now.get(Calendar.MONTH), now.get(Calendar.DAY_OF_MONTH),
    ).show()
}

@Composable
fun PlannerScreen(onBack: () -> Unit) {
    val app = LocalContext.current.applicationContext as MacksieApp
    val repo = app.plannerRepository
    val scope = rememberCoroutineScope()

    var lists by remember { mutableStateOf<List<PlannerList>?>(null) }
    var open by remember { mutableStateOf<PlannerDetail?>(null) }
    var note by remember { mutableStateOf<String?>(null) }
    var newName by remember { mutableStateOf("") }
    var newKind by remember { mutableStateOf("list") }

    fun reload() {
        scope.launch {
            // Every load or mutation rebuilds the on-device
            // reminder alarms from current data (run 7, item 2:
            // rebuild-on-refresh — no stale alarm ever stands).
            scope.launch { PlannerAlarmScheduler.refreshAndArm(app) }
            runCatching { repo.lists() }.fold(
                onSuccess = { lists = it },
                onFailure = { note = it.message ?: "Your lists could not be read." },
            )
            val current = open
            if (current != null) {
                runCatching { repo.detail(current.list.id) }.fold(
                    onSuccess = { open = it },
                    onFailure = { open = null },
                )
            }
        }
    }

    LaunchedEffect(Unit) { reload() }

    Column(
        modifier = Modifier.fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 24.dp, vertical = 16.dp),
    ) {
        MacksieButton(onClick = {
            if (open != null) { open = null; reload() } else onBack()
        }) { Text(if (open != null) "← MY LISTS" else "← THE CENTRE") }
        Spacer(Modifier.height(16.dp))

        val detail = open
        if (detail == null) {
            Text(PlannerWords.TITLE, style = MaterialTheme.typography.titleLarge, color = GoldPale)
            Spacer(Modifier.height(6.dp))
            Text(PlannerWords.INTRO, style = MaterialTheme.typography.bodyMedium, color = VioletPale)
            note?.let {
                Spacer(Modifier.height(8.dp))
                Text(it, style = MaterialTheme.typography.bodySmall, color = GoldBright)
            }
            Spacer(Modifier.height(16.dp))
            val standing = lists
            if (standing == null) {
                Text("Your lists are being read…", style = MaterialTheme.typography.bodySmall, color = VioletPale)
            } else if (standing.isEmpty()) {
                Text("You have no lists yet.", style = MaterialTheme.typography.bodyMedium, color = VioletPale)
            } else {
                standing.forEach { list ->
                    Row(modifier = Modifier.fillMaxWidth()) {
                        MacksieButton(
                            onClick = {
                                scope.launch {
                                    runCatching { repo.detail(list.id) }.fold(
                                        onSuccess = { open = it },
                                        onFailure = { note = it.message ?: "That list could not be read." },
                                    )
                                }
                            },
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            Text("${list.name} — ${PlannerWords.kindWords(list.kind)} ${PlannerWords.openWords(list.open)}")
                        }
                    }
                    Spacer(Modifier.height(8.dp))
                }
            }

            Spacer(Modifier.height(20.dp))
            Text("NEW LIST", style = MaterialTheme.typography.titleMedium, color = GoldBright)
            Spacer(Modifier.height(6.dp))
            Text("Make a new list. Give it a name, then say what kind it is.", style = MaterialTheme.typography.bodyMedium, color = VioletPale)
            Spacer(Modifier.height(8.dp))
            MacksieTextField(
                value = newName, onValueChange = { newName = it.take(60) },
                label = "The name", singleLine = true,
                modifier = Modifier.fillMaxWidth(),
            )
            Spacer(Modifier.height(8.dp))
            Row {
                MacksieButton(onClick = { newKind = "list" }) {
                    Text(if (newKind == "list") "▸ A LIST" else "A LIST")
                }
                Spacer(Modifier.width(8.dp))
                MacksieButton(onClick = { newKind = "habits" }) {
                    Text(if (newKind == "habits") "▸ A HABITS LIST" else "A HABITS LIST")
                }
            }
            Spacer(Modifier.height(8.dp))
            MacksieButton(
                onClick = {
                    val name = newName.trim()
                    if (name.isEmpty()) return@MacksieButton
                    scope.launch {
                        runCatching { repo.createList(name, newKind) }.fold(
                            onSuccess = { newName = ""; note = "Made. ${it.name} stands." },
                            onFailure = { note = it.message ?: "The list could not be made." },
                        )
                        reload()
                    }
                },
                modifier = Modifier.fillMaxWidth(),
            ) { Text("MAKE THE LIST") }
        } else {
            PlannerListFace(
                detail = detail,
                note = note,
                onNote = { note = it },
                onChanged = { reload() },
                onOpenDetail = { open = it },
                onGone = { open = null; reload() },
            )
        }
    }
}

@Composable
private fun PlannerListFace(
    detail: PlannerDetail,
    note: String?,
    onNote: (String?) -> Unit,
    onChanged: () -> Unit,
    onOpenDetail: (PlannerDetail) -> Unit,
    onGone: () -> Unit,
) {
    val context = LocalContext.current
    val app = context.applicationContext as MacksieApp
    val repo = app.plannerRepository
    val scope = rememberCoroutineScope()
    val list = detail.list
    val habits = list.isHabits
    var editing by remember(list.id) { mutableStateOf<PlannerItem?>(null) }
    var showCalendar by remember(list.id) { mutableStateOf(false) }

    // Notifications are asked for in context (run 16), the Wake
    // screen's pattern: at the moment a reminder is saved and this
    // phone could not show its knock — never at first launch, and
    // never skipped in silence. Before this, the planner never
    // asked at all, so on Android 13+ every knock was dropped.
    var permissionGranted by remember(list.id) {
        mutableStateOf(
            Build.VERSION.SDK_INT < 33 ||
                ContextCompat.checkSelfPermission(
                    context, Manifest.permission.POST_NOTIFICATIONS,
                ) == PackageManager.PERMISSION_GRANTED,
        )
    }
    var notificationsAllowed by remember(list.id) {
        mutableStateOf(PlannerAlarmScheduler.notificationsAllowed(context))
    }
    val notificationLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.RequestPermission(),
    ) { granted ->
        permissionGranted = granted
        notificationsAllowed = PlannerAlarmScheduler.notificationsAllowed(context)
        onNote(
            if (notificationsAllowed) PlannerWords.NOTIFICATIONS_ON_NOTE
            else PlannerWords.NOTIFICATIONS_OFF_NOTE,
        )
    }
    fun askNotificationsIfNeeded(remindAt: Long?) {
        if (ReminderPermissionPolicy.shouldAskOnSave(Build.VERSION.SDK_INT, permissionGranted, remindAt)) {
            notificationLauncher.launch(Manifest.permission.POST_NOTIFICATIONS)
        }
    }
    var missedSeen by remember(list.id) { mutableStateOf(0) }
    @Suppress("UNUSED_EXPRESSION") missedSeen
    val missedKnocks = PlannerAlarmScheduler.missedKnocks(context)

    Text(list.name, style = MaterialTheme.typography.titleLarge, color = GoldPale)
    Spacer(Modifier.height(6.dp))
    Text(
        if (habits) PlannerWords.HABITS_INTRO else PlannerWords.LIST_INTRO,
        style = MaterialTheme.typography.bodyMedium, color = VioletPale,
    )
    if (habits) {
        Spacer(Modifier.height(6.dp))
        Text(PlannerWords.DAY_RULE, style = MaterialTheme.typography.bodySmall, color = VioletPale)
    }
    Spacer(Modifier.height(6.dp))
    Text(PlannerWords.REMINDER_NOTE, style = MaterialTheme.typography.bodySmall, color = VioletPale)
    Spacer(Modifier.height(6.dp))
    // The honesty line (run 7, item 3): how reminders reach THIS
    // phone, read from whether exact alarms stand permitted now.
    Text(
        PlannerWords.reminderStandingLine(PlannerAlarmScheduler.exactAlarmsAllowed(context)),
        style = MaterialTheme.typography.bodySmall, color = GoldBright,
    )
    // The notification standing (run 16): if this phone cannot
    // show a knock, the face says so in plain words and offers
    // the allow button — and any knock that already came due
    // while it was off is read back, not lost.
    if (!notificationsAllowed) {
        Spacer(Modifier.height(6.dp))
        Text(
            PlannerWords.NOTIFICATIONS_OFF_LINE,
            style = MaterialTheme.typography.bodySmall, color = GoldBright,
        )
        if (Build.VERSION.SDK_INT >= 33 && !permissionGranted) {
            Spacer(Modifier.height(6.dp))
            MacksieSecondaryButton(onClick = {
                notificationLauncher.launch(Manifest.permission.POST_NOTIFICATIONS)
            }) { Text(PlannerWords.NOTIFICATIONS_ALLOW) }
        }
    }
    if (missedKnocks != null) {
        Spacer(Modifier.height(6.dp))
        Text(
            PlannerWords.missedKnocksWords(missedKnocks.count, missedKnocks.lastWords),
            style = MaterialTheme.typography.bodySmall, color = GoldBright,
        )
        MacksieTextButton(onClick = {
            PlannerAlarmScheduler.clearMissedKnocks(context)
            missedSeen++
        }) { Text("OK") }
    }
    note?.let {
        Spacer(Modifier.height(8.dp))
        Text(it, style = MaterialTheme.typography.bodySmall, color = GoldBright)
    }
    Spacer(Modifier.height(16.dp))

    editing?.let { item ->
        ItemEditPanel(
            item = item,
            habits = habits,
            onNote = onNote,
            onChanged = onChanged,
            onClose = { editing = null },
        )
        Spacer(Modifier.height(16.dp))
    }

    Row {
        MacksieButton(onClick = { showCalendar = false }) {
            Text(if (!showCalendar) "▸ LIST" else "LIST")
        }
        Spacer(Modifier.width(8.dp))
        MacksieButton(onClick = { showCalendar = true }) {
            Text(if (showCalendar) "▸ CALENDAR" else "CALENDAR")
        }
    }
    Spacer(Modifier.height(12.dp))

    if (showCalendar) {
        PlannerCalendarFace(
            detail = detail,
            habits = habits,
            onEdit = { editing = it },
        )
    } else if (detail.items.isEmpty()) {
        Text("Nothing stands here yet.", style = MaterialTheme.typography.bodyMedium, color = VioletPale)
    } else {
        detail.items.forEach { item ->
            if (habits) {
                HabitRow(item = item, onNote = onNote, onChanged = onChanged, onEdit = { editing = item })
            } else {
                PlainItemRow(item = item, onNote = onNote, onChanged = onChanged, onOpenDetail = onOpenDetail, currentListId = list.id, onEdit = { editing = item })
            }
            Spacer(Modifier.height(12.dp))
        }
    }

    // ADD AN ITEM
    Spacer(Modifier.height(12.dp))
    Text("ADD AN ITEM", style = MaterialTheme.typography.titleMedium, color = GoldBright)
    Spacer(Modifier.height(6.dp))
    Text("Write the item in plain words. The rest is your choice.", style = MaterialTheme.typography.bodyMedium, color = VioletPale)
    var words by remember(list.id) { mutableStateOf("") }
    var due by remember(list.id) { mutableStateOf(DueChoice.NONE) }
    var remind by remember(list.id) { mutableStateOf(RemindChoice.NONE) }
    var duePicked by remember(list.id) { mutableStateOf<Long?>(null) }
    var remindPicked by remember(list.id) { mutableStateOf<Long?>(null) }
    var repeat by remember(list.id) { mutableStateOf(RepeatChoice.NONE) }
    Spacer(Modifier.height(8.dp))
    MacksieTextField(singleLine = false,
        value = words, onValueChange = { words = it.take(200) },
        label = "The words",
        modifier = Modifier.fillMaxWidth(),
    )
    if (!habits) {
        Spacer(Modifier.height(8.dp))
        Text("Due day", style = MaterialTheme.typography.bodySmall, color = GoldPale)
        Row {
            DueChoice.entries.forEach { choice ->
                MacksieSecondaryButton(onClick = { due = choice; duePicked = null }) {
                    Text(if (due == choice) "▸ ${choice.label}" else choice.label)
                }
                Spacer(Modifier.width(6.dp))
            }
        }
        Spacer(Modifier.height(8.dp))
        MacksieSecondaryButton(onClick = {
            pickDayAndTime(context, 20, 0) { duePicked = it }
        }) { Text("PICK A DAY AND TIME") }
        duePicked?.let {
            Spacer(Modifier.height(6.dp))
            Text("Due: ${PlannerWords.pickedWords(it)}.", style = MaterialTheme.typography.bodySmall, color = GoldBright)
        }
        Spacer(Modifier.height(8.dp))
        Text("Repeat", style = MaterialTheme.typography.bodySmall, color = GoldPale)
        Row {
            RepeatChoice.entries.forEach { choice ->
                MacksieSecondaryButton(onClick = { repeat = choice }) {
                    Text(if (repeat == choice) "▸ ${choice.label}" else choice.label)
                }
                Spacer(Modifier.width(6.dp))
            }
        }
    }
    var habitWeekdays by remember(list.id) { mutableStateOf<Set<Int>>(emptySet()) }
    if (habits) {
        Spacer(Modifier.height(8.dp))
        Text("Days", style = MaterialTheme.typography.bodySmall, color = GoldPale)
        Text(
            "Pick the days this habit stands on. No days picked means every day.",
            style = MaterialTheme.typography.bodySmall, color = VioletPale,
        )
        Spacer(Modifier.height(4.dp))
        WeekdayChips(selected = habitWeekdays, onToggle = { day ->
            habitWeekdays = if (day in habitWeekdays) habitWeekdays - day else habitWeekdays + day
        })
    }
    Spacer(Modifier.height(8.dp))
    Text("Remind me", style = MaterialTheme.typography.bodySmall, color = GoldPale)
    Row {
        RemindChoice.entries.forEach { choice ->
            MacksieSecondaryButton(onClick = { remind = choice; remindPicked = null }) {
                Text(if (remind == choice) "▸ ${choice.label}" else choice.label)
            }
            Spacer(Modifier.width(6.dp))
        }
    }
    Spacer(Modifier.height(8.dp))
    MacksieSecondaryButton(onClick = {
        val nowTime = LocalTime.now()
        pickDayAndTime(context, nowTime.hour, nowTime.minute) { remindPicked = it }
    }) { Text("PICK A DAY AND TIME") }
    remindPicked?.let {
        Spacer(Modifier.height(6.dp))
        Text("Remind: ${PlannerWords.pickedWords(it)}.", style = MaterialTheme.typography.bodySmall, color = GoldBright)
    }
    Spacer(Modifier.height(8.dp))
    MacksieButton(
        onClick = {
            val text = words.trim()
            if (text.isEmpty()) return@MacksieButton
            val remindAt = remindPicked ?: remind.at()
            scope.launch {
                runCatching {
                    repo.addItem(
                        list.id, text, duePicked ?: due.at(), remindAt,
                        if (habits) null else repeat.wire,
                        if (habits) habitWeekdays.sorted() else null,
                    )
                }.fold(
                    onSuccess = {
                        words = ""
                        onNote("Added. ${it.words} stands.")
                        // A reminder was just saved: if its knock
                        // could not be shown, ask right now (run 16).
                        askNotificationsIfNeeded(remindAt)
                    },
                    onFailure = { onNote(it.message ?: "The item could not be added.") },
                )
                onChanged()
            }
        },
        modifier = Modifier.fillMaxWidth(),
    ) { Text("ADD IT") }

    // RENAME + REMOVE THE LIST
    Spacer(Modifier.height(24.dp))
    Text("THE LIST ITSELF", style = MaterialTheme.typography.titleMedium, color = GoldBright)
    var renameText by remember(list.id) { mutableStateOf(list.name) }
    Spacer(Modifier.height(8.dp))
    MacksieTextField(
        value = renameText, onValueChange = { renameText = it.take(60) },
        label = "A new name", singleLine = true,
        modifier = Modifier.fillMaxWidth(),
    )
    Spacer(Modifier.height(8.dp))
    MacksieButton(onClick = {
        val name = renameText.trim()
        if (name.isEmpty()) return@MacksieButton
        scope.launch {
            runCatching { repo.renameList(list.id, name) }.fold(
                onSuccess = { onNote("Renamed. ${it.name} stands.") },
                onFailure = { onNote(it.message ?: "The list could not be renamed.") },
            )
            onChanged()
        }
    }) { Text("RENAME") }
    var removeAsk by remember(list.id) { mutableStateOf(false) }
    Spacer(Modifier.height(12.dp))
    if (!removeAsk) {
        MacksieSecondaryButton(onClick = { removeAsk = true }) { Text("REMOVE THIS LIST") }
    } else {
        Text("Remove this list and all its items? This cannot be undone.", style = MaterialTheme.typography.bodyMedium, color = GoldBright)
        Spacer(Modifier.height(8.dp))
        Row {
            MacksieButton(onClick = {
                scope.launch {
                    runCatching { repo.removeList(list.id) }.fold(
                        onSuccess = { onGone() },
                        onFailure = { onNote(it.message ?: "The list could not be removed."); removeAsk = false },
                    )
                }
            }) { Text("YES, REMOVE IT") }
            Spacer(Modifier.width(8.dp))
            MacksieSecondaryButton(onClick = { removeAsk = false }) { Text("NO, KEEP IT") }
        }
    }
}

@Composable
private fun PlainItemRow(
    item: PlannerItem,
    onNote: (String?) -> Unit,
    onChanged: () -> Unit,
    onOpenDetail: (PlannerDetail) -> Unit,
    currentListId: String,
    onEdit: () -> Unit = {},
) {
    val app = LocalContext.current.applicationContext as MacksieApp
    val repo = app.plannerRepository
    val scope = rememberCoroutineScope()
    var removeAsk by remember(item.id) { mutableStateOf(false) }
    Column(modifier = Modifier.fillMaxWidth()) {
        Text(
            item.words,
            style = MaterialTheme.typography.bodyLarge,
            color = if (item.done) VioletPale else GoldPale,
            textDecoration = if (item.done) TextDecoration.LineThrough else TextDecoration.None,
        )
        if (item.repeat != "none") {
            Text(
                if (item.repeat == "daily") "Repeats every day." else "Repeats every week.",
                style = MaterialTheme.typography.bodySmall, color = VioletPale,
            )
        }
        Spacer(Modifier.height(6.dp))
        Row {
            if (!item.done) {
                MacksieButton(onClick = {
                    scope.launch {
                        runCatching { repo.markDone(item.id) }.fold(
                            onSuccess = { answer ->
                                onNote(
                                    if (answer.next != null) {
                                        "Done. The next one stands: ${answer.next.words}."
                                    } else {
                                        "Done. ${item.words} is done."
                                    },
                                )
                                // Show the next instance standing at once.
                                runCatching { repo.detail(currentListId) }.getOrNull()?.let { onOpenDetail(it) }
                            },
                            onFailure = { onNote(it.message ?: "It could not be marked done.") },
                        )
                        onChanged()
                    }
                }) { Text("DONE") }
            } else {
                MacksieButton(onClick = {
                    scope.launch {
                        runCatching { repo.markUndone(item.id) }.fold(
                            onSuccess = { onNote("Not done. ${item.words} stands open again.") },
                            onFailure = { onNote(it.message ?: "It could not be marked not done.") },
                        )
                        onChanged()
                    }
                }) { Text("UNDO") }
            }
            Spacer(Modifier.width(8.dp))
            MacksieSecondaryButton(onClick = onEdit) { Text("EDIT") }
            Spacer(Modifier.width(8.dp))
            if (!removeAsk) {
                MacksieSecondaryButton(onClick = { removeAsk = true }) { Text("REMOVE") }
            }
        }
        if (removeAsk) {
            Spacer(Modifier.height(6.dp))
            Text("Remove this item? This cannot be undone.", style = MaterialTheme.typography.bodySmall, color = GoldBright)
            Row {
                MacksieButton(onClick = {
                    scope.launch {
                        runCatching { repo.removeItem(item.id) }.fold(
                            onSuccess = { onNote("Removed. ${item.words} is gone.") },
                            onFailure = { onNote(it.message ?: "The item could not be removed.") },
                        )
                        onChanged()
                    }
                }) { Text("YES, REMOVE IT") }
                Spacer(Modifier.width(8.dp))
                MacksieSecondaryButton(onClick = { removeAsk = false }) { Text("NO, KEEP IT") }
            }
        }
    }
}

@Composable
private fun HabitRow(
    item: PlannerItem,
    onNote: (String?) -> Unit,
    onChanged: () -> Unit,
    onEdit: () -> Unit = {},
) {
    val app = LocalContext.current.applicationContext as MacksieApp
    val repo = app.plannerRepository
    val scope = rememberCoroutineScope()
    var removeAsk by remember(item.id) { mutableStateOf(false) }
    val today = LocalDate.now()
    val stones = HabitDays.lastDays(item.days, today, 14)
    val doneToday = HabitDays.doneTodayLocal(item.days, today)
    Column(modifier = Modifier.fillMaxWidth()) {
        Text(item.words, style = MaterialTheme.typography.bodyLarge, color = GoldPale)
        if (item.weekdays.isNotEmpty()) {
            Text(
                "Stands on: " + WEEKDAY_LABELS.filter { it.second in item.weekdays }
                    .joinToString(" ") { it.first } + ".",
                style = MaterialTheme.typography.bodySmall, color = VioletPale,
            )
        }
        Spacer(Modifier.height(6.dp))
        Text("Your days", style = MaterialTheme.typography.bodySmall, color = GoldPale)
        Spacer(Modifier.height(4.dp))
        // The last 14 days as stones: lit ●, unlit ○, today last.
        Text(
            stones.joinToString(" ") { stone -> if (stone.lit) "●" else "○" },
            style = MaterialTheme.typography.titleMedium,
            color = GoldBright,
        )
        Spacer(Modifier.height(6.dp))
        Row {
            if (!doneToday) {
                MacksieButton(onClick = {
                    scope.launch {
                        runCatching { repo.markDone(item.id) }.fold(
                            onSuccess = { onNote("Done today. ${item.words} is lit for today.") },
                            onFailure = { onNote(it.message ?: "It could not be marked done.") },
                        )
                        onChanged()
                    }
                }) { Text("DONE TODAY") }
            } else {
                Text("Done today.", style = MaterialTheme.typography.bodyMedium, color = GoldBright)
                Spacer(Modifier.width(8.dp))
                MacksieSecondaryButton(onClick = {
                    scope.launch {
                        runCatching { repo.markUndone(item.id) }.fold(
                            onSuccess = { onNote("Not done today. ${item.words} stands open again.") },
                            onFailure = { onNote(it.message ?: "It could not be marked not done.") },
                        )
                        onChanged()
                    }
                }) { Text("UNDO") }
            }
            Spacer(Modifier.width(8.dp))
            MacksieSecondaryButton(onClick = onEdit) { Text("EDIT") }
            Spacer(Modifier.width(8.dp))
            if (!removeAsk) {
                MacksieSecondaryButton(onClick = { removeAsk = true }) { Text("REMOVE") }
            }
        }
        if (removeAsk) {
            Spacer(Modifier.height(6.dp))
            Text("Remove this habit? This cannot be undone.", style = MaterialTheme.typography.bodySmall, color = GoldBright)
            Row {
                MacksieButton(onClick = {
                    scope.launch {
                        runCatching { repo.removeItem(item.id) }.fold(
                            onSuccess = { onNote("Removed. ${item.words} is gone.") },
                            onFailure = { onNote(it.message ?: "The item could not be removed.") },
                        )
                        onChanged()
                    }
                }) { Text("YES, REMOVE IT") }
                Spacer(Modifier.width(8.dp))
                MacksieSecondaryButton(onClick = { removeAsk = false }) { Text("NO, KEEP IT") }
            }
        }
    }
}

/** Weekday chips in Mon..Sun order, carrying the wire's ints
 *  (0=Sunday..6=Saturday). Shared by habit creation and edit. */
private val WEEKDAY_LABELS: List<Pair<String, Int>> = listOf(
    "Mon" to 1, "Tue" to 2, "Wed" to 3, "Thu" to 4,
    "Fri" to 5, "Sat" to 6, "Sun" to 0,
)

@Composable
private fun WeekdayChips(selected: Set<Int>, onToggle: (Int) -> Unit) {
    Row {
        WEEKDAY_LABELS.forEach { (label, day) ->
            MacksieSecondaryButton(onClick = { onToggle(day) }) {
                Text(if (day in selected) "▸ $label" else label)
            }
            Spacer(Modifier.width(4.dp))
        }
    }
}

/**
 * The item edit sheet (run 7, item 4): the creation pickers,
 * seeded with the item as it stands, saving through the edit
 * road. After a save the face re-reads the list (onChanged), per
 * house lesson — the answer is never trusted as the new state.
 * Habits edit their weekday pattern here; plain items edit
 * words, due, remind and repeat.
 */
@Composable
private fun ItemEditPanel(
    item: PlannerItem,
    habits: Boolean,
    onNote: (String?) -> Unit,
    onChanged: () -> Unit,
    onClose: () -> Unit,
) {
    val context = LocalContext.current
    val app = context.applicationContext as MacksieApp
    val repo = app.plannerRepository
    val scope = rememberCoroutineScope()

    var words by remember(item.id) { mutableStateOf(item.words) }
    var due by remember(item.id) { mutableStateOf(DueChoice.NONE) }
    var duePicked by remember(item.id) { mutableStateOf(item.dueAt) }
    var dueCleared by remember(item.id) { mutableStateOf(false) }
    var remind by remember(item.id) { mutableStateOf(RemindChoice.NONE) }
    var remindPicked by remember(item.id) { mutableStateOf(item.remindAt) }
    var remindCleared by remember(item.id) { mutableStateOf(false) }
    var repeat by remember(item.id) {
        mutableStateOf(
            when (item.repeat) {
                "daily" -> RepeatChoice.DAILY
                "weekly" -> RepeatChoice.WEEKLY
                else -> RepeatChoice.NONE
            },
        )
    }
    var weekdays by remember(item.id) { mutableStateOf(item.weekdays.toSet()) }

    // The same in-context ask as the add road (run 16): saving an
    // edit that carries a remind time asks, if the knock for it
    // could not be shown on this phone.
    var editPermissionGranted by remember(item.id) {
        mutableStateOf(
            Build.VERSION.SDK_INT < 33 ||
                ContextCompat.checkSelfPermission(
                    context, Manifest.permission.POST_NOTIFICATIONS,
                ) == PackageManager.PERMISSION_GRANTED,
        )
    }
    val editNotificationLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.RequestPermission(),
    ) { granted ->
        editPermissionGranted = granted
        onNote(
            if (granted) PlannerWords.NOTIFICATIONS_ON_NOTE
            else PlannerWords.NOTIFICATIONS_OFF_NOTE,
        )
    }

    Column(modifier = Modifier.fillMaxWidth()) {
        Text("EDIT THIS ITEM", style = MaterialTheme.typography.titleMedium, color = GoldBright)
        Spacer(Modifier.height(6.dp))
        Text("Change what you want, then save. The rest stands as it was.", style = MaterialTheme.typography.bodyMedium, color = VioletPale)
        Spacer(Modifier.height(8.dp))
        MacksieTextField(singleLine = false,
            value = words, onValueChange = { words = it.take(200) },
            label = "The words",
            modifier = Modifier.fillMaxWidth(),
        )
        if (!habits) {
            Spacer(Modifier.height(8.dp))
            Text("Due day", style = MaterialTheme.typography.bodySmall, color = GoldPale)
            Row {
                DueChoice.entries.forEach { choice ->
                    MacksieSecondaryButton(onClick = {
                        due = choice
                        if (choice == DueChoice.NONE) { duePicked = null; dueCleared = true }
                        else dueCleared = false
                    }) { Text(if (due == choice && !dueCleared) "▸ ${choice.label}" else choice.label) }
                    Spacer(Modifier.width(6.dp))
                }
            }
            Spacer(Modifier.height(8.dp))
            MacksieSecondaryButton(onClick = {
                pickDayAndTime(context, 20, 0) { duePicked = it; dueCleared = false }
            }) { Text("PICK A DAY AND TIME") }
            duePicked?.let {
                Spacer(Modifier.height(6.dp))
                Text("Due: ${PlannerWords.pickedWords(it)}.", style = MaterialTheme.typography.bodySmall, color = GoldBright)
            }
            Spacer(Modifier.height(8.dp))
            Text("Repeat", style = MaterialTheme.typography.bodySmall, color = GoldPale)
            Row {
                RepeatChoice.entries.forEach { choice ->
                    MacksieSecondaryButton(onClick = { repeat = choice }) {
                        Text(if (repeat == choice) "▸ ${choice.label}" else choice.label)
                    }
                    Spacer(Modifier.width(6.dp))
                }
            }
        }
        if (habits) {
            Spacer(Modifier.height(8.dp))
            Text("Days", style = MaterialTheme.typography.bodySmall, color = GoldPale)
            Text(
                "Pick the days this habit stands on. No days picked means every day.",
                style = MaterialTheme.typography.bodySmall, color = VioletPale,
            )
            Spacer(Modifier.height(4.dp))
            WeekdayChips(selected = weekdays, onToggle = { day ->
                weekdays = if (day in weekdays) weekdays - day else weekdays + day
            })
        }
        Spacer(Modifier.height(8.dp))
        Text("Remind me", style = MaterialTheme.typography.bodySmall, color = GoldPale)
        Row {
            RemindChoice.entries.forEach { choice ->
                MacksieSecondaryButton(onClick = {
                    remind = choice
                    if (choice == RemindChoice.NONE) { remindPicked = null; remindCleared = true }
                    else remindCleared = false
                }) { Text(if (remind == choice && !remindCleared) "▸ ${choice.label}" else choice.label) }
                Spacer(Modifier.width(6.dp))
            }
        }
        Spacer(Modifier.height(8.dp))
        MacksieSecondaryButton(onClick = {
            val nowTime = LocalTime.now()
            pickDayAndTime(context, nowTime.hour, nowTime.minute) {
                remindPicked = it; remindCleared = false
            }
        }) { Text("PICK A DAY AND TIME") }
        remindPicked?.let {
            Spacer(Modifier.height(6.dp))
            Text("Remind: ${PlannerWords.pickedWords(it)}.", style = MaterialTheme.typography.bodySmall, color = GoldBright)
        }
        Spacer(Modifier.height(8.dp))
        Row {
            MacksieButton(onClick = {
                val text = words.trim()
                if (text.isEmpty()) return@MacksieButton
                val edit = PlannerItemEdit(
                    words = text,
                    dueAt = when {
                        dueCleared || habits -> null
                        duePicked != null && (due == DueChoice.NONE) -> duePicked
                        due != DueChoice.NONE -> due.at()
                        else -> duePicked
                    },
                    clearDue = dueCleared && !habits,
                    remindAt = when {
                        remindCleared -> null
                        remindPicked != null && remind == RemindChoice.NONE -> remindPicked
                        remind != RemindChoice.NONE -> remind.at()
                        else -> remindPicked
                    },
                    clearRemind = remindCleared,
                    repeat = if (habits) null else (repeat.wire ?: "none"),
                    weekdays = if (habits) weekdays.sorted() else null,
                )
                scope.launch {
                    runCatching { repo.editItem(item.id, edit) }.fold(
                        onSuccess = {
                            onNote("Saved. ${it.words} stands.")
                            if (ReminderPermissionPolicy.shouldAskOnSave(
                                    Build.VERSION.SDK_INT, editPermissionGranted, edit.remindAt,
                                )
                            ) {
                                editNotificationLauncher.launch(Manifest.permission.POST_NOTIFICATIONS)
                            }
                        },
                        onFailure = { onNote(it.message ?: "The item could not be saved.") },
                    )
                    onChanged()
                    onClose()
                }
            }) { Text("SAVE") }
            Spacer(Modifier.width(8.dp))
            MacksieSecondaryButton(onClick = onClose) { Text("NEVER MIND") }
        }
    }
}

/**
 * The calendar face (run 7, item 6): a month grid over the data
 * already on the phone. A day with due items shows its count; a
 * habit pattern day carries a ◦. Tapping a day lists its agenda
 * beneath; tapping an agenda item opens its edit sheet.
 */
@Composable
private fun PlannerCalendarFace(
    detail: PlannerDetail,
    habits: Boolean,
    onEdit: (PlannerItem) -> Unit,
) {
    var month by remember(detail.list.id) { mutableStateOf(YearMonth.now()) }
    var selectedDay by remember(detail.list.id) { mutableStateOf<LocalDate?>(null) }
    val habitIds = if (habits) setOf(detail.list.id) else emptySet()
    val cells = PlannerCalendar.monthGrid(month, detail.items, habitIds)
    val monthLabel = month.format(DateTimeFormatter.ofPattern("MMMM yyyy", java.util.Locale.US))

    Row {
        MacksieSecondaryButton(onClick = { month = month.minusMonths(1) }) { Text("← EARLIER") }
        Spacer(Modifier.width(8.dp))
        Text(monthLabel, style = MaterialTheme.typography.titleMedium, color = GoldPale)
        Spacer(Modifier.width(8.dp))
        MacksieSecondaryButton(onClick = { month = month.plusMonths(1) }) { Text("LATER →") }
    }
    Spacer(Modifier.height(6.dp))
    Text(
        "Mon Tue Wed Thu Fri Sat Sun",
        style = MaterialTheme.typography.bodySmall, color = VioletPale,
    )
    Spacer(Modifier.height(4.dp))
    cells.chunked(7).forEach { week ->
        Row(modifier = Modifier.fillMaxWidth()) {
            week.forEach { cell ->
                val label = buildString {
                    append(cell.date.dayOfMonth)
                    if (cell.dueCount > 0) append(" ·").append(cell.dueCount)
                    if (cell.isHabitPatternDay) append(" ◦")
                }
                if (selectedDay == cell.date) {
                    MacksieButton(onClick = { selectedDay = cell.date }) { Text(label) }
                } else {
                    MacksieSecondaryButton(onClick = { selectedDay = cell.date }) { Text(label) }
                }
                Spacer(Modifier.width(4.dp))
            }
        }
        Spacer(Modifier.height(4.dp))
    }
    selectedDay?.let { day ->
        Spacer(Modifier.height(8.dp))
        Text(
            "Day: ${day.format(DateTimeFormatter.ofPattern("EEE d MMM yyyy", java.util.Locale.US))}.",
            style = MaterialTheme.typography.bodyMedium, color = GoldBright,
        )
        Spacer(Modifier.height(6.dp))
        val agenda = PlannerCalendar.agendaForDay(detail.items, habitIds, day)
        if (agenda.isEmpty()) {
            Text("Nothing stands on this day.", style = MaterialTheme.typography.bodyMedium, color = VioletPale)
        } else {
            agenda.forEach { item ->
                Row(modifier = Modifier.fillMaxWidth()) {
                    MacksieButton(
                        onClick = { onEdit(item) },
                        modifier = Modifier.fillMaxWidth(),
                    ) { Text(item.words) }
                }
                Spacer(Modifier.height(6.dp))
            }
        }
    }
}
