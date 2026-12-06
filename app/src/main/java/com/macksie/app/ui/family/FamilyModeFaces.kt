package com.macksie.app.ui.family
import com.macksie.app.ui.theme.MacksieTextField
import com.macksie.app.ui.theme.MacksieButton

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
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
import androidx.compose.ui.unit.dp
import com.macksie.app.MacksieApp
import com.macksie.app.familymode.Dashboard
import com.macksie.app.familymode.FamilyMode
import com.macksie.app.familymode.KidReport
import com.macksie.app.launcher.PinSpaces
import com.macksie.app.ui.theme.GoldBright
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.TabletPanel
import com.macksie.app.ui.theme.VioletPale
import kotlinx.coroutines.launch
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/** A moment, spoken shortly: "29 Nov 2026, 12:00". */
private fun plainDate(unix: Long): String =
    SimpleDateFormat("d MMM yyyy, HH:mm", Locale.UK).format(Date(unix * 1000))

/**
 * THE TABLE, the kid's face (space 13, §5): one big button —
 * THIS FEELS BAD — then plain choices: what it is about, and,
 * only if the kid wants, why. One tap on SEND and it is done;
 * the tap alone is complete. Below, MY REPORTS as stones in
 * plain words. Dù is the companion on this face: her name
 * stands at its head, as §2 places her.
 */
@Composable
fun FamilyTableFace() {
    val app = LocalContext.current.applicationContext as MacksieApp
    val repository = app.familyWorldRepository
    val scope = rememberCoroutineScope()

    var open by remember { mutableStateOf(false) }
    var kind by remember { mutableStateOf("other") }
    var why by remember { mutableStateOf<String?>(null) }
    var about by remember { mutableStateOf("") }
    var note by remember { mutableStateOf<String?>(null) }
    var stones by remember { mutableStateOf<List<KidReport>?>(null) }

    LaunchedEffect(Unit) {
        stones = runCatching { repository.myReports() }.getOrNull() ?: emptyList()
    }

    Column(modifier = Modifier.fillMaxWidth()) {
        Text(
            "Dù sits with you here.",
            style = MaterialTheme.typography.bodySmall,
            color = VioletPale,
        )
        Spacer(Modifier.height(6.dp))
        Text(
            FamilyMode.TABLE_INTRO,
            style = MaterialTheme.typography.bodyMedium,
            color = GoldPale,
        )
        Spacer(Modifier.height(12.dp))
        if (!open) {
            MacksieButton(
                onClick = { open = true },
                modifier = Modifier.fillMaxWidth(),
            ) { Text("THIS FEELS BAD") }
        } else {
            Text("What is it about?", style = MaterialTheme.typography.titleMedium, color = GoldBright)
            Spacer(Modifier.height(8.dp))
            FamilyMode.REPORT_KINDS.forEach { (word, label) ->
                Text(
                    (if (kind == word) "▸ " else "· ") + label,
                    style = MaterialTheme.typography.bodyLarge,
                    color = if (kind == word) GoldBright else VioletPale,
                    modifier = Modifier
                        .clickable { kind = word }
                        .padding(vertical = 4.dp),
                )
            }
            Spacer(Modifier.height(8.dp))
            MacksieTextField(
                value = about,
                onValueChange = { about = it.take(200) },
                label = "Name it in a few words",
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
            )
            Spacer(Modifier.height(12.dp))
            Text(
                "Why? You can pick one, or pick none.",
                style = MaterialTheme.typography.titleMedium,
                color = GoldBright,
            )
            Spacer(Modifier.height(8.dp))
            FamilyMode.REPORT_WHYS.forEach { (word, label) ->
                Text(
                    (if (why == word) "▸ " else "· ") + label,
                    style = MaterialTheme.typography.bodyLarge,
                    color = if (why == word) GoldBright else VioletPale,
                    modifier = Modifier
                        .clickable { why = if (why == word) null else word }
                        .padding(vertical = 4.dp),
                )
            }
            Text(
                (if (why == null) "▸ " else "· ") + "No pick",
                style = MaterialTheme.typography.bodyLarge,
                color = if (why == null) GoldBright else VioletPale,
                modifier = Modifier
                    .clickable { why = null }
                    .padding(vertical = 4.dp),
            )
            Spacer(Modifier.height(12.dp))
            Row {
                MacksieButton(
                    enabled = about.isNotBlank(),
                    onClick = {
                        val sentKind = kind
                        val sentAbout = about.trim()
                        val sentWhy = why
                        scope.launch {
                            runCatching { repository.makeReport(sentKind, sentAbout, sentWhy) }.fold(
                                onSuccess = { report ->
                                    note = FamilyMode.stoneWords(report.state)
                                    open = false
                                    about = ""
                                    why = null
                                    stones = runCatching { repository.myReports() }.getOrNull() ?: stones
                                },
                                onFailure = {
                                    note = it.message ?: "The report could not be sent."
                                },
                            )
                        }
                    },
                ) { Text("SEND") }
                Spacer(Modifier.width(12.dp))
                MacksieButton(onClick = { open = false }) { Text("NOT NOW") }
            }
        }
        note?.let {
            Spacer(Modifier.height(8.dp))
            Text(it, style = MaterialTheme.typography.bodySmall, color = GoldBright)
        }
        Spacer(Modifier.height(16.dp))
        Text("MY REPORTS", style = MaterialTheme.typography.titleMedium, color = GoldPale)
        Spacer(Modifier.height(6.dp))
        val mine = stones
        when {
            mine == null -> Text(
                "Your reports are being read…",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
            mine.isEmpty() -> Text(
                "You have made no reports.",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
            else -> mine.forEach { report ->
                Column(modifier = Modifier.padding(vertical = 4.dp)) {
                    Text(
                        report.subjectRef,
                        style = MaterialTheme.typography.bodyMedium,
                        color = GoldPale,
                    )
                    Text(
                        FamilyMode.stoneWords(report.state),
                        style = MaterialTheme.typography.bodySmall,
                        color = GoldBright,
                    )
                }
            }
        }
    }
}

/**
 * THE CENTRE, the kid's face (space 33): the kid's mark, their
 * three gifts, and THE HONESTY SCREEN — §1.3's words, exact,
 * on a face the kid can re-open any time by coming here.
 */
@Composable
fun FamilyCentreFace(accountName: String, giftsSentence: String?,
    onLists: () -> Unit = {},
    onNotifications: () -> Unit = {},
    notificationsUnread: Int = 0,
) {
    val app = LocalContext.current.applicationContext as MacksieApp
    val familyRepository = app.familyRepository
    val scope = rememberCoroutineScope()
    var graduationStanding by remember { mutableStateOf(false) }
    var note by remember { mutableStateOf<String?>(null) }

    LaunchedEffect(Unit) {
        graduationStanding =
            runCatching { familyRepository.family() }.getOrNull()?.myGraduationStanding == true
    }

    Column(modifier = Modifier.fillMaxWidth()) {
        Text(accountName, style = MaterialTheme.typography.titleMedium, color = GoldBright)
        Spacer(Modifier.height(10.dp))
        MacksieButton(onClick = onLists) { Text("MY LISTS") }
        Spacer(Modifier.height(6.dp))
        MacksieButton(onClick = onNotifications) {
            Text(com.macksie.app.notifications.NotificationsWords.doorLabel(notificationsUnread))
        }
        Spacer(Modifier.height(4.dp))
        Text(
            "Your lists and habits. Only you can see them.",
            style = MaterialTheme.typography.bodySmall,
            color = VioletPale,
        )
        Spacer(Modifier.height(6.dp))
        Text(
            "This mark is yours. It stands on everything you make here.",
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        giftsSentence?.let { sentence ->
            Spacer(Modifier.height(8.dp))
            Text(sentence, style = MaterialTheme.typography.bodyMedium, color = GoldPale)
        }
        Spacer(Modifier.height(14.dp))
        Text("YOUR THREE GIFTS", style = MaterialTheme.typography.titleMedium, color = GoldPale)
        Spacer(Modifier.height(4.dp))
        Text(
            "Your three gifts are the answers you gave at the door. Only your family can see them.",
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        Spacer(Modifier.height(14.dp))
        Text(
            "WHAT YOUR GROWN-UP CAN SEE",
            style = MaterialTheme.typography.titleMedium,
            color = GoldPale,
        )
        Spacer(Modifier.height(6.dp))
        TabletPanel(modifier = Modifier.fillMaxWidth()) {
            Text(
                FamilyMode.HONESTY_KID,
                style = MaterialTheme.typography.bodyMedium,
                color = GoldPale,
            )
        }
        if (graduationStanding) {
            Spacer(Modifier.height(14.dp))
            Text(
                "Your grown-up says you can stand on your own now. It waits on your word, here at MY FAMILY.",
                style = MaterialTheme.typography.bodyMedium,
                color = GoldBright,
            )
        }
        note?.let {
            Spacer(Modifier.height(8.dp))
            Text(it, style = MaterialTheme.typography.bodySmall, color = GoldBright)
        }
        // The young member's own word, spoken here at the
        // centre as on MY FAMILY (item (g)'s face): the same
        // road, the same YES.
        if (graduationStanding) {
            Spacer(Modifier.height(10.dp))
            MacksieButton(
                onClick = {
                    scope.launch {
                        runCatching { familyRepository.acceptGraduation() }.fold(
                            onSuccess = {
                                graduationStanding = false
                                note = "You stand on your own now."
                            },
                            onFailure = { note = it.message ?: "The word could not be spoken." },
                        )
                    }
                },
            ) { Text("YES, I AM READY") }
        }
    }
}

/** THE GIFTS, the kid's face (space 5): family giving only —
 *  the child's three gifts, family-visible; no boards, no asks
 *  or offers to anyone outside the family (§2). */
@Composable
fun FamilyGiftsFace() {
    Column(modifier = Modifier.fillMaxWidth()) {
        Text(
            "Your three gifts are the answers you gave at the door: your time, your talent, and your treasure.",
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        Spacer(Modifier.height(6.dp))
        Text(
            "Only your family can see them. There are no boards here, and no asking or giving with anyone outside your family.",
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
    }
}

/** THE LEDGER, the kid's face (space 19): the child's Book —
 *  their own lit stones. No money, no division, no comparisons (§2). */
@Composable
fun FamilyBookFace() {
    Column(modifier = Modifier.fillMaxWidth()) {
        Text(
            "This is your Book. When you do a good act and a grown-up sees it, a stone lights up here.",
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        Spacer(Modifier.height(6.dp))
        Text(
            "No money stands in this Book, and no one is compared with anyone.",
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
    }
}

/**
 * IVY (11) and HARP (20), the kid's faces: chosen-watch shelves
 * only. The child's own makings and the kids' subset that
 * already stands in the Library — a shelf, not a stream.
 * Nothing autoplays; every watch is a picking-up. The grown-up
 * showcase walls and the Channels stand outside the family
 * version and are not offered here.
 */
@Composable
fun FamilyShelfFace(
    video: Boolean,
    onOpenLibrary: () -> Unit,
    onOpenPhotos: () -> Unit,
) {
    Column(modifier = Modifier.fillMaxWidth()) {
        Text(
            if (video) {
                "Films you pick to watch stand here: your own makings, and the films picked for kids in the Library."
            } else {
                "Music you pick to hear stands here: your own recordings, and the music picked for kids in the Library."
            },
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        Spacer(Modifier.height(6.dp))
        Text(
            "Nothing plays on its own. Every watch is a picking-up.",
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        Spacer(Modifier.height(12.dp))
        Row {
            MacksieButton(onClick = onOpenLibrary) { Text("THE LIBRARY") }
            Spacer(Modifier.width(12.dp))
            MacksieButton(onClick = onOpenPhotos) { Text("MY PICTURES") }
        }
    }
}

/**
 * THE DASHBOARD for one child (§1.2), inside MY FAMILY: the
 * honesty contract worded for adults, the contacts with who
 * approved and when, the approvals queue with APPROVE and END,
 * the reports made and about, and the Drawer pins a parent may
 * set for the child. Refusing a friend is simply not approving;
 * ending one is one tap, at once (§9.3's narrowing rule).
 */
@Composable
fun ParentDashboardSection(childName: String) {
    val app = LocalContext.current.applicationContext as MacksieApp
    val repository = app.familyWorldRepository
    val scope = rememberCoroutineScope()

    var dashboard by remember(childName) { mutableStateOf<Dashboard?>(null) }
    var note by remember(childName) { mutableStateOf<String?>(null) }
    var pinSpace by remember(childName) { mutableStateOf("") }
    var pinPackage by remember(childName) { mutableStateOf("") }
    var endBusy by remember(childName) { mutableStateOf(false) }

    fun reload() {
        scope.launch {
            runCatching { repository.dashboard(childName) }.fold(
                onSuccess = { dashboard = it },
                onFailure = { note = it.message ?: "The dashboard could not be read." },
            )
        }
    }

    LaunchedEffect(childName) {
        dashboard = runCatching { repository.dashboard(childName) }.getOrNull()
    }

    Column(modifier = Modifier.fillMaxWidth()) {
        Text(
            "THE DASHBOARD — $childName",
            style = MaterialTheme.typography.titleMedium,
            color = GoldBright,
        )
        note?.let {
            Spacer(Modifier.height(6.dp))
            Text(it, style = MaterialTheme.typography.bodySmall, color = GoldBright)
        }
        val dash = dashboard
        if (dash == null) {
            Spacer(Modifier.height(8.dp))
            Text(
                "The dashboard is being read…",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
            return@Column
        }
        Spacer(Modifier.height(10.dp))
        TabletPanel(modifier = Modifier.fillMaxWidth()) {
            Text(
                FamilyMode.HONESTY_PARENT,
                style = MaterialTheme.typography.bodyMedium,
                color = GoldPale,
            )
        }

        Spacer(Modifier.height(14.dp))
        Text("FRIENDS", style = MaterialTheme.typography.titleMedium, color = GoldPale)
        if (dash.contacts.isEmpty()) {
            Spacer(Modifier.height(4.dp))
            Text(
                "$childName has no friends yet.",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
        }
        dash.contacts.forEach { contact ->
            Spacer(Modifier.height(8.dp))
            Column {
                Text(contact.friend, style = MaterialTheme.typography.bodyLarge, color = GoldPale)
                Text(
                    "Approved by ${contact.approvedBy.joinToString(", ").ifBlank { "—" }}" +
                        (contact.whenUnix?.let { " · ${plainDate(it)}" } ?: ""),
                    style = MaterialTheme.typography.bodySmall,
                    color = VioletPale,
                )
            }
        }
        // The END act for standing friends rides the parent's
        // friend reading: a contact's connection id is found
        // there by the friend's name.
        if (dash.contacts.isNotEmpty()) {
            Spacer(Modifier.height(8.dp))
            dash.contacts.forEach { contact ->
                MacksieButton(
                    enabled = !endBusy,
                    onClick = {
                        endBusy = true
                        scope.launch {
                            val parent = runCatching { repository.parentFriends() }.getOrNull()
                            val connection = parent?.contacts
                                ?.firstOrNull { it.child == childName }
                                ?.friends?.firstOrNull { it.other(childName) == contact.friend }
                            if (connection == null) {
                                note = "That friendship could not be found."
                            } else {
                                runCatching { repository.endFriend(connection.id) }.fold(
                                    onSuccess = { note = "The friendship with ${contact.friend} is ended." },
                                    onFailure = { note = it.message ?: "The friendship could not be ended." },
                                )
                            }
                            endBusy = false
                            reload()
                        }
                    },
                ) { Text("END THE FRIENDSHIP WITH ${contact.friend.uppercase()}") }
                Spacer(Modifier.height(6.dp))
            }
        }

        Spacer(Modifier.height(14.dp))
        Text("WAITING FOR YOUR WORD", style = MaterialTheme.typography.titleMedium, color = GoldPale)
        if (dash.approvals.isEmpty()) {
            Spacer(Modifier.height(4.dp))
            Text(
                "No friend asks are waiting. To refuse an ask, simply do not approve it.",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
        }
        dash.approvals.forEach { ask ->
            Spacer(Modifier.height(8.dp))
            Column {
                Text(
                    "${ask.a} and ${ask.b} ask to be friends.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = GoldPale,
                )
                Text(
                    "Asked by ${ask.requestedBy}" +
                        " · this side: ${if (ask.a == childName) ask.aSide else ask.bSide}" +
                        " · the other side: ${if (ask.a == childName) ask.bSide else ask.aSide}",
                    style = MaterialTheme.typography.bodySmall,
                    color = VioletPale,
                )
                Spacer(Modifier.height(6.dp))
                Row {
                    MacksieButton(
                        onClick = {
                            scope.launch {
                                runCatching { repository.approveFriend(ask.id) }.fold(
                                    onSuccess = { note = "You said yes for $childName's side." },
                                    onFailure = { note = it.message ?: "The yes could not be spoken." },
                                )
                                reload()
                            }
                        },
                    ) { Text("APPROVE") }
                    Spacer(Modifier.width(12.dp))
                    MacksieButton(
                        onClick = {
                            scope.launch {
                                runCatching { repository.endFriend(ask.id) }.fold(
                                    onSuccess = { note = "The ask is ended." },
                                    onFailure = { note = it.message ?: "The ask could not be ended." },
                                )
                                reload()
                            }
                        },
                    ) { Text("END") }
                }
            }
        }

        Spacer(Modifier.height(14.dp))
        Text("REPORTS", style = MaterialTheme.typography.titleMedium, color = GoldPale)
        Spacer(Modifier.height(4.dp))
        Text(
            "Made by $childName: ${dash.reportsMade.size} · About $childName: ${dash.reportsAbout.size}",
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        (dash.reportsMade + dash.reportsAbout).forEach { report ->
            Column(modifier = Modifier.padding(vertical = 4.dp)) {
                Text(
                    "${report.reporter} · ${report.subjectRef}",
                    style = MaterialTheme.typography.bodyMedium,
                    color = GoldPale,
                )
                Text(
                    FamilyMode.stoneWords(report.state),
                    style = MaterialTheme.typography.bodySmall,
                    color = GoldBright,
                )
            }
        }

        Spacer(Modifier.height(14.dp))
        Text("THE DRAWER PINS", style = MaterialTheme.typography.titleMedium, color = GoldPale)
        Spacer(Modifier.height(4.dp))
        Text(
            "Pick which phone apps stand on $childName's butterfly. Spaces run 1 to 32; the centre (33) and Dù's post (22) never carry a pin.",
            style = MaterialTheme.typography.bodySmall,
            color = VioletPale,
        )
        if (dash.pins.isEmpty()) {
            Spacer(Modifier.height(4.dp))
            Text(
                "No pins stand for $childName yet.",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
        }
        dash.pins.entries.sortedBy { it.key }.forEach { (space, pkg) ->
            Row(modifier = Modifier.padding(vertical = 4.dp)) {
                Text(
                    "Space $space — $pkg",
                    style = MaterialTheme.typography.bodyMedium,
                    color = GoldPale,
                    modifier = Modifier.weight(1f),
                )
                MacksieButton(
                    onClick = {
                        scope.launch {
                            runCatching {
                                repository.setChildPins(childName, dash.pins - space)
                            }.fold(
                                onSuccess = { note = "The pin on space $space is gone." },
                                onFailure = { note = it.message ?: "The pins could not be saved." },
                            )
                            reload()
                        }
                    },
                ) { Text("REMOVE") }
            }
        }
        Spacer(Modifier.height(8.dp))
        Row {
            MacksieTextField(
                value = pinSpace,
                onValueChange = { pinSpace = it.filter { ch -> ch.isDigit() }.take(2) },
                label = "Space",
                singleLine = true,
                modifier = Modifier.width(100.dp),
            )
            Spacer(Modifier.width(8.dp))
            MacksieTextField(
                value = pinPackage,
                onValueChange = { pinPackage = it },
                label = "App package name",
                singleLine = true,
                modifier = Modifier.weight(1f),
            )
        }
        Spacer(Modifier.height(8.dp))
        MacksieButton(
            enabled = (pinSpace.toIntOrNull() ?: -1).let { PinSpaces.canPin(it) } &&
                PinSpaces.isPackageNameLike(pinPackage.trim()),
            onClick = {
                val space = pinSpace.toIntOrNull() ?: return@MacksieButton
                val pkg = pinPackage.trim()
                scope.launch {
                    runCatching {
                        repository.setChildPins(
                            childName,
                            dash.pins.filterValues { it != pkg } + (space to pkg),
                        )
                    }.fold(
                        onSuccess = {
                            note = "The pin stands on space $space for $childName."
                            pinSpace = ""
                            pinPackage = ""
                        },
                        onFailure = { note = it.message ?: "The pins could not be saved." },
                    )
                    reload()
                }
            },
            modifier = Modifier.fillMaxWidth(),
        ) { Text("SET THE PIN") }
    }
}
