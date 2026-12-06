package com.macksie.app.ui.work
import com.macksie.app.ui.theme.MacksieTextField
import com.macksie.app.ui.theme.MacksieButton
import com.macksie.app.ui.theme.MacksieTextButton
import com.macksie.app.ui.theme.MacksieSecondaryButton

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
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
import androidx.compose.ui.unit.dp
import com.macksie.app.houses.House
import com.macksie.app.houses.HousesRepository
import com.macksie.app.ui.theme.GoldBright
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.TabletPanel
import com.macksie.app.ui.theme.VioletPale
import com.macksie.app.work.CloseAnswer
import com.macksie.app.work.MyWork
import com.macksie.app.work.WorkPost
import com.macksie.app.work.WorkRecord
import com.macksie.app.work.WorkRepository
import com.macksie.app.work.WorkWords
import kotlinx.coroutines.launch

/** Which face of the work rooms stands when the room opens:
 *  the board itself, or the member's own work home. */
enum class WorkFace { BOARD, MINE }

private enum class WorkTab { BOARD, POST, MINE }

/**
 * THE WORK BOARD + MY WORK (MEETINGS-AND-WORK.md §4.1, slice
 * W1). The board is the place board's standing section: work
 * people need done, work people can do, and shifts people are
 * working. MY WORK is the member's own work home (the
 * Workbench, space 18): their posts in every state, and their
 * Work Records.
 *
 * A Work Record is a record of an act, written when both
 * parties say the work is done. It is shown as a list of
 * acts — never as a score, a rating, or a total, and paid
 * work mints no Standing. The app invents no number here.
 *
 * Family accounts have no Work Board at all (§5): the grid
 * hides this room's doors wherever /me names the family
 * standing, and where it does not, the Core's family sentence
 * stands as this room's whole face, verbatim.
 */
@Composable
fun WorkScreen(
    workRepository: WorkRepository,
    myName: String,
    startFace: WorkFace = WorkFace.BOARD,
    onBack: () -> Unit,
    housesRepository: HousesRepository? = null,
    commentsRepository: com.macksie.app.comments.ThreadCommentsRepository? = null,
) {
    val scope = rememberCoroutineScope()
    var tab by remember {
        mutableStateOf(if (startFace == WorkFace.MINE) WorkTab.MINE else WorkTab.BOARD)
    }
    var board by remember { mutableStateOf<List<WorkPost>>(emptyList()) }
    var myHouses by remember { mutableStateOf<List<House>>(emptyList()) }
    var kindFilter by remember { mutableStateOf<String?>(null) }
    var mine by remember { mutableStateOf<MyWork?>(null) }
    var myRecords by remember { mutableStateOf<List<WorkRecord>>(emptyList()) }
    var selected by remember { mutableStateOf<WorkPost?>(null) }
    var lastClose by remember { mutableStateOf<CloseAnswer?>(null) }
    var recordsFor by remember { mutableStateOf<String?>(null) }
    var memberRecords by remember { mutableStateOf<List<WorkRecord>>(emptyList()) }
    var loaded by remember { mutableStateOf(false) }
    var note by remember { mutableStateOf<String?>(null) }
    var familyRefusal by remember { mutableStateOf<String?>(null) }

    fun spokenFailure(error: Throwable) {
        val message = error.message ?: "The road is closed just now."
        if (message == WorkWords.FAMILY_SENTENCE) {
            familyRefusal = message
        } else if (note == null) {
            note = message
        }
    }

    fun loadAll() {
        scope.launch {
            runCatching { workRepository.board(kindFilter) }
                .onSuccess { board = it }
                .onFailure { spokenFailure(it) }
            runCatching { workRepository.mine() }
                .onSuccess { mine = it }
                .onFailure { spokenFailure(it) }
            if (myName.isNotBlank()) {
                runCatching { workRepository.records(myName) }
                    .onSuccess { myRecords = it }
                    .onFailure { spokenFailure(it) }
            }
            if (housesRepository != null) {
                runCatching { housesRepository.houses() }
                    .onSuccess { myHouses = it }
                    .onFailure { spokenFailure(it) }
            }
            loaded = true
        }
    }
    LaunchedEffect(Unit) { loadAll() }
    LaunchedEffect(kindFilter) {
        if (loaded) {
            runCatching { workRepository.board(kindFilter) }
                .onSuccess { board = it }
                .onFailure { spokenFailure(it) }
        }
    }

    fun openRecords(member: String) {
        recordsFor = member
        memberRecords = emptyList()
        scope.launch {
            runCatching { workRepository.records(member) }
                .onSuccess { memberRecords = it }
                .onFailure { note = it.message }
        }
    }

    fun act(block: suspend () -> Unit, after: () -> Unit = {}) {
        scope.launch {
            runCatching { block() }.fold(
                onSuccess = { after() },
                onFailure = { error ->
                    if (error.message == WorkWords.FAMILY_SENTENCE) {
                        familyRefusal = error.message
                    } else {
                        note = error.message
                    }
                },
            )
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(horizontal = 24.dp, vertical = 16.dp),
    ) {
        Row(modifier = Modifier.fillMaxWidth()) {
            MacksieTextButton(onClick = onBack) { Text("‹ THE BUTTERFLY", color = VioletPale) }
        }

        val refusal = familyRefusal
        if (refusal != null) {
            // The family backstop: the Core's own sentence,
            // whole, and nothing else on the face.
            Text(
                refusal,
                style = MaterialTheme.typography.bodyLarge,
                color = GoldPale,
            )
            return@Column
        }

        Text(
            "⚒ THE WORK BOARD",
            style = MaterialTheme.typography.titleLarge,
            color = GoldPale,
        )
        Spacer(Modifier.height(8.dp))
        Text(
            "Work people need done, work people can do, and shifts people are working. " +
                "When a job is done, both people say so, and the record of the act is written.",
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        Spacer(Modifier.height(16.dp))

        val recordsMember = recordsFor
        val post = selected
        when {
            recordsMember != null -> {
                RecordsView(
                    member = recordsMember,
                    records = memberRecords,
                    onBack = { recordsFor = null },
                )
            }
            post != null -> {
                PostDetail(
                    post = post,
                    myName = myName,
                    lastClose = lastClose,
                    commentsRepository = commentsRepository,
                    onBack = {
                        selected = null
                        lastClose = null
                    },
                    onAuthor = { openRecords(post.author) },
                    onTake = {
                        act({ selected = workRepository.take(post.id) }) { loadAll() }
                    },
                    onWithdraw = {
                        act({ selected = workRepository.withdraw(post.id) }) { loadAll() }
                    },
                    onClose = { receipt ->
                        scope.launch {
                            runCatching { workRepository.close(post.id, receipt) }.fold(
                                onSuccess = { answer ->
                                    lastClose = answer
                                    selected = answer.post
                                    note = if (answer.record != null) {
                                        "The record is written."
                                    } else {
                                        null
                                    }
                                    loadAll()
                                },
                                onFailure = { note = it.message },
                            )
                        }
                    },
                )
            }
            else -> {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    MacksieButton(onClick = { tab = WorkTab.BOARD }) { Text("THE BOARD") }
                    MacksieButton(onClick = { tab = WorkTab.POST }) { Text("POST WORK") }
                    MacksieButton(onClick = { tab = WorkTab.MINE }) { Text("MY WORK") }
                }
                note?.let { spoken ->
                    Spacer(Modifier.height(10.dp))
                    Text(spoken, style = MaterialTheme.typography.bodyMedium, color = GoldBright)
                }
                Spacer(Modifier.height(16.dp))
                LazyColumn(
                    modifier = Modifier.weight(1f),
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    when (tab) {
                        WorkTab.BOARD -> boardFace(
                            board = board,
                            kindFilter = kindFilter,
                            loaded = loaded,
                            onFilter = { kindFilter = it },
                            onOpen = { chosen ->
                                lastClose = null
                                selected = chosen
                            },
                            onAuthor = { openRecords(it) },
                        )
                        WorkTab.POST -> postFace(
                            houses = myHouses,
                            onPost = { kind, title, body, price, where, whenText, houseId ->
                                act({
                                    workRepository.create(
                                        kind, title, body, price, where, whenText, houseId,
                                    )
                                }) {
                                    note = "Your work stands on the board."
                                    tab = WorkTab.MINE
                                    loadAll()
                                }
                            },
                        )
                        WorkTab.MINE -> mineFace(
                            mine = mine,
                            myRecords = myRecords,
                            loaded = loaded,
                            onOpen = { chosen ->
                                lastClose = null
                                selected = chosen
                            },
                            onAuthor = { openRecords(it) },
                        )
                    }
                }
            }
        }
    }
}

/** The board itself: a kind filter in plain words, then the
 *  posts, newest first as the Core sends them. */
private fun androidx.compose.foundation.lazy.LazyListScope.boardFace(
    board: List<WorkPost>,
    kindFilter: String?,
    loaded: Boolean,
    onFilter: (String?) -> Unit,
    onOpen: (WorkPost) -> Unit,
    onAuthor: (String) -> Unit,
) {
    item {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            if (kindFilter == null) {
                MacksieButton(onClick = { onFilter(null) }) { Text("ALL WORK") }
            } else {
                MacksieSecondaryButton(onClick = { onFilter(null) }) { Text("ALL WORK") }
            }
            listOf("need", "skill", "shift").forEach { kind ->
                if (kindFilter == kind) {
                    MacksieButton(onClick = { onFilter(kind) }) { Text(WorkWords.kindWords(kind)) }
                } else {
                    MacksieSecondaryButton(onClick = { onFilter(kind) }) { Text(WorkWords.kindWords(kind)) }
                }
            }
        }
    }
    if (board.isEmpty()) {
        item {
            Text(
                if (loaded) {
                    "No work stands on the board just now. Post the first piece of work."
                } else {
                    "The board is being read…"
                },
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
        }
    }
    items(board, key = { it.id }) { post ->
        PostRow(post = post, onOpen = { onOpen(post) }, onAuthor = { onAuthor(post.author) })
    }
}

/** The post-a-work flow: the kind in plain words, then the
 *  words of the work itself. */
private fun androidx.compose.foundation.lazy.LazyListScope.postFace(
    houses: List<House>,
    onPost: (kind: String, title: String, body: String, price: String, where: String, whenText: String, houseId: String?) -> Unit,
) {
    item { PostWorkForm(houses = houses, onPost = onPost) }
}

@Composable
private fun PostWorkForm(
    houses: List<House>,
    onPost: (kind: String, title: String, body: String, price: String, where: String, whenText: String, houseId: String?) -> Unit,
) {
    var kind by remember { mutableStateOf("need") }
    var title by remember { mutableStateOf("") }
    var body by remember { mutableStateOf("") }
    var price by remember { mutableStateOf("") }
    var where by remember { mutableStateOf("") }
    var whenText by remember { mutableStateOf("") }
    var houseId by remember { mutableStateOf<String?>(null) }
    Column(modifier = Modifier.fillMaxWidth()) {
        Text(
            "Post a piece of work. Say what it is in plain words, and it stands on the board for everyone to see.",
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        Spacer(Modifier.height(12.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            listOf("need", "skill", "shift").forEach { option ->
                if (kind == option) {
                    MacksieButton(onClick = { kind = option }) { Text(WorkWords.kindWords(option)) }
                } else {
                    MacksieSecondaryButton(onClick = { kind = option }) { Text(WorkWords.kindWords(option)) }
                }
            }
        }
        Spacer(Modifier.height(12.dp))
        MacksieTextField(
            value = title,
            onValueChange = { if (it.length <= 80) title = it },
            label = "The work, in a few words (${title.length} of 80)",
            modifier = Modifier.fillMaxWidth(),
            singleLine = true,
        )
        Spacer(Modifier.height(8.dp))
        MacksieTextField(singleLine = false,
            value = body,
            onValueChange = { body = it },
            label = "More words about the work, if it needs them",
            modifier = Modifier.fillMaxWidth(),
            minLines = 3,
        )
        Spacer(Modifier.height(8.dp))
        MacksieTextField(
            value = price,
            onValueChange = { if (it.length <= 80) price = it },
            label = "The price, in your own words",
            modifier = Modifier.fillMaxWidth(),
            singleLine = true,
        )
        Spacer(Modifier.height(4.dp))
        Text(
            "Leave the price empty if this is a gift, or if you want to talk first.",
            style = MaterialTheme.typography.bodySmall,
            color = VioletPale,
        )
        Spacer(Modifier.height(8.dp))
        MacksieTextField(
            value = where,
            onValueChange = { where = it },
            label = "Where the work is, if it has a place",
            modifier = Modifier.fillMaxWidth(),
            singleLine = true,
        )
        Spacer(Modifier.height(8.dp))
        MacksieTextField(
            value = whenText,
            onValueChange = { whenText = it },
            label = "When the work is, in your own words",
            modifier = Modifier.fillMaxWidth(),
            singleLine = true,
        )
        if (houses.isNotEmpty()) {
            Spacer(Modifier.height(12.dp))
            Text(
                "UNDER WHOSE NAME",
                style = MaterialTheme.typography.bodySmall,
                color = GoldBright,
            )
            Spacer(Modifier.height(4.dp))
            Text(
                "Post under your own name, or under one of your houses. " +
                    "Only a house's owner and hands can post under its name.",
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
            Spacer(Modifier.height(4.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                if (houseId == null) {
                    MacksieButton(onClick = { houseId = null }) { Text("MY OWN NAME") }
                } else {
                    MacksieSecondaryButton(onClick = { houseId = null }) { Text("MY OWN NAME") }
                }
                houses.forEach { house ->
                    if (houseId == house.id) {
                        MacksieButton(onClick = { houseId = house.id }) { Text(house.name) }
                    } else {
                        MacksieSecondaryButton(onClick = { houseId = house.id }) { Text(house.name) }
                    }
                }
            }
        }
        Spacer(Modifier.height(16.dp))
        MacksieButton(
            onClick = {
                onPost(kind, title.trim(), body.trim(), price.trim(), where.trim(), whenText.trim(), houseId)
            },
            enabled = title.isNotBlank(),
        ) { Text("POST THIS WORK") }
    }
}

/** MY WORK: my posts in every state, then my Work Records —
 *  the acts, as a list. */
private fun androidx.compose.foundation.lazy.LazyListScope.mineFace(
    mine: MyWork?,
    myRecords: List<WorkRecord>,
    loaded: Boolean,
    onOpen: (WorkPost) -> Unit,
    onAuthor: (String) -> Unit,
) {
    item {
        Text(
            "Your posts, in every state, and the record of work you have done.",
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
    }
    val posts = mine?.posts.orEmpty()
    if (posts.isEmpty()) {
        item {
            Text(
                if (loaded) {
                    "You have posted no work yet."
                } else {
                    "Your work is being read…"
                },
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
        }
    }
    items(posts, key = { "mine-" + it.id }) { post ->
        PostRow(post = post, onOpen = { onOpen(post) }, onAuthor = { onAuthor(post.author) })
    }
    item {
        Spacer(Modifier.height(8.dp))
        Text(
            "MY WORK RECORD",
            style = MaterialTheme.typography.titleMedium,
            color = GoldPale,
        )
        Spacer(Modifier.height(4.dp))
        Text(
            "A record is a list of acts. It is not a score, and it is never a rating.",
            style = MaterialTheme.typography.bodySmall,
            color = VioletPale,
        )
    }
    if (myRecords.isEmpty()) {
        item {
            Text(
                "No acts stand in your record yet. When work you posted or work you did is closed by both people, the act is written here.",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
        }
    }
    items(myRecords, key = { "my-act-" + it.id }) { record ->
        ActRow(record = record)
    }
}

/** One post on a list: its kind in plain words, its title,
 *  who posted it (their name opens their record of acts),
 *  its price as written, and its state. */
@Composable
private fun PostRow(post: WorkPost, onOpen: () -> Unit, onAuthor: () -> Unit) {
    TabletPanel(modifier = Modifier.fillMaxWidth()) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .clickable { onOpen() }
                .padding(12.dp),
        ) {
            Text(
                WorkWords.kindWords(post.kind),
                style = MaterialTheme.typography.bodySmall,
                color = GoldBright,
            )
            Spacer(Modifier.height(2.dp))
            Text(
                post.title,
                style = MaterialTheme.typography.titleMedium,
                color = GoldPale,
            )
            Spacer(Modifier.height(2.dp))
            Text(
                WorkWords.priceWords(post.price),
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
            val postHouse = WorkWords.houseWords(post.house)
            if (postHouse.isNotBlank()) {
                Text(
                    postHouse,
                    style = MaterialTheme.typography.bodySmall,
                    color = GoldBright,
                )
            }
            if (post.where.isNotBlank() || post.whenText.isNotBlank()) {
                Spacer(Modifier.height(2.dp))
                Text(
                    listOf(post.where, post.whenText).filter { it.isNotBlank() }.joinToString(" · "),
                    style = MaterialTheme.typography.bodySmall,
                    color = VioletPale,
                )
            }
            Spacer(Modifier.height(2.dp))
            Text(
                WorkWords.stateWords(post),
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
        }
        Row(modifier = Modifier.padding(horizontal = 12.dp)) {
            MacksieTextButton(onClick = onAuthor) {
                Text("Posted by ${post.author} — see their acts", color = GoldBright)
            }
        }
    }
}

/** One act on a member's record: what the work was, who
 *  posted it, who did it, when it closed, and the price as
 *  it was written. An act, shown as an act. */
@Composable
private fun ActRow(record: WorkRecord) {
    TabletPanel(modifier = Modifier.fillMaxWidth()) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(12.dp),
        ) {
            Text(
                record.title,
                style = MaterialTheme.typography.titleMedium,
                color = GoldPale,
            )
            Spacer(Modifier.height(2.dp))
            Text(
                "Posted by ${record.poster}. Done by ${record.worker}.",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
            val recordHouse = WorkWords.houseWords(record.house)
            if (recordHouse.isNotBlank()) {
                Text(
                    recordHouse,
                    style = MaterialTheme.typography.bodySmall,
                    color = GoldBright,
                )
            }
            val day = WorkWords.dateWords(record.closedAt)
            if (day.isNotBlank()) {
                Text(
                    "Closed on $day.",
                    style = MaterialTheme.typography.bodySmall,
                    color = VioletPale,
                )
            }
            Text(
                WorkWords.priceWords(record.price),
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
            record.receiptRef?.let { receipt ->
                Text(
                    "Note about the payment: $receipt",
                    style = MaterialTheme.typography.bodySmall,
                    color = VioletPale,
                )
            }
        }
    }
}

/** One member's record of acts, reached from their name. */
@Composable
private fun RecordsView(member: String, records: List<WorkRecord>, onBack: () -> Unit) {
    Column(modifier = Modifier.fillMaxWidth()) {
        Row(modifier = Modifier.fillMaxWidth()) {
            MacksieTextButton(onClick = onBack) { Text("‹ BACK", color = VioletPale) }
        }
        Text(
            "THE ACTS OF ${member.uppercase()}",
            style = MaterialTheme.typography.titleMedium,
            color = GoldPale,
        )
        Spacer(Modifier.height(4.dp))
        Text(
            "The work this member has done, as a list of acts. It is not a score, and it is never a rating.",
            style = MaterialTheme.typography.bodySmall,
            color = VioletPale,
        )
        Spacer(Modifier.height(12.dp))
        LazyColumn(verticalArrangement = Arrangement.spacedBy(12.dp)) {
            if (records.isEmpty()) {
                item {
                    Text(
                        "No acts stand in this record yet.",
                        style = MaterialTheme.typography.bodyMedium,
                        color = VioletPale,
                    )
                }
            }
            items(records, key = { "act-" + it.id }) { record ->
                ActRow(record = record)
            }
        }
    }
}

/** One post, whole: its words, its state, and the acts that
 *  stand on it — take, withdraw, and the two-key close. */
@Composable
private fun PostDetail(
    post: WorkPost,
    myName: String,
    lastClose: CloseAnswer?,
    commentsRepository: com.macksie.app.comments.ThreadCommentsRepository? = null,
    onBack: () -> Unit,
    onAuthor: () -> Unit,
    onTake: () -> Unit,
    onWithdraw: () -> Unit,
    onClose: (receipt: String) -> Unit,
) {
    var receipt by remember(post.id) { mutableStateOf("") }
    LazyColumn(verticalArrangement = Arrangement.spacedBy(12.dp)) {
        item {
            Row(modifier = Modifier.fillMaxWidth()) {
                MacksieTextButton(onClick = onBack) { Text("‹ BACK", color = VioletPale) }
            }
            Text(
                WorkWords.kindWords(post.kind),
                style = MaterialTheme.typography.bodySmall,
                color = GoldBright,
            )
            Spacer(Modifier.height(2.dp))
            Text(
                post.title,
                style = MaterialTheme.typography.titleLarge,
                color = GoldPale,
            )
            Spacer(Modifier.height(4.dp))
            MacksieTextButton(onClick = onAuthor) {
                Text("Posted by ${post.author} — see their acts", color = GoldBright)
            }
            if (post.body.isNotBlank()) {
                Text(
                    post.body,
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                )
                Spacer(Modifier.height(4.dp))
            }
            Text(
                WorkWords.priceWords(post.price),
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
            val detailHouse = WorkWords.houseWords(post.house)
            if (detailHouse.isNotBlank()) {
                Text(
                    detailHouse,
                    style = MaterialTheme.typography.bodyMedium,
                    color = GoldBright,
                )
            }
            if (post.where.isNotBlank()) {
                Text(
                    "Where: ${post.where}",
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                )
            }
            if (post.whenText.isNotBlank()) {
                Text(
                    "When: ${post.whenText}",
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                )
            }
            val day = WorkWords.dateWords(post.createdAt)
            if (day.isNotBlank()) {
                Text(
                    "Posted on $day.",
                    style = MaterialTheme.typography.bodySmall,
                    color = VioletPale,
                )
            }
            Spacer(Modifier.height(4.dp))
            Text(
                WorkWords.stateWords(post),
                style = MaterialTheme.typography.bodyMedium,
                color = GoldBright,
            )
            if (commentsRepository != null) {
                Spacer(Modifier.height(8.dp))
                com.macksie.app.ui.comments.ThreadCommentsPanel(
                    repository = commentsRepository,
                    surface = com.macksie.app.comments.ThreadCommentRoads.WORK,
                    first = post.id,
                )
            }
        }

        if (post.state == "open" && post.author != myName) {
            item {
                MacksieButton(onClick = onTake) { Text("TAKE THIS WORK") }
            }
        }
        if (post.author == myName && (post.state == "open" || post.state == "taken")) {
            item {
                MacksieSecondaryButton(onClick = onWithdraw) { Text("WITHDRAW THIS POST") }
            }
        }

        if (post.state == "taken" && WorkWords.isParty(post, myName)) {
            item {
                Column(modifier = Modifier.fillMaxWidth()) {
                    val pending = WorkWords.closePendingWords(post, myName)
                    if (pending.isNotBlank()) {
                        Text(
                            pending,
                            style = MaterialTheme.typography.bodyMedium,
                            color = GoldBright,
                        )
                        Spacer(Modifier.height(8.dp))
                    } else {
                        Text(
                            "When the work is done, say so here. The record is written when both of you say so.",
                            style = MaterialTheme.typography.bodyMedium,
                            color = VioletPale,
                        )
                        Spacer(Modifier.height(8.dp))
                    }
                    MacksieTextField(singleLine = false,
                        value = receipt,
                        onValueChange = { receipt = it },
                        label = "A note about the payment, if you want one — it is kept with the record",
                        modifier = Modifier.fillMaxWidth(),
                    )
                    Spacer(Modifier.height(8.dp))
                    MacksieButton(onClick = { onClose(receipt.trim()) }) {
                        Text(
                            if (post.closePendingBy != null && post.closePendingBy != myName) {
                                "CLOSE IT TOO"
                            } else {
                                "SAY THIS WORK IS DONE"
                            },
                        )
                    }
                }
            }
        }

        val record = lastClose?.record
        if (record != null && record.postId == post.id) {
            item {
                Column(modifier = Modifier.fillMaxWidth()) {
                    Text(
                        "THE RECORD IS WRITTEN",
                        style = MaterialTheme.typography.titleMedium,
                        color = GoldPale,
                    )
                    Spacer(Modifier.height(8.dp))
                    ActRow(record = record)
                }
            }
        }
        if (post.state == "closed") {
            item {
                Text(
                    "This work is closed. Its act stands in the record of the one who did it.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                )
            }
        }
    }
}
