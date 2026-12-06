package com.macksie.app.ui.houses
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
import com.macksie.app.houses.HousesWords
import com.macksie.app.ledger.LedgerFace
import com.macksie.app.ledger.LedgerRepository
import com.macksie.app.ledger.LedgerWords
import com.macksie.app.meetings.MeetingDoor
import com.macksie.app.meetings.MeetingWords
import com.macksie.app.meetings.MeetingsRepository
import com.macksie.app.papers.Paper
import com.macksie.app.papers.PapersRepository
import com.macksie.app.papers.PapersWords
import com.macksie.app.ui.ledger.ledgerFaceItems
import com.macksie.app.ui.meetings.HouseRoomFace
import com.macksie.app.ui.theme.GoldBright
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.TabletPanel
import com.macksie.app.ui.theme.VioletPale
import com.macksie.app.work.WorkPost
import com.macksie.app.work.WorkRecord
import com.macksie.app.work.WorkRepository
import com.macksie.app.work.WorkWords
import kotlinx.coroutines.launch

private enum class HouseTab { PEOPLE, BOARD, PAPERS, LEDGER }

/**
 * THE HOUSES (MEETINGS-AND-WORK.md §4.5, slice W3): a house
 * is a named thing a member holds — a business inside the
 * kingdom, not a new kind of account. This room holds my
 * houses, the making of a house, and one house's door: its
 * people, its board section, its papers drawer, its Ledger
 * face, and its morning room.
 *
 * Nothing new is invented under a house's name: the board
 * section is the Work Board's posts under the house, the
 * drawer is the Papers under the house, the money face is
 * the Ledger under the house, and the room is the house's
 * one standing meeting room, entered through the meetings
 * faces. Five rooms, one name over the door.
 *
 * Family accounts have no houses at all (§5): the grid
 * hides this room's door wherever /me names the family
 * standing, and where it does not, the Core's family
 * sentence stands as this room's whole face, verbatim.
 */
@Composable
fun HousesScreen(
    housesRepository: HousesRepository,
    workRepository: WorkRepository,
    papersRepository: PapersRepository,
    ledgerRepository: LedgerRepository,
    meetingsRepository: MeetingsRepository,
    myName: String,
    onBack: () -> Unit,
) {
    val scope = rememberCoroutineScope()
    var houses by remember { mutableStateOf<List<House>>(emptyList()) }
    var selected by remember { mutableStateOf<House?>(null) }
    var tab by remember { mutableStateOf(HouseTab.PEOPLE) }
    var board by remember { mutableStateOf<List<WorkPost>>(emptyList()) }
    var records by remember { mutableStateOf<List<WorkRecord>>(emptyList()) }
    var drawer by remember { mutableStateOf<List<Paper>>(emptyList()) }
    var houseFace by remember { mutableStateOf<LedgerFace?>(null) }
    var faceLoaded by remember { mutableStateOf(false) }
    var roomDoor by remember { mutableStateOf<MeetingDoor?>(null) }
    var inRoom by remember { mutableStateOf(false) }
    var loaded by remember { mutableStateOf(false) }
    var note by remember { mutableStateOf<String?>(null) }
    var familyRefusal by remember { mutableStateOf<String?>(null) }

    fun spokenFailure(error: Throwable) {
        val message = error.message ?: "The road is closed just now."
        if (message == HousesWords.FAMILY_SENTENCE || message == LedgerWords.FAMILY_SENTENCE) {
            familyRefusal = message
        } else if (note == null) {
            note = message
        }
    }

    fun loadHouses() {
        scope.launch {
            runCatching { housesRepository.houses() }
                .onSuccess { houses = it }
                .onFailure { spokenFailure(it) }
            loaded = true
        }
    }
    LaunchedEffect(Unit) { loadHouses() }

    fun loadHouse(house: House) {
        scope.launch {
            runCatching { workRepository.houseBoard(house.id) }
                .onSuccess { board = it }
                .onFailure { spokenFailure(it) }
            runCatching { workRepository.houseRecords(house.id) }
                .onSuccess { records = it }
                .onFailure { spokenFailure(it) }
            runCatching { papersRepository.housePapers(house.id) }
                .onSuccess { drawer = it }
                .onFailure { spokenFailure(it) }
            runCatching { ledgerRepository.face(house.id) }
                .onSuccess { houseFace = it }
                .onFailure { spokenFailure(it) }
            faceLoaded = true
        }
    }

    fun openHouse(house: House) {
        selected = house
        tab = HouseTab.PEOPLE
        roomDoor = null
        board = emptyList()
        records = emptyList()
        drawer = emptyList()
        houseFace = null
        faceLoaded = false
        loadHouse(house)
    }

    fun act(block: suspend () -> Unit, after: () -> Unit = {}) {
        scope.launch {
            runCatching { block() }.fold(
                onSuccess = { after() },
                onFailure = { spokenFailure(it) },
            )
        }
    }

    val door = roomDoor
    if (inRoom && door != null) {
        HouseRoomFace(
            repository = meetingsRepository,
            roomId = door.id,
            myName = myName,
            onBack = { inRoom = false },
        )
        return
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
            Text(
                refusal,
                style = MaterialTheme.typography.bodyLarge,
                color = GoldPale,
            )
            return@Column
        }

        val house = selected
        if (house == null) {
            Text(
                "THE HOUSES",
                style = MaterialTheme.typography.titleLarge,
                color = GoldPale,
            )
            Spacer(Modifier.height(8.dp))
            Text(
                "A house is a named thing you hold: a business, with its own people, " +
                    "its own board, its own papers, its own money face, and its own room.",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
            note?.let { spoken ->
                Spacer(Modifier.height(10.dp))
                Text(spoken, style = MaterialTheme.typography.bodyMedium, color = GoldBright)
            }
            Spacer(Modifier.height(16.dp))
            LazyColumn(
                modifier = Modifier.weight(1f),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                item { MakeHouseForm(onMake = { name ->
                    act({ housesRepository.create(name) }) {
                        note = "The house stands. You hold it."
                        loadHouses()
                    }
                }) }
                item {
                    Text(
                        "MY HOUSES",
                        style = MaterialTheme.typography.titleMedium,
                        color = GoldPale,
                    )
                }
                if (houses.isEmpty()) {
                    item {
                        Text(
                            if (loaded) {
                                "No house stands under your name yet. Found the first one above."
                            } else {
                                "Your houses are being read…"
                            },
                            style = MaterialTheme.typography.bodyMedium,
                            color = VioletPale,
                        )
                    }
                }
                items(houses, key = { it.id }) { standing ->
                    TabletPanel(modifier = Modifier.fillMaxWidth()) {
                        Column(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable { openHouse(standing) }
                                .padding(12.dp),
                        ) {
                            Text(
                                standing.name,
                                style = MaterialTheme.typography.titleMedium,
                                color = GoldPale,
                            )
                            Spacer(Modifier.height(2.dp))
                            Text(
                                HousesWords.standingWords(standing, myName),
                                style = MaterialTheme.typography.bodyMedium,
                                color = VioletPale,
                            )
                            Text(
                                HousesWords.peopleWords(standing),
                                style = MaterialTheme.typography.bodySmall,
                                color = VioletPale,
                            )
                        }
                    }
                }
            }
            return@Column
        }

        // -- one house's door --------------------------------
        Row(modifier = Modifier.fillMaxWidth()) {
            MacksieTextButton(onClick = { selected = null }) { Text("‹ MY HOUSES", color = VioletPale) }
        }
        Text(
            house.name,
            style = MaterialTheme.typography.titleLarge,
            color = GoldPale,
        )
        Spacer(Modifier.height(4.dp))
        Text(
            HousesWords.standingWords(house, myName) + " " + HousesWords.peopleWords(house),
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        Spacer(Modifier.height(12.dp))
        val standingDoor = roomDoor
        if (standingDoor == null) {
            MacksieSecondaryButton(onClick = {
                act({ roomDoor = housesRepository.houseRoom(house.id) })
            }) { Text("OPEN THE HOUSE'S ROOM") }
        } else {
            Text(
                "The house's room: ${standingDoor.name}. " +
                    MeetingWords.doorLine(standingDoor),
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
            Spacer(Modifier.height(4.dp))
            MacksieButton(onClick = { inRoom = true }) { Text("ENTER THE ROOM") }
        }
        note?.let { spoken ->
            Spacer(Modifier.height(10.dp))
            Text(spoken, style = MaterialTheme.typography.bodyMedium, color = GoldBright)
        }
        Spacer(Modifier.height(16.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            MacksieButton(onClick = { tab = HouseTab.PEOPLE }) { Text("THE PEOPLE") }
            MacksieButton(onClick = { tab = HouseTab.BOARD }) { Text("THE BOARD") }
            MacksieButton(onClick = { tab = HouseTab.PAPERS }) { Text("THE PAPERS") }
            MacksieButton(onClick = { tab = HouseTab.LEDGER }) { Text("THE LEDGER") }
        }
        Spacer(Modifier.height(16.dp))
        LazyColumn(
            modifier = Modifier.weight(1f),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            when (tab) {
                HouseTab.PEOPLE -> peopleItems(
                    house = house,
                    myName = myName,
                    onAddHand = { member ->
                        act({ selected = housesRepository.setHand(house.id, member, "add") }) {
                            note = "$member is a hand of this house now."
                            loadHouses()
                        }
                    },
                    onRemoveHand = { member ->
                        act({ selected = housesRepository.setHand(house.id, member, "remove") }) {
                            note = "$member is a hand of this house no longer."
                            loadHouses()
                        }
                    },
                )
                HouseTab.BOARD -> boardItems(board = board, records = records)
                HouseTab.PAPERS -> drawerItems(drawer = drawer)
                HouseTab.LEDGER -> ledgerFaceItems(
                    face = houseFace,
                    loaded = faceLoaded,
                    myName = myName,
                    onPaid = { invoice, receipt ->
                        act({ ledgerRepository.markPaid(invoice.id, receipt) }) {
                            note = "The invoice is marked paid. The money went in the world, not in this app."
                            loadHouse(house)
                        }
                    },
                    onUnpaid = { invoice ->
                        act({ ledgerRepository.markUnpaid(invoice.id) }) {
                            note = "The invoice is marked unpaid again. The disagreement stands in the open."
                            loadHouse(house)
                        }
                    },
                    showShop = false,
                )
            }
        }
    }
}

/** Found a house: a name, in plain words. */
@Composable
private fun MakeHouseForm(onMake: (String) -> Unit) {
    var name by remember { mutableStateOf("") }
    Column(modifier = Modifier.fillMaxWidth()) {
        Text(
            "Found a house. Give it a name, and you hold it.",
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        Spacer(Modifier.height(8.dp))
        MacksieTextField(
            value = name,
            onValueChange = { if (it.length <= 80) name = it },
            label = "The house's name (${name.length} of 80)",
            modifier = Modifier.fillMaxWidth(),
            singleLine = true,
        )
        Spacer(Modifier.height(8.dp))
        MacksieButton(
            onClick = { onMake(name.trim()) },
            enabled = name.isNotBlank(),
        ) { Text("FOUND THIS HOUSE") }
    }
}

/** The house's people: its owner, its hands, and — for the
 *  owner alone — the naming and the letting go of hands.
 *  Names are typed words; a wrong name refuses in the
 *  Core's plain words, shown whole. */
private fun androidx.compose.foundation.lazy.LazyListScope.peopleItems(
    house: House,
    myName: String,
    onAddHand: (String) -> Unit,
    onRemoveHand: (String) -> Unit,
) {
    item {
        Text(
            "The house's people: the one who holds it, and the hands they name. " +
                "Anyone may buy from a house — a customer needs no place here.",
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        Spacer(Modifier.height(8.dp))
        Text(
            "Held by ${house.owner}.",
            style = MaterialTheme.typography.bodyLarge,
            color = GoldPale,
        )
    }
    if (house.hands.isEmpty()) {
        item {
            Text(
                "No hands are named yet.",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
        }
    }
    items(house.hands, key = { "hand-$it" }) { hand ->
        TabletPanel(modifier = Modifier.fillMaxWidth()) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(12.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Text(
                    hand,
                    style = MaterialTheme.typography.bodyLarge,
                    color = GoldPale,
                )
                if (HousesWords.isOwner(house, myName)) {
                    MacksieSecondaryButton(onClick = { onRemoveHand(hand) }) {
                        Text("LET THIS HAND GO")
                    }
                }
            }
        }
    }
    if (HousesWords.isOwner(house, myName)) {
        item { AddHandForm(onAddHand = onAddHand) }
    }
}

/** Name a hand: the member's name, typed. */
@Composable
private fun AddHandForm(onAddHand: (String) -> Unit) {
    var member by remember { mutableStateOf("") }
    Column(modifier = Modifier.fillMaxWidth()) {
        Spacer(Modifier.height(4.dp))
        Text(
            "Name a hand. A hand can work under the house's name, sit in its room, " +
                "read its drawer, and see its money face.",
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        Spacer(Modifier.height(8.dp))
        MacksieTextField(
            value = member,
            onValueChange = { member = it },
            label = "The member's name",
            modifier = Modifier.fillMaxWidth(),
            singleLine = true,
        )
        Spacer(Modifier.height(8.dp))
        MacksieButton(
            onClick = {
                onAddHand(member.trim())
                member = ""
            },
            enabled = member.isNotBlank(),
        ) { Text("NAME THIS HAND") }
    }
}

/** The house's board section: its open posts, and its Work
 *  Records — the acts that stood under its name. */
private fun androidx.compose.foundation.lazy.LazyListScope.boardItems(
    board: List<WorkPost>,
    records: List<WorkRecord>,
) {
    item {
        Text(
            "The house's board: the work that stands open under its name. " +
                "Work on a post from the Work Board itself.",
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
    }
    if (board.isEmpty()) {
        item {
            Text(
                "No work stands open under this house's name yet.",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
        }
    }
    items(board, key = { "post-" + it.id }) { post ->
        TabletPanel(modifier = Modifier.fillMaxWidth()) {
            Column(modifier = Modifier.padding(12.dp)) {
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
                Text(
                    WorkWords.stateWords(post),
                    style = MaterialTheme.typography.bodySmall,
                    color = VioletPale,
                )
            }
        }
    }
    item {
        Spacer(Modifier.height(8.dp))
        Text(
            "THE HOUSE'S RECORD",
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
    if (records.isEmpty()) {
        item {
            Text(
                "No acts stand under this house's name yet.",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
        }
    }
    items(records, key = { "act-" + it.id }) { record ->
        TabletPanel(modifier = Modifier.fillMaxWidth()) {
            Column(modifier = Modifier.padding(12.dp)) {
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
            }
        }
    }
}

/** The house's papers drawer: the papers that rest under
 *  its name. A private paper here is read by the house's
 *  people; an agreement keeps its own law — its two
 *  parties only, wherever it rests. */
private fun androidx.compose.foundation.lazy.LazyListScope.drawerItems(drawer: List<Paper>) {
    item {
        Text(
            "The house's drawer: the papers that rest under its name. " +
                "Read a paper whole in the Papers room.",
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
    }
    if (drawer.isEmpty()) {
        item {
            Text(
                "The drawer stands empty.",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
        }
    }
    items(drawer, key = { "paper-" + it.id }) { paper ->
        TabletPanel(modifier = Modifier.fillMaxWidth()) {
            Column(modifier = Modifier.padding(12.dp)) {
                Text(
                    PapersWords.kindWords(paper.kind),
                    style = MaterialTheme.typography.bodySmall,
                    color = GoldBright,
                )
                Spacer(Modifier.height(2.dp))
                Text(
                    paper.title,
                    style = MaterialTheme.typography.titleMedium,
                    color = GoldPale,
                )
                Spacer(Modifier.height(2.dp))
                Text(
                    "Kept by ${paper.owner}.",
                    style = MaterialTheme.typography.bodySmall,
                    color = VioletPale,
                )
            }
        }
    }
}
