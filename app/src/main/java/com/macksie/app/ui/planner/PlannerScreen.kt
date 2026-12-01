package com.macksie.app.ui.planner

import android.app.DatePickerDialog
import android.app.TimePickerDialog
import android.content.Context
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
import com.macksie.app.planner.PlannerDetail
import com.macksie.app.planner.PlannerItem
import com.macksie.app.planner.PlannerList
import com.macksie.app.planner.PlannerWords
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
        Button(onClick = {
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
                        Button(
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
            OutlinedTextField(
                value = newName, onValueChange = { newName = it.take(60) },
                label = { Text("The name") }, singleLine = true,
                modifier = Modifier.fillMaxWidth(),
            )
            Spacer(Modifier.height(8.dp))
            Row {
                Button(onClick = { newKind = "list" }) {
                    Text(if (newKind == "list") "▸ A LIST" else "A LIST")
                }
                Spacer(Modifier.width(8.dp))
                Button(onClick = { newKind = "habits" }) {
                    Text(if (newKind == "habits") "▸ A HABITS LIST" else "A HABITS LIST")
                }
            }
            Spacer(Modifier.height(8.dp))
            Button(
                onClick = {
                    val name = newName.trim()
                    if (name.isEmpty()) return@Button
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
    note?.let {
        Spacer(Modifier.height(8.dp))
        Text(it, style = MaterialTheme.typography.bodySmall, color = GoldBright)
    }
    Spacer(Modifier.height(16.dp))

    if (detail.items.isEmpty()) {
        Text("Nothing stands here yet.", style = MaterialTheme.typography.bodyMedium, color = VioletPale)
    } else {
        detail.items.forEach { item ->
            if (habits) {
                HabitRow(item = item, onNote = onNote, onChanged = onChanged)
            } else {
                PlainItemRow(item = item, onNote = onNote, onChanged = onChanged, onOpenDetail = onOpenDetail, currentListId = list.id)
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
    OutlinedTextField(
        value = words, onValueChange = { words = it.take(200) },
        label = { Text("The words") },
        modifier = Modifier.fillMaxWidth(),
    )
    if (!habits) {
        Spacer(Modifier.height(8.dp))
        Text("Due day", style = MaterialTheme.typography.bodySmall, color = GoldPale)
        Row {
            DueChoice.entries.forEach { choice ->
                OutlinedButton(onClick = { due = choice; duePicked = null }) {
                    Text(if (due == choice) "▸ ${choice.label}" else choice.label)
                }
                Spacer(Modifier.width(6.dp))
            }
        }
        Spacer(Modifier.height(8.dp))
        OutlinedButton(onClick = {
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
                OutlinedButton(onClick = { repeat = choice }) {
                    Text(if (repeat == choice) "▸ ${choice.label}" else choice.label)
                }
                Spacer(Modifier.width(6.dp))
            }
        }
    }
    Spacer(Modifier.height(8.dp))
    Text("Remind me", style = MaterialTheme.typography.bodySmall, color = GoldPale)
    Row {
        RemindChoice.entries.forEach { choice ->
            OutlinedButton(onClick = { remind = choice; remindPicked = null }) {
                Text(if (remind == choice) "▸ ${choice.label}" else choice.label)
            }
            Spacer(Modifier.width(6.dp))
        }
    }
    Spacer(Modifier.height(8.dp))
    OutlinedButton(onClick = {
        val nowTime = LocalTime.now()
        pickDayAndTime(context, nowTime.hour, nowTime.minute) { remindPicked = it }
    }) { Text("PICK A DAY AND TIME") }
    remindPicked?.let {
        Spacer(Modifier.height(6.dp))
        Text("Remind: ${PlannerWords.pickedWords(it)}.", style = MaterialTheme.typography.bodySmall, color = GoldBright)
    }
    Spacer(Modifier.height(8.dp))
    Button(
        onClick = {
            val text = words.trim()
            if (text.isEmpty()) return@Button
            scope.launch {
                runCatching {
                    repo.addItem(list.id, text, duePicked ?: due.at(), remindPicked ?: remind.at(), if (habits) null else repeat.wire)
                }.fold(
                    onSuccess = { words = ""; onNote("Added. ${it.words} stands.") },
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
    OutlinedTextField(
        value = renameText, onValueChange = { renameText = it.take(60) },
        label = { Text("A new name") }, singleLine = true,
        modifier = Modifier.fillMaxWidth(),
    )
    Spacer(Modifier.height(8.dp))
    Button(onClick = {
        val name = renameText.trim()
        if (name.isEmpty()) return@Button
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
        OutlinedButton(onClick = { removeAsk = true }) { Text("REMOVE THIS LIST") }
    } else {
        Text("Remove this list and all its items? This cannot be undone.", style = MaterialTheme.typography.bodyMedium, color = GoldBright)
        Spacer(Modifier.height(8.dp))
        Row {
            Button(onClick = {
                scope.launch {
                    runCatching { repo.removeList(list.id) }.fold(
                        onSuccess = { onGone() },
                        onFailure = { onNote(it.message ?: "The list could not be removed."); removeAsk = false },
                    )
                }
            }) { Text("YES, REMOVE IT") }
            Spacer(Modifier.width(8.dp))
            OutlinedButton(onClick = { removeAsk = false }) { Text("NO, KEEP IT") }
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
                Button(onClick = {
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
                Button(onClick = {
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
            if (!removeAsk) {
                OutlinedButton(onClick = { removeAsk = true }) { Text("REMOVE") }
            }
        }
        if (removeAsk) {
            Spacer(Modifier.height(6.dp))
            Text("Remove this item? This cannot be undone.", style = MaterialTheme.typography.bodySmall, color = GoldBright)
            Row {
                Button(onClick = {
                    scope.launch {
                        runCatching { repo.removeItem(item.id) }.fold(
                            onSuccess = { onNote("Removed. ${item.words} is gone.") },
                            onFailure = { onNote(it.message ?: "The item could not be removed.") },
                        )
                        onChanged()
                    }
                }) { Text("YES, REMOVE IT") }
                Spacer(Modifier.width(8.dp))
                OutlinedButton(onClick = { removeAsk = false }) { Text("NO, KEEP IT") }
            }
        }
    }
}

@Composable
private fun HabitRow(item: PlannerItem, onNote: (String?) -> Unit, onChanged: () -> Unit) {
    val app = LocalContext.current.applicationContext as MacksieApp
    val repo = app.plannerRepository
    val scope = rememberCoroutineScope()
    var removeAsk by remember(item.id) { mutableStateOf(false) }
    val today = LocalDate.now()
    val stones = HabitDays.lastDays(item.days, today, 14)
    val doneToday = HabitDays.doneTodayLocal(item.days, today)
    Column(modifier = Modifier.fillMaxWidth()) {
        Text(item.words, style = MaterialTheme.typography.bodyLarge, color = GoldPale)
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
                Button(onClick = {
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
                OutlinedButton(onClick = {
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
            if (!removeAsk) {
                OutlinedButton(onClick = { removeAsk = true }) { Text("REMOVE") }
            }
        }
        if (removeAsk) {
            Spacer(Modifier.height(6.dp))
            Text("Remove this habit? This cannot be undone.", style = MaterialTheme.typography.bodySmall, color = GoldBright)
            Row {
                Button(onClick = {
                    scope.launch {
                        runCatching { repo.removeItem(item.id) }.fold(
                            onSuccess = { onNote("Removed. ${item.words} is gone.") },
                            onFailure = { onNote(it.message ?: "The item could not be removed.") },
                        )
                        onChanged()
                    }
                }) { Text("YES, REMOVE IT") }
                Spacer(Modifier.width(8.dp))
                OutlinedButton(onClick = { removeAsk = false }) { Text("NO, KEEP IT") }
            }
        }
    }
}
