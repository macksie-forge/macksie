package com.macksie.app.ui.rooms
import com.macksie.app.ui.theme.MacksieTextField
import com.macksie.app.ui.theme.MacksieButton
import com.macksie.app.ui.theme.MacksieTextButton
import com.macksie.app.ui.theme.MacksieSecondaryButton

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import com.macksie.app.boards.BoardSummary
import com.macksie.app.boards.BoardsRepository
import com.macksie.app.rooms.ChatRoom
import com.macksie.app.rooms.RoomsRepository
import com.macksie.app.rooms.RoomsWords
import com.macksie.app.ui.theme.GoldBright
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.Starlight
import com.macksie.app.ui.theme.TabletPanel
import com.macksie.app.ui.theme.VioletPale
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/**
 * THE ROOMS (space 10) — the chatrooms face. Open rooms
 * stand with their doors in words; a member joins under a
 * worn name, speaks in the kept stretch, and pins a line to
 * the board to keep it. While a member stands in a room the
 * face breathes for them: a heartbeat keeps their standing,
 * and the room is re-read as it happens. The host's close
 * stands on the host's face only.
 *
 * The family version has no Rooms: this face is reached only
 * through the space-10 door, which the grid never renders
 * for a kid (space 10 is ABSENT, and RoomsDoor pins the
 * guard) — and every road would refuse a family account in
 * the Core's own sentence besides.
 */
class RoomsViewModel(
    private val rooms: RoomsRepository,
    private val boards: BoardsRepository,
    val memberName: String,
) : ViewModel() {

    var openRooms by mutableStateOf<List<ChatRoom>?>(null)
        private set
    var myBoards by mutableStateOf<List<BoardSummary>>(emptyList())
        private set
    var room by mutableStateOf<ChatRoom?>(null)
        private set
    var note by mutableStateOf<String?>(null)
        private set
    var busy by mutableStateOf(false)
        private set

    val standing: Boolean
        get() = room?.myPresence(memberName) != null

    fun refresh() {
        viewModelScope.launch {
            runCatching { rooms.rooms() }.fold(
                onSuccess = { openRooms = it.rooms },
                onFailure = { note = it.message ?: "The rooms could not be read." },
            )
            runCatching { boards.boards() }.getOrNull()?.let { list ->
                myBoards = list.filter { it.inviter == memberName || it.invitee == memberName }
            }
        }
    }

    fun enter(topicId: String) {
        busy = true
        viewModelScope.launch {
            runCatching { rooms.room(topicId) }.fold(
                onSuccess = { room = it; note = null },
                onFailure = { note = it.message ?: "The room could not be read." },
            )
            busy = false
        }
    }

    fun backToList() {
        room = null
        refresh()
    }

    fun join(wornName: String) {
        val current = room ?: return
        busy = true
        viewModelScope.launch {
            runCatching {
                rooms.join(current.topicId, wornName)
                rooms.room(current.topicId)
            }.fold(
                onSuccess = { room = it; note = null },
                onFailure = { note = it.message ?: "The room would not take your name." },
            )
            busy = false
        }
    }

    fun leave() {
        val current = room ?: return
        busy = true
        viewModelScope.launch {
            runCatching { rooms.leave(current.topicId) }
            runCatching { rooms.room(current.topicId) }.getOrNull()?.let { room = it }
            busy = false
        }
    }

    fun speak(body: String) {
        val current = room ?: return
        val text = body.trim()
        if (text.isBlank()) return
        busy = true
        viewModelScope.launch {
            runCatching {
                rooms.post(current.topicId, text)
                rooms.room(current.topicId)
            }.fold(
                onSuccess = { room = it; note = null },
                onFailure = { note = it.message ?: "The room did not take the line." },
            )
            busy = false
        }
    }

    fun pin(messageId: Long) {
        val current = room ?: return
        viewModelScope.launch {
            runCatching {
                rooms.pin(current.topicId, messageId)
                rooms.room(current.topicId)
            }.fold(
                onSuccess = { room = it; note = null },
                onFailure = { note = it.message ?: "The line could not be pinned." },
            )
        }
    }

    fun close() {
        val current = room ?: return
        busy = true
        viewModelScope.launch {
            runCatching { rooms.close(current.topicId) }.fold(
                onSuccess = { room = null; note = "The room is closed."; refresh() },
                onFailure = { note = it.message ?: "The room would not close." },
            )
            busy = false
        }
    }

    fun open(
        topicId: String,
        door: String,
        invited: List<String>,
        allowTrolls: Boolean,
        slowSeconds: Long,
    ) {
        busy = true
        viewModelScope.launch {
            runCatching { rooms.open(topicId, door, invited, allowTrolls, slowSeconds) }.fold(
                onSuccess = { room = it; note = null },
                onFailure = { note = it.message ?: "The room would not open." },
            )
            busy = false
        }
    }

    /** While standing in a room: breathe — a heartbeat keeps
     *  the standing, and the room re-reads as it happens. */
    suspend fun breathe(topicId: String) {
        runCatching { rooms.heartbeat(topicId) }
        runCatching { rooms.room(topicId) }.getOrNull()?.let { fresh ->
            if (room?.topicId == topicId) room = fresh
        }
    }
}

@Composable
fun RoomsScreen(
    roomsRepository: RoomsRepository,
    boardsRepository: BoardsRepository,
    memberName: String,
    onBack: () -> Unit,
) {
    val vm: RoomsViewModel = viewModel(
        key = "rooms-$memberName",
        factory = viewModelFactory {
            initializer { RoomsViewModel(roomsRepository, boardsRepository, memberName) }
        },
    )
    LaunchedEffect(Unit) { vm.refresh() }

    val current = vm.room
    // The heartbeat: while the member stands in the room,
    // breathe every twenty seconds (the Core lets a standing
    // go after ninety quiet seconds).
    LaunchedEffect(current?.topicId, vm.standing) {
        val topicId = current?.topicId ?: return@LaunchedEffect
        if (!vm.standing) return@LaunchedEffect
        while (true) {
            delay(20_000)
            vm.breathe(topicId)
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState()),
    ) {
        Row(modifier = Modifier.fillMaxWidth()) {
            MacksieTextButton(onClick = {
                if (vm.room != null) vm.backToList() else onBack()
            }) {
                Text(if (vm.room != null) "‹ THE ROOMS" else "‹ THE BUTTERFLY", color = VioletPale)
            }
        }
        Spacer(Modifier.height(8.dp))
        Text("THE ROOMS", style = MaterialTheme.typography.titleLarge, color = GoldPale)
        Spacer(Modifier.height(8.dp))
        Text(
            RoomsWords.INTRO,
            style = MaterialTheme.typography.bodyMedium,
            color = Starlight,
        )
        vm.note?.let { note ->
            Spacer(Modifier.height(8.dp))
            Text(note, style = MaterialTheme.typography.bodyMedium, color = GoldBright)
        }
        Spacer(Modifier.height(16.dp))

        if (current == null) {
            RoomsListFace(vm)
        } else {
            RoomFace(vm, current)
        }
    }
}

@Composable
private fun RoomsListFace(vm: RoomsViewModel) {
    val rooms = vm.openRooms
    when {
        rooms == null -> Text(
            "The rooms are being read…",
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        rooms.isEmpty() -> Text(
            "No room stands open. A board's host may open the room beside their board below.",
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        else -> rooms.forEach { room ->
            TabletPanel(modifier = Modifier.fillMaxWidth()) {
                Text(room.name, style = MaterialTheme.typography.titleMedium, color = GoldPale)
                Spacer(Modifier.height(4.dp))
                Text(
                    "Host: ${room.host} · ${RoomsWords.doorWords(room.door)}",
                    style = MaterialTheme.typography.bodyMedium,
                    color = Starlight,
                )
                Text(
                    RoomsWords.slowWords(room.slowSeconds),
                    style = MaterialTheme.typography.bodySmall,
                    color = VioletPale,
                )
                Text(
                    RoomsWords.trollWords(room.allowTrolls),
                    style = MaterialTheme.typography.bodySmall,
                    color = VioletPale,
                )
                Text(
                    RoomsWords.keptWords(room.keptStretch) + " " +
                        RoomsWords.standingWords(room.presence.size),
                    style = MaterialTheme.typography.bodySmall,
                    color = VioletPale,
                )
                Spacer(Modifier.height(8.dp))
                MacksieButton(onClick = { vm.enter(room.topicId) }, enabled = !vm.busy) {
                    Text("ENTER THE ROOM")
                }
            }
            Spacer(Modifier.height(12.dp))
        }
    }

    // ---- open a room beside a board I host ----
    Spacer(Modifier.height(8.dp))
    Text(
        "OPEN A ROOM",
        style = MaterialTheme.typography.titleMedium,
        color = GoldPale,
    )
    Spacer(Modifier.height(4.dp))
    Text(
        "Every board may carry one room with the same name. Only the board's host may open it — " +
            "the Core refuses anyone else, in its own words.",
        style = MaterialTheme.typography.bodyMedium,
        color = VioletPale,
    )
    Spacer(Modifier.height(8.dp))
    if (vm.myBoards.isEmpty()) {
        Text(
            "No board stands in your name yet. Your gifts at the door found your boards.",
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
    } else {
        var chosen by remember { mutableStateOf<String?>(null) }
        var door by remember { mutableStateOf("public") }
        var invitedText by remember { mutableStateOf("") }
        var allowTrolls by remember { mutableStateOf(false) }
        var slowText by remember { mutableStateOf("") }
        vm.myBoards.forEach { board ->
            Row(verticalAlignment = Alignment.CenterVertically) {
                MacksieButton(
                    onClick = { chosen = board.topicId },
                    enabled = chosen != board.topicId,
                ) { Text(board.name ?: board.topicId) }
                if (chosen == board.topicId) {
                    Spacer(Modifier.height(4.dp))
                    Text("  — the room stands beside this board", color = GoldBright)
                }
            }
            Spacer(Modifier.height(6.dp))
        }
        RoomsWords.DOORS.forEach { (word, line) ->
            Row(verticalAlignment = Alignment.CenterVertically) {
                MacksieButton(onClick = { door = word }, enabled = door != word) {
                    Text(word.uppercase())
                }
                Spacer(Modifier.height(4.dp))
                Text("  $line", style = MaterialTheme.typography.bodySmall, color = VioletPale)
            }
            Spacer(Modifier.height(6.dp))
        }
        MacksieTextField(singleLine = false,
            value = invitedText,
            onValueChange = { invitedText = it },
            label = "Invited names, one by one, split by commas",
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(8.dp))
        Row(verticalAlignment = Alignment.CenterVertically) {
            Switch(checked = allowTrolls, onCheckedChange = { allowTrolls = it })
            Text(
                "  " + RoomsWords.trollWords(allowTrolls),
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
        }
        Spacer(Modifier.height(8.dp))
        MacksieTextField(singleLine = false,
            value = slowText,
            onValueChange = { slowText = it.filter { c -> c.isDigit() } },
            label = "Slow mode — seconds between lines (blank for none)",
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(12.dp))
        MacksieButton(
            onClick = {
                val topicId = chosen ?: return@MacksieButton
                vm.open(
                    topicId = topicId,
                    door = door,
                    invited = invitedText.split(","),
                    allowTrolls = allowTrolls,
                    slowSeconds = slowText.toLongOrNull() ?: 0,
                )
            },
            enabled = !vm.busy && chosen != null,
        ) { Text("OPEN THE ROOM") }
    }
}

@Composable
private fun RoomFace(vm: RoomsViewModel, room: ChatRoom) {
    Text(room.name, style = MaterialTheme.typography.titleMedium, color = GoldPale)
    Spacer(Modifier.height(4.dp))
    Text(
        "Host: ${room.host} · ${RoomsWords.doorWords(room.door)}",
        style = MaterialTheme.typography.bodyMedium,
        color = Starlight,
    )
    Text(
        RoomsWords.slowWords(room.slowSeconds) + " " + RoomsWords.trollWords(room.allowTrolls),
        style = MaterialTheme.typography.bodySmall,
        color = VioletPale,
    )
    Text(
        RoomsWords.keptWords(room.keptStretch),
        style = MaterialTheme.typography.bodySmall,
        color = VioletPale,
    )
    Spacer(Modifier.height(12.dp))

    // ---- who stands here, under the names they wear ----
    Text(
        RoomsWords.standingWords(room.presence.size),
        style = MaterialTheme.typography.titleSmall,
        color = GoldPale,
    )
    room.presence.forEach { person ->
        Text(
            "· ${person.wornName}",
            style = MaterialTheme.typography.bodyMedium,
            color = Starlight,
        )
    }
    Spacer(Modifier.height(16.dp))

    // ---- the kept stretch ----
    val messages = room.messages ?: emptyList()
    if (messages.isEmpty()) {
        Text(
            "Nothing has been said yet. The first line is yours, once you stand here.",
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
    } else {
        messages.forEach { message ->
            Column(modifier = Modifier.fillMaxWidth()) {
                Text(
                    if (message.pinned) {
                        "${message.wornName} — PINNED TO THE BOARD"
                    } else {
                        message.wornName
                    },
                    style = MaterialTheme.typography.bodySmall,
                    color = if (message.pinned) GoldBright else VioletPale,
                )
                Text(
                    message.body,
                    style = MaterialTheme.typography.bodyMedium,
                    color = Starlight,
                )
                if (!message.pinned && vm.standing) {
                    MacksieTextButton(onClick = { vm.pin(message.id) }) { Text("PIN TO THE BOARD") }
                }
            }
            Spacer(Modifier.height(8.dp))
        }
    }
    Spacer(Modifier.height(8.dp))

    // ---- join, speak, leave ----
    if (!vm.standing) {
        var worn by remember(room.topicId) { mutableStateOf("") }
        MacksieTextField(singleLine = false,
            value = worn,
            onValueChange = { worn = it },
            label = "The name you wear here (blank for your own name)",
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(8.dp))
        MacksieButton(onClick = { vm.join(worn) }, enabled = !vm.busy) { Text("JOIN THE ROOM") }
    } else {
        var draft by remember(room.topicId) { mutableStateOf("") }
        MacksieTextField(singleLine = false,
            value = draft,
            onValueChange = { draft = it },
            label = "Say it as it happens",
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(8.dp))
        Row {
            MacksieButton(
                onClick = { vm.speak(draft); draft = "" },
                enabled = !vm.busy && draft.isNotBlank(),
            ) { Text("SPEAK") }
            Spacer(Modifier.height(4.dp))
            MacksieSecondaryButton(onClick = { vm.leave() }, enabled = !vm.busy) { Text("LEAVE") }
        }
        if (room.hostedBy(vm.memberName)) {
            Spacer(Modifier.height(12.dp))
            MacksieSecondaryButton(onClick = { vm.close() }, enabled = !vm.busy) {
                Text("CLOSE THE ROOM")
            }
        }
    }
}
