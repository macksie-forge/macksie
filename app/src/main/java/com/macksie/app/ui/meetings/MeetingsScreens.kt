package com.macksie.app.ui.meetings
import com.macksie.app.ui.theme.MacksieTextField
import com.macksie.app.ui.theme.MacksieButton
import com.macksie.app.ui.theme.MacksieTextButton
import com.macksie.app.ui.theme.MacksieSecondaryButton

import android.Manifest
import android.app.Activity
import android.app.DatePickerDialog
import android.app.TimePickerDialog
import android.content.Context
import android.content.pm.PackageManager
import android.media.projection.MediaProjectionManager
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.content.ContextCompat
import com.macksie.app.meetings.JoinAnswer
import com.macksie.app.meetings.LiveDoor
import com.macksie.app.meetings.LiveRoom
import com.macksie.app.meetings.LiveWords
import com.macksie.app.meetings.LivesWire
import com.macksie.app.meetings.MeetingDoor
import com.macksie.app.meetings.MeetingEngine
import com.macksie.app.meetings.MeetingParticipant
import com.macksie.app.meetings.MeetingRoom
import com.macksie.app.meetings.MeetingWords
import com.macksie.app.meetings.MeetingsRepository
import com.macksie.app.ui.theme.GoldBright
import com.macksie.app.ui.theme.Hairline
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.IndigoDeep
import com.macksie.app.ui.theme.Starlight
import com.macksie.app.ui.theme.VioletPale
import io.livekit.android.room.track.VideoTrack
import io.livekit.android.renderer.TextureViewRenderer
import java.util.Calendar
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** Where the meetings section stands: the doors, the making of
 *  a room, one room's thread, or inside the meeting itself. */
private sealed interface MeetingsNav {
    data object Doors : MeetingsNav
    data object Create : MeetingsNav
    data class RoomDoor(val id: String) : MeetingsNav
    data class Live(val door: MeetingDoor, val join: JoinAnswer) : MeetingsNav
}

/**
 * MEETINGS, inside Talk (MEETINGS-AND-WORK.md §§1–2, slice M1):
 * a meeting is a room with a door — the doors stand here, under
 * the thread, and a tap walks through one. Buttons, not boxes;
 * plain short words; the Core's refusals shown as-is.
 */
@Composable
fun MeetingsSection(
    repository: MeetingsRepository,
    myName: String,
) {
    var nav by remember { mutableStateOf<MeetingsNav>(MeetingsNav.Doors) }
    Column(modifier = Modifier.fillMaxWidth()) {
        Spacer(Modifier.height(20.dp))
        Text("MEETINGS", style = MaterialTheme.typography.titleMedium, color = GoldPale)
        Spacer(Modifier.height(4.dp))
        Text(
            "Rooms with a door. A stage, a floor, and a thread.",
            style = MaterialTheme.typography.bodySmall, color = VioletPale,
        )
        Spacer(Modifier.height(10.dp))
        when (val here = nav) {
            MeetingsNav.Doors -> MeetingsDoors(
                repository = repository,
                onOpen = { nav = MeetingsNav.RoomDoor(it) },
                onCreate = { nav = MeetingsNav.Create },
            )
            MeetingsNav.Create -> MeetingCreate(
                repository = repository,
                onMade = { nav = MeetingsNav.RoomDoor(it) },
                onBack = { nav = MeetingsNav.Doors },
            )
            is MeetingsNav.RoomDoor -> MeetingRoomScreen(
                repository = repository,
                roomId = here.id,
                myName = myName,
                onEnter = { door, join -> nav = MeetingsNav.Live(door, join) },
                onBack = { nav = MeetingsNav.Doors },
            )
            is MeetingsNav.Live -> MeetingLiveScreen(
                repository = repository,
                door = here.door,
                join = here.join,
                myName = myName,
                onLeave = { nav = MeetingsNav.RoomDoor(here.door.id) },
            )
        }
        LivesSection(repository = repository, myName = myName)
    }
}

@Composable
private fun MeetingsDoors(
    repository: MeetingsRepository,
    onOpen: (String) -> Unit,
    onCreate: () -> Unit,
) {
    val scope = rememberCoroutineScope()
    var doors by remember { mutableStateOf<List<MeetingDoor>?>(null) }
    var note by remember { mutableStateOf<String?>(null) }

    fun refresh() {
        scope.launch {
            runCatching { repository.meetings() }.fold(
                onSuccess = { doors = it },
                onFailure = { note = it.message },
            )
        }
    }
    LaunchedEffect(Unit) { refresh() }

    note?.let {
        Text(it, style = MaterialTheme.typography.bodySmall, color = GoldBright)
        Spacer(Modifier.height(6.dp))
    }
    val list = doors
    when {
        list == null -> Text("The doors are being read…", color = VioletPale)
        list.isEmpty() -> Text(
            "No rooms stand yet. Make the first one.",
            style = MaterialTheme.typography.bodyMedium, color = VioletPale,
        )
        else -> list.forEach { door ->
            DoorCard(door = door, onOpen = { onOpen(door.id) })
            Spacer(Modifier.height(8.dp))
        }
    }
    Spacer(Modifier.height(6.dp))
    MacksieButton(onClick = onCreate) { Text("NEW ROOM") }
}

/** One door, as a line: the room's name, its host, and the door
 *  line in plain words, standing on a hairline — the design pass's
 *  row, not a bordered box. A tap opens the room. */
@Composable
private fun DoorCard(door: MeetingDoor, onOpen: () -> Unit) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clickable { onOpen() },
    ) {
        Hairline()
        Spacer(Modifier.height(10.dp))
        Text(
            door.name + if (door.persistent) " · standing" else "",
            style = MaterialTheme.typography.titleMedium, color = GoldBright,
        )
        Text(
            "Host: ${door.host}",
            style = MaterialTheme.typography.bodySmall, color = VioletPale,
        )
        Text(
            MeetingWords.doorLine(door),
            style = MaterialTheme.typography.bodySmall, color = GoldPale,
        )
        if (door.placement == "relay") {
            Text(
                MeetingWords.RELAY_TRUTH,
                style = MaterialTheme.typography.bodySmall, color = VioletPale,
            )
        }
        Spacer(Modifier.height(2.dp))
    }
}

@Composable
private fun MeetingCreate(
    repository: MeetingsRepository,
    onMade: (String) -> Unit,
    onBack: () -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var name by remember { mutableStateOf("") }
    var members by remember { mutableStateOf("") }
    var persistent by remember { mutableStateOf(false) }
    var scheduled by remember { mutableStateOf(false) }
    var scheduledAt by remember { mutableStateOf<Long?>(null) }
    var note by remember { mutableStateOf<String?>(null) }
    // Placement (M2): the maker's choice, in plain words. The
    // seal follows the placement's default — hearth sealed,
    // relay open — until the maker touches the seal themselves.
    var placement by remember { mutableStateOf("hearth") }
    var sealed by remember { mutableStateOf(true) }
    var sealedTouched by remember { mutableStateOf(false) }

    fun choosePlacement(next: String) {
        placement = next
        if (!sealedTouched) sealed = next == "hearth"
    }

    Text("MAKE A ROOM", style = MaterialTheme.typography.titleMedium, color = GoldPale)
    Spacer(Modifier.height(8.dp))
    MacksieTextField(
        value = name,
        onValueChange = { name = it },
        label = "The room's name",
        singleLine = true,
        modifier = Modifier.fillMaxWidth(),
    )
    Spacer(Modifier.height(8.dp))
    MacksieTextField(singleLine = false,
        value = members,
        onValueChange = { members = it },
        label = "Members, by name — parted by commas",
        modifier = Modifier.fillMaxWidth(),
    )
    Spacer(Modifier.height(10.dp))
    Text("Where does the room stand?", color = VioletPale)
    Text(
        "In this house: the room runs on a home computer. Good for small rooms. " +
            "On the kingdom's relay: the room runs on the kingdom's server. Good for big rooms.",
        style = MaterialTheme.typography.bodySmall, color = VioletPale,
    )
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        MacksieButton(onClick = { choosePlacement("hearth") }) {
            Text(if (placement == "hearth") "[In this house]" else "In this house")
        }
        MacksieSecondaryButton(onClick = { choosePlacement("relay") }) {
            Text(if (placement == "relay") "[On the kingdom's relay]" else "On the kingdom's relay")
        }
    }
    if (placement == "relay") {
        Spacer(Modifier.height(6.dp))
        Text(
            MeetingWords.RELAY_TRUTH,
            style = MaterialTheme.typography.bodySmall, color = GoldPale,
        )
    }
    Spacer(Modifier.height(10.dp))
    Text(
        "Sealed: only the people in the room can hear it. No house and no relay can listen.",
        color = VioletPale,
    )
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        MacksieButton(onClick = { sealed = true; sealedTouched = true }) {
            Text(if (sealed) "[YES]" else "YES")
        }
        MacksieSecondaryButton(onClick = { sealed = false; sealedTouched = true }) {
            Text(if (!sealed) "[NO]" else "NO")
        }
    }
    Spacer(Modifier.height(10.dp))
    Text("Does the room stand after the meeting ends?", color = VioletPale)
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        MacksieButton(onClick = { persistent = true }) { Text(if (persistent) "[YES]" else "YES") }
        MacksieSecondaryButton(onClick = { persistent = false }) { Text(if (!persistent) "[NO]" else "NO") }
    }
    Spacer(Modifier.height(10.dp))
    Text("Is there an hour on the door?", color = VioletPale)
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        MacksieButton(onClick = { scheduled = true }) { Text(if (scheduled) "[YES]" else "YES") }
        MacksieSecondaryButton(onClick = { scheduled = false; scheduledAt = null }) {
            Text(if (!scheduled) "[NO]" else "NO")
        }
    }
    if (scheduled) {
        Spacer(Modifier.height(8.dp))
        MacksieSecondaryButton(onClick = { pickHour(context) { scheduledAt = it } }) {
            Text(
                scheduledAt?.let { "Hour: ${MeetingWords.hourWords(it)}" }
                    ?: "PICK THE DAY AND HOUR",
            )
        }
    }
    note?.let {
        Spacer(Modifier.height(8.dp))
        Text(it, style = MaterialTheme.typography.bodyMedium, color = GoldBright)
    }
    Spacer(Modifier.height(12.dp))
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        MacksieButton(
            enabled = name.isNotBlank() && (!scheduled || scheduledAt != null),
            onClick = {
                scope.launch {
                    runCatching {
                        repository.create(
                            name = name.trim(),
                            members = members.split(",").map { it.trim() }.filter { it.isNotBlank() },
                            persistent = persistent,
                            scheduledAt = if (scheduled) scheduledAt else null,
                            cap = null,
                            placement = placement,
                            sealed = sealed,
                        )
                    }.fold(
                        onSuccess = { onMade(it.id) },
                        onFailure = { note = it.message },
                    )
                }
            },
        ) { Text("MAKE THE ROOM") }
        MacksieSecondaryButton(onClick = onBack) { Text("BACK") }
    }
}

/** The day, then the hour — the system's own pickers. */
private fun pickHour(context: Context, onPicked: (Long) -> Unit) {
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
                now.get(Calendar.HOUR_OF_DAY), now.get(Calendar.MINUTE), true,
            ).show()
        },
        now.get(Calendar.YEAR), now.get(Calendar.MONTH), now.get(Calendar.DAY_OF_MONTH),
    ).show()
}

@Composable
private fun MeetingRoomScreen(
    repository: MeetingsRepository,
    roomId: String,
    myName: String,
    onEnter: (MeetingDoor, JoinAnswer) -> Unit,
    onBack: () -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var room by remember { mutableStateOf<MeetingRoom?>(null) }
    var note by remember { mutableStateOf<String?>(null) }
    var draft by remember { mutableStateOf("") }

    fun refresh() {
        scope.launch {
            runCatching { repository.room(roomId) }.fold(
                onSuccess = { room = it },
                onFailure = { note = it.message },
            )
        }
    }
    LaunchedEffect(roomId) { refresh() }

    val permissions = rememberLauncherForActivityResult(
        ActivityResultContracts.RequestMultiplePermissions(),
    ) { refresh() }

    fun enter() {
        scope.launch {
            runCatching { repository.join(roomId) }.fold(
                onSuccess = { join ->
                    val current = room
                    if (current != null) onEnter(current.door, join)
                },
                onFailure = { note = it.message },
            )
        }
    }

    fun reachForTheDoor() {
        val wanted = listOf(Manifest.permission.RECORD_AUDIO, Manifest.permission.CAMERA)
        val missing = wanted.filter {
            ContextCompat.checkSelfPermission(context, it) != PackageManager.PERMISSION_GRANTED
        }
        if (missing.isEmpty()) enter() else permissions.launch(missing.toTypedArray())
    }

    val current = room
    Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
        Text(
            current?.door?.name ?: "A ROOM",
            style = MaterialTheme.typography.titleMedium, color = GoldPale,
        )
        MacksieSecondaryButton(onClick = onBack) { Text("BACK") }
    }
    if (current == null) {
        Spacer(Modifier.height(8.dp))
        Text(note ?: "The room is being read…", color = VioletPale)
        return
    }
    Spacer(Modifier.height(4.dp))
    Text(
        MeetingWords.doorLine(current.door),
        style = MaterialTheme.typography.bodySmall, color = GoldPale,
    )
    if (current.door.placement == "relay") {
        Text(
            MeetingWords.RELAY_TRUTH,
            style = MaterialTheme.typography.bodySmall, color = VioletPale,
        )
    }
    Text(
        "Host: ${current.door.host} · In the room: ${current.door.members.joinToString(", ")}",
        style = MaterialTheme.typography.bodySmall, color = VioletPale,
    )
    if (current.door.host == myName) {
        // The host's move act (M2): a room that has outgrown
        // the house walks to the relay through a door, in the
        // open — and can be brought home the same way. The
        // Core's refusal, when it refuses, is shown verbatim.
        Spacer(Modifier.height(6.dp))
        MacksieSecondaryButton(onClick = {
            val to = if (current.door.placement == "relay") "hearth" else "relay"
            scope.launch {
                runCatching { repository.move(roomId, to) }.fold(
                    onSuccess = { refresh() },
                    onFailure = { note = it.message },
                )
            }
        }) {
            Text(if (current.door.placement == "relay") "BRING IT HOME" else "MOVE TO THE RELAY")
        }
        Text(
            "This changes where the room runs. The room, its people, and its thread stay the same.",
            style = MaterialTheme.typography.bodySmall, color = VioletPale,
        )
    }
    note?.let {
        Spacer(Modifier.height(6.dp))
        Text(it, style = MaterialTheme.typography.bodyMedium, color = GoldBright)
    }
    Spacer(Modifier.height(10.dp))
    LazyColumn(
        modifier = Modifier.fillMaxWidth().height(240.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        if (current.posts.isEmpty()) {
            item {
                Text(
                    "Nothing written yet. The thread is the room's memory.",
                    color = VioletPale, style = MaterialTheme.typography.bodyMedium,
                )
            }
        }
        items(current.posts) { post ->
            if (post.system) {
                // A system line: the house speaking in the thread
                // — a host act, a door change. Quiet and centred,
                // never a bubble, as Talk's own lines stand.
                Text(
                    post.body,
                    style = MaterialTheme.typography.bodySmall,
                    color = VioletPale,
                    modifier = Modifier.fillMaxWidth().padding(vertical = 2.dp),
                )
            } else {
                Text(
                    "${post.author}: ${post.body}",
                    style = MaterialTheme.typography.bodyMedium, color = Starlight,
                )
            }
        }
    }
    Spacer(Modifier.height(8.dp))
    Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        MacksieTextField(
            value = draft,
            onValueChange = { draft = it },
            label = "Word",
            singleLine = true,
            modifier = Modifier.weight(1f),
        )
        MacksieButton(onClick = {
            val body = draft
            if (body.isNotBlank()) {
                draft = ""
                scope.launch {
                    runCatching { repository.post(roomId, body) }.fold(
                        onSuccess = { refresh() },
                        onFailure = { note = it.message },
                    )
                }
            }
        }) { Text("Send") }
    }
    Spacer(Modifier.height(10.dp))
    MacksieButton(onClick = ::reachForTheDoor) { Text("ENTER") }
    if (missingPermissionsNote(context)) {
        Text(
            "Without leave for the microphone and camera, you enter on the floor — you can hear and see, and write in the thread.",
            style = MaterialTheme.typography.bodySmall, color = VioletPale,
        )
    }
}

private fun missingPermissionsNote(context: Context): Boolean =
    ContextCompat.checkSelfPermission(context, Manifest.permission.RECORD_AUDIO) !=
        PackageManager.PERMISSION_GRANTED ||
        ContextCompat.checkSelfPermission(context, Manifest.permission.CAMERA) !=
        PackageManager.PERMISSION_GRANTED

@Composable
private fun MeetingLiveScreen(
    repository: MeetingsRepository,
    door: MeetingDoor,
    join: JoinAnswer,
    myName: String,
    onLeave: () -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val engine = remember { MeetingEngine(context.applicationContext) }
    val participants by engine.participants.collectAsState()
    val connection by engine.connection.collectAsState()
    val cameraOn by engine.cameraOn.collectAsState()
    val micOn by engine.micOn.collectAsState()
    val sharing by engine.sharing.collectAsState()
    var note by remember { mutableStateOf<String?>(null) }
    var doorNow by remember { mutableStateOf(door) }
    var myHandUp by remember { mutableStateOf(myName in door.hands) }
    var chosen by remember { mutableStateOf<String?>(null) }

    LaunchedEffect(Unit) {
        runCatching { engine.connect(join) }.onFailure { note = it.message }
        // The door's truth (hands, the stage, who is here) is
        // re-read while the meeting stands.
        while (true) {
            delay(5_000)
            runCatching { repository.room(door.id) }.onSuccess { fresh ->
                doorNow = fresh.door
                myHandUp = myName in fresh.door.hands
            }
        }
    }
    DisposableEffect(Unit) { onDispose { engine.disconnect() } }

    val shareConsent = rememberLauncherForActivityResult(
        ActivityResultContracts.StartActivityForResult(),
    ) { result ->
        if (result.resultCode == Activity.RESULT_OK && result.data != null) {
            scope.launch { engine.setScreenShareEnabled(true, result.data) }
        }
    }

    fun leave() {
        scope.launch {
            runCatching { repository.leave(door.id) }
            engine.disconnect()
            onLeave()
        }
    }

    Text(doorNow.name, style = MaterialTheme.typography.titleMedium, color = GoldPale)
    Spacer(Modifier.height(2.dp))
    Text(
        MeetingWords.doorLine(doorNow) + " · $connection",
        style = MaterialTheme.typography.bodySmall, color = GoldPale,
    )
    if (doorNow.placement == "relay") {
        Text(
            MeetingWords.RELAY_TRUTH,
            style = MaterialTheme.typography.bodySmall, color = VioletPale,
        )
    }
    note?.let {
        Text(it, style = MaterialTheme.typography.bodyMedium, color = GoldBright)
        Spacer(Modifier.height(6.dp))
    }

    // A share takes the centre when one is live; the faces
    // stand in a rail under it. With no share, the stage grid
    // is the whole picture.
    val shareFace = participants.firstOrNull { it.screenTrack != null }
    val cameraFaces = participants.filter { it.cameraTrack != null }
    if (shareFace != null) {
        VideoTile(
            track = shareFace.screenTrack!!,
            engine = engine,
            label = "${shareFace.name} — sharing",
            speaking = false,
            modifier = Modifier.fillMaxWidth().height(220.dp),
        )
        Spacer(Modifier.height(8.dp))
    }
    if (cameraFaces.isEmpty() && shareFace == null) {
        Text(
            "No faces on the stage yet.",
            style = MaterialTheme.typography.bodyMedium, color = VioletPale,
        )
        Spacer(Modifier.height(8.dp))
    } else if (cameraFaces.isNotEmpty()) {
        LazyVerticalGrid(
            columns = GridCells.Fixed(2),
            modifier = Modifier.fillMaxWidth().height(if (shareFace != null) 120.dp else 320.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            items(cameraFaces, key = { it.name + it.isLocal }) { face ->
                VideoTile(
                    track = face.cameraTrack!!,
                    engine = engine,
                    label = face.name,
                    speaking = face.isSpeaking,
                    modifier = Modifier.fillMaxWidth().height(140.dp),
                )
            }
        }
        Spacer(Modifier.height(8.dp))
    }

    // The floor: everyone here, the stage marked, hands marked.
    Text("IN THE ROOM", style = MaterialTheme.typography.titleSmall, color = GoldPale)
    Spacer(Modifier.height(4.dp))
    val rosterNames = (doorNow.members + participants.map { it.name }).distinct()
    rosterNames.forEach { name ->
        val onStage = name in doorNow.stage
        val handUp = name in doorNow.hands
        Text(
            name +
                (if (onStage) " · on the stage" else "") +
                (if (handUp) " · ✋ hand up" else ""),
            style = MaterialTheme.typography.bodyMedium,
            color = if (name == chosen) GoldBright else Starlight,
            modifier = Modifier
                .fillMaxWidth()
                .clickable { if (doorNow.host == myName) chosen = name }
                .padding(vertical = 3.dp),
        )
    }

    // Host acts, for the host alone, upon the chosen person.
    if (doorNow.host == myName && chosen != null && chosen != myName) {
        val member = chosen!!
        Spacer(Modifier.height(8.dp))
        Text("HOST — $member", style = MaterialTheme.typography.titleSmall, color = GoldPale)
        Spacer(Modifier.height(4.dp))
        val acts = listOf(
            "stage" to "RAISE TO STAGE",
            "floor" to "BACK TO FLOOR",
            "voice" to "GIVE VOICE",
            "unvoice" to "TAKE VOICE",
            "mute" to "MUTE",
            "remove" to "REMOVE",
            "pass_host" to "MAKE HOST",
        )
        acts.chunked(2).forEach { rowActs ->
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                rowActs.forEach { (action, label) ->
                    MacksieSecondaryButton(onClick = {
                        scope.launch {
                            runCatching { repository.host(door.id, action, member) }.fold(
                                onSuccess = {
                                    runCatching { repository.room(door.id) }
                                        .onSuccess { doorNow = it.door }
                                },
                                onFailure = { note = it.message },
                            )
                        }
                    }) { Text(label) }
                }
            }
            Spacer(Modifier.height(4.dp))
        }
    }

    Spacer(Modifier.height(10.dp))
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        MacksieButton(onClick = {
            val up = !myHandUp
            myHandUp = up
            scope.launch {
                runCatching { repository.hand(door.id, up) }
                    .onFailure { note = it.message; myHandUp = !up }
            }
        }) { Text(if (myHandUp) "LOWER HAND" else "RAISE HAND") }
        MacksieSecondaryButton(onClick = ::leave) { Text("LEAVE") }
    }
    Spacer(Modifier.height(6.dp))
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        if (join.stage) {
            MacksieSecondaryButton(onClick = {
                scope.launch { engine.setCameraEnabled(!cameraOn) }
            }) { Text(if (cameraOn) "CAMERA OFF" else "CAMERA ON") }
            MacksieSecondaryButton(onClick = {
                scope.launch { engine.setMicrophoneEnabled(!micOn) }
            }) { Text(if (micOn) "MIC OFF" else "MIC ON") }
        } else if (join.voice) {
            MacksieSecondaryButton(onClick = {
                scope.launch { engine.setMicrophoneEnabled(!micOn) }
            }) { Text(if (micOn) "MIC OFF" else "MIC ON") }
        }
    }
    if (join.stage) {
        Spacer(Modifier.height(6.dp))
        if (sharing) {
            MacksieSecondaryButton(onClick = {
                scope.launch { engine.setScreenShareEnabled(false) }
            }) { Text("STOP SHARING") }
        } else {
            MacksieSecondaryButton(onClick = {
                val manager = context.getSystemService(Context.MEDIA_PROJECTION_SERVICE)
                    as MediaProjectionManager
                shareConsent.launch(manager.createScreenCaptureIntent())
            }) { Text("SHARE SCREEN") }
        }
    }
}

/** One face, drawn by the SDK's own renderer: the track is bound
 *  when the tile stands and unbound when it falls. A gold edge
 *  marks the one speaking. */
@Composable
private fun VideoTile(
    track: VideoTrack,
    engine: MeetingEngine,
    label: String,
    speaking: Boolean,
    modifier: Modifier = Modifier,
) {
    Surface(
        shape = RoundedCornerShape(12.dp),
        color = IndigoDeep,
        border = BorderStroke(if (speaking) 2.dp else 1.dp, if (speaking) GoldBright else VioletPale.copy(alpha = 0.3f)),
        modifier = modifier,
    ) {
        Box(modifier = Modifier.fillMaxSize()) {
            AndroidView(
                factory = { ctx ->
                    TextureViewRenderer(ctx).also { renderer ->
                        engine.eglContext()?.let { renderer.init(it, null) }
                        track.addRenderer(renderer)
                    }
                },
                onRelease = { renderer ->
                    runCatching { track.removeRenderer(renderer) }
                    runCatching { renderer.release() }
                },
                modifier = Modifier.fillMaxSize(),
            )
            Text(
                label,
                style = MaterialTheme.typography.bodySmall, color = GoldPale,
                modifier = Modifier.align(Alignment.BottomStart).padding(6.dp),
            )
        }
    }
}

// ---------------------------------------------------------------------------
// GO LIVE (slice M2, §3), inside Talk's meetings section — the
// grid is untouched. A live is a stage with the doors open: the
// crowd watches, and its voice is the Ten Marks and the thread.
// Nothing here records anything; there is no such act to take.
// ---------------------------------------------------------------------------

private sealed interface LivesNav {
    data object Doors : LivesNav
    data object Start : LivesNav
    data class Room(val id: String) : LivesNav
    data class Session(val live: LiveDoor, val join: JoinAnswer, val role: String) : LivesNav
}

@Composable
private fun LivesSection(
    repository: MeetingsRepository,
    myName: String,
) {
    var nav by remember { mutableStateOf<LivesNav>(LivesNav.Doors) }
    Spacer(Modifier.height(24.dp))
    Text("GO LIVE", style = MaterialTheme.typography.titleMedium, color = GoldPale)
    Spacer(Modifier.height(4.dp))
    Text(
        "One stage, many watchers. Watchers write in the thread and answer with marks.",
        style = MaterialTheme.typography.bodySmall, color = VioletPale,
    )
    Spacer(Modifier.height(10.dp))
    when (val here = nav) {
        LivesNav.Doors -> LivesDoors(
            repository = repository,
            onOpen = { nav = LivesNav.Room(it) },
            onStart = { nav = LivesNav.Start },
        )
        LivesNav.Start -> LiveStart(
            repository = repository,
            onStarted = { nav = LivesNav.Room(it) },
            onBack = { nav = LivesNav.Doors },
        )
        is LivesNav.Room -> LiveRoomScreen(
            repository = repository,
            liveId = here.id,
            myName = myName,
            onEnter = { live, join, role -> nav = LivesNav.Session(live, join, role) },
            onBack = { nav = LivesNav.Doors },
        )
        is LivesNav.Session -> LiveSessionScreen(
            repository = repository,
            live = here.live,
            join = here.join,
            role = here.role,
            myName = myName,
            onLeave = { nav = LivesNav.Room(here.live.id) },
        )
    }
}

@Composable
private fun LivesDoors(
    repository: MeetingsRepository,
    onOpen: (String) -> Unit,
    onStart: () -> Unit,
) {
    val scope = rememberCoroutineScope()
    var lives by remember { mutableStateOf<List<LiveDoor>?>(null) }
    var note by remember { mutableStateOf<String?>(null) }
    // Family standing, when /me speaks it: a family account
    // does not start a live, so the act is not offered. When
    // the shape is silent, the act stands and the Core's own
    // refusal sentence governs — no rule is invented here.
    var isFamily by remember { mutableStateOf<Boolean?>(null) }

    fun refresh() {
        scope.launch {
            runCatching { repository.lives() }.fold(
                onSuccess = { lives = it },
                onFailure = { note = it.message },
            )
            runCatching { repository.meIsFamily() }.onSuccess { isFamily = it }
        }
    }
    LaunchedEffect(Unit) { refresh() }

    note?.let {
        Text(it, style = MaterialTheme.typography.bodySmall, color = GoldBright)
        Spacer(Modifier.height(6.dp))
    }
    val list = lives
    when {
        list == null -> Text("The lives are being read…", color = VioletPale)
        list.isEmpty() -> Text(
            "No lives yet. Lives you are allowed to see will appear here.",
            style = MaterialTheme.typography.bodyMedium, color = VioletPale,
        )
        else -> list.forEach { live ->
            LiveDoorCard(live = live, onOpen = { onOpen(live.id) })
            Spacer(Modifier.height(8.dp))
        }
    }
    if (isFamily != true) {
        Spacer(Modifier.height(6.dp))
        MacksieButton(onClick = onStart) { Text("START A LIVE") }
    }
}

/** One live's door: its title, its host, and the door line —
 *  on air or ended, the door it keeps, who watches, of how
 *  many the relay honestly carries. */
@Composable
private fun LiveDoorCard(live: LiveDoor, onOpen: () -> Unit) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clickable { onOpen() },
    ) {
        Hairline()
        Spacer(Modifier.height(10.dp))
        Text(
            live.title,
            style = MaterialTheme.typography.titleMedium, color = GoldBright,
        )
        Text(
            LiveWords.doorLine(live),
            style = MaterialTheme.typography.bodySmall, color = GoldPale,
        )
        if (live.stage.isNotEmpty()) {
            Text(
                "On the stage: ${live.stage.joinToString(", ")}",
                style = MaterialTheme.typography.bodySmall, color = VioletPale,
            )
        }
        Spacer(Modifier.height(2.dp))
    }
}

@Composable
private fun LiveStart(
    repository: MeetingsRepository,
    onStarted: (String) -> Unit,
    onBack: () -> Unit,
) {
    val scope = rememberCoroutineScope()
    var title by remember { mutableStateOf("") }
    var door by remember { mutableStateOf("public") }
    var members by remember { mutableStateOf("") }
    var note by remember { mutableStateOf<String?>(null) }

    Text("START A LIVE", style = MaterialTheme.typography.titleMedium, color = GoldPale)
    Spacer(Modifier.height(4.dp))
    Text(
        "A live runs on the kingdom's relay. One stage speaks. Everyone else watches.",
        style = MaterialTheme.typography.bodySmall, color = VioletPale,
    )
    Spacer(Modifier.height(8.dp))
    MacksieTextField(
        value = title,
        onValueChange = { title = it.take(80) },
        label = "The live's title",
        singleLine = true,
        modifier = Modifier.fillMaxWidth(),
    )
    Spacer(Modifier.height(10.dp))
    Text("Who may watch?", color = VioletPale)
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        listOf("public", "members", "invited").forEach { kind ->
            if (door == kind) {
                MacksieButton(onClick = { door = kind }) { Text("[${LiveWords.doorWords(kind)}]") }
            } else {
                MacksieSecondaryButton(onClick = { door = kind }) { Text(LiveWords.doorWords(kind)) }
            }
        }
    }
    if (door == "invited") {
        Spacer(Modifier.height(8.dp))
        MacksieTextField(singleLine = false,
            value = members,
            onValueChange = { members = it },
            label = "Members, by name — parted by commas",
            modifier = Modifier.fillMaxWidth(),
        )
    }
    Spacer(Modifier.height(6.dp))
    Text(
        MeetingWords.RELAY_TRUTH,
        style = MaterialTheme.typography.bodySmall, color = VioletPale,
    )
    note?.let {
        Spacer(Modifier.height(8.dp))
        Text(it, style = MaterialTheme.typography.bodyMedium, color = GoldBright)
    }
    Spacer(Modifier.height(12.dp))
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        MacksieButton(
            enabled = title.isNotBlank() &&
                (door != "invited" || members.isNotBlank()),
            onClick = {
                scope.launch {
                    runCatching {
                        repository.createLive(
                            title = title.trim(),
                            door = door,
                            members = members.split(",").map { it.trim() }
                                .filter { it.isNotBlank() },
                        )
                    }.fold(
                        onSuccess = { onStarted(it.id) },
                        onFailure = { note = it.message },
                    )
                }
            },
        ) { Text("GO LIVE") }
        MacksieSecondaryButton(onClick = onBack) { Text("BACK") }
    }
}

@Composable
private fun LiveRoomScreen(
    repository: MeetingsRepository,
    liveId: String,
    myName: String,
    onEnter: (LiveDoor, JoinAnswer, String) -> Unit,
    onBack: () -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var liveRoom by remember { mutableStateOf<LiveRoom?>(null) }
    var note by remember { mutableStateOf<String?>(null) }
    var draft by remember { mutableStateOf("") }
    var myMark by remember { mutableStateOf<String?>(null) }
    var counts by remember { mutableStateOf<Map<String, Int>>(emptyMap()) }
    var pendingStageDoor by remember { mutableStateOf<LiveDoor?>(null) }
    var stageRetry by remember { mutableStateOf<LiveDoor?>(null) }

    val stagePermissions = rememberLauncherForActivityResult(
        ActivityResultContracts.RequestMultiplePermissions(),
    ) {
        // The grant has landed (or not): hand the door back to
        // the enter road below, which asks again only if the
        // leave is still missing.
        stageRetry = pendingStageDoor
        pendingStageDoor = null
    }

    fun refresh() {
        scope.launch {
            runCatching { repository.live(liveId) }.fold(
                onSuccess = {
                    liveRoom = it
                    counts = it.door.marks
                },
                onFailure = { note = it.message },
            )
        }
    }
    LaunchedEffect(liveId) {
        refresh()
        while (true) {
            delay(5_000)
            runCatching { repository.live(liveId) }.onSuccess {
                liveRoom = it
                counts = it.door.marks
            }
        }
    }

    fun enter(role: String, door: LiveDoor, retried: Boolean = false) {
        if (role == "stage") {
            // The stage publishes: ask leave for microphone and
            // camera first, as the meeting door does. A watcher
            // publishes nothing and is asked for nothing.
            val wanted = listOf(Manifest.permission.RECORD_AUDIO, Manifest.permission.CAMERA)
            val missing = wanted.filter {
                ContextCompat.checkSelfPermission(context, it) != PackageManager.PERMISSION_GRANTED
            }
            if (missing.isNotEmpty()) {
                if (retried) {
                    note = "The stage needs your permission to use the microphone " +
                        "and camera. Without it, you can still watch."
                } else {
                    pendingStageDoor = door
                    stagePermissions.launch(missing.toTypedArray())
                }
                return
            }
        }
        scope.launch {
            runCatching { repository.joinLive(liveId, role) }.fold(
                onSuccess = { join -> onEnter(door, join, role) },
                onFailure = { note = it.message },
            )
        }
    }

    LaunchedEffect(stageRetry) {
        stageRetry?.let { door ->
            stageRetry = null
            enter("stage", door, retried = true)
        }
    }

    val current = liveRoom
    Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
        Text(
            current?.door?.title ?: "A LIVE",
            style = MaterialTheme.typography.titleMedium, color = GoldPale,
        )
        MacksieSecondaryButton(onClick = onBack) { Text("BACK") }
    }
    if (current == null) {
        Spacer(Modifier.height(8.dp))
        Text(note ?: "The live is being read…", color = VioletPale)
        return
    }
    val door = current.door
    Spacer(Modifier.height(4.dp))
    Text(
        LiveWords.doorLine(door),
        style = MaterialTheme.typography.bodySmall, color = GoldPale,
    )
    Text(
        MeetingWords.RELAY_TRUTH,
        style = MaterialTheme.typography.bodySmall, color = VioletPale,
    )
    if (door.stage.isNotEmpty()) {
        Text(
            "On the stage: ${door.stage.joinToString(", ")}",
            style = MaterialTheme.typography.bodySmall, color = VioletPale,
        )
    }
    note?.let {
        Spacer(Modifier.height(6.dp))
        Text(it, style = MaterialTheme.typography.bodyMedium, color = GoldBright)
    }

    // The host's door acts: end the live, and bring a stage
    // member down. (Raising a watcher needs them present in
    // the session — that act stands in the session screen.)
    if (door.host == myName && door.onAir) {
        Spacer(Modifier.height(8.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            door.stage.filter { it != myName }.forEach { member ->
                MacksieSecondaryButton(onClick = {
                    scope.launch {
                        runCatching { repository.hostLive(liveId, "drop", member) }.fold(
                            onSuccess = { refresh() },
                            onFailure = { note = it.message },
                        )
                    }
                }) { Text("DROP $member") }
            }
            MacksieSecondaryButton(onClick = {
                scope.launch {
                    runCatching { repository.hostLive(liveId, "end") }.fold(
                        onSuccess = { refresh() },
                        onFailure = { note = it.message },
                    )
                }
            }) { Text("END THE LIVE") }
        }
    }

    // The thread: the live's written memory, as a meeting's is.
    Spacer(Modifier.height(10.dp))
    LazyColumn(
        modifier = Modifier.fillMaxWidth().height(200.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        if (current.posts.isEmpty()) {
            item {
                Text(
                    "Nothing written yet. Everything written here stays with this live.",
                    color = VioletPale, style = MaterialTheme.typography.bodyMedium,
                )
            }
        }
        items(current.posts) { post ->
            if (post.system) {
                Text(
                    post.body,
                    style = MaterialTheme.typography.bodySmall,
                    color = VioletPale,
                    modifier = Modifier.fillMaxWidth().padding(vertical = 2.dp),
                )
            } else {
                Text(
                    "${post.author}: ${post.body}",
                    style = MaterialTheme.typography.bodyMedium, color = Starlight,
                )
            }
        }
    }
    if (door.onAir) {
        Spacer(Modifier.height(8.dp))
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            MacksieTextField(
                value = draft,
                onValueChange = { draft = it },
                label = "Word",
                singleLine = true,
                modifier = Modifier.weight(1f),
            )
            MacksieButton(onClick = {
                val body = draft
                if (body.isNotBlank()) {
                    draft = ""
                    scope.launch {
                        runCatching { repository.postLive(liveId, body) }.fold(
                            onSuccess = { refresh() },
                            onFailure = { note = it.message },
                        )
                    }
                }
            }) { Text("Send") }
        }
    }

    // The Ten Marks: one mark stands for me; tapping another
    // moves it; the counts are the Core's answer, shown as
    // they come back.
    Spacer(Modifier.height(12.dp))
    Text("THE TEN MARKS", style = MaterialTheme.typography.titleSmall, color = GoldPale)
    Spacer(Modifier.height(4.dp))
    Text(
        "Choose one mark to show what you think. You can change it at any time. " +
            "The number beside a mark is how many people chose it.",
        style = MaterialTheme.typography.bodySmall, color = VioletPale,
    )
    Spacer(Modifier.height(4.dp))
    LivesWire.MARKS.chunked(2).forEach { rowMarks ->
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            rowMarks.forEach { mark ->
                val label = mark.uppercase() +
                    (counts[mark]?.let { " · $it" } ?: "")
                if (myMark == mark) {
                    MacksieButton(onClick = {
                        scope.launch {
                            runCatching { repository.markLive(liveId, mark) }.fold(
                                onSuccess = { answer ->
                                    myMark = answer.placed
                                    counts = answer.counts
                                },
                                onFailure = { note = it.message },
                            )
                        }
                    }) { Text("[$label]") }
                } else {
                    MacksieSecondaryButton(onClick = {
                        scope.launch {
                            runCatching { repository.markLive(liveId, mark) }.fold(
                                onSuccess = { answer ->
                                    myMark = answer.placed
                                    counts = answer.counts
                                },
                                onFailure = { note = it.message },
                            )
                        }
                    }) { Text(label) }
                }
            }
        }
        Spacer(Modifier.height(4.dp))
    }

    Spacer(Modifier.height(10.dp))
    if (door.onAir) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            MacksieButton(onClick = { enter("watch", door) }) { Text("WATCH") }
            if (myName in door.stage) {
                MacksieButton(onClick = { enter("stage", door) }) { Text("JOIN THE STAGE") }
            }
        }
    } else {
        Text(
            "This live has ended. You can still read its thread.",
            style = MaterialTheme.typography.bodyMedium, color = VioletPale,
        )
    }
}

/** Inside a live: the stage screen, for the stage and for
 *  watchers alike — the same MeetingEngine carries both, and
 *  the join answer's grant is the whole difference. A watcher
 *  is offered NO publish controls at all: there is nothing on
 *  this screen that can open their microphone or camera. The
 *  host's acts stand here too: pull a present watcher up,
 *  drop a stage member, end the live. */
@Composable
private fun LiveSessionScreen(
    repository: MeetingsRepository,
    live: LiveDoor,
    join: JoinAnswer,
    role: String,
    myName: String,
    onLeave: () -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val engine = remember { MeetingEngine(context.applicationContext) }
    val participants by engine.participants.collectAsState()
    val connection by engine.connection.collectAsState()
    val cameraOn by engine.cameraOn.collectAsState()
    val micOn by engine.micOn.collectAsState()
    var note by remember { mutableStateOf<String?>(null) }
    var doorNow by remember { mutableStateOf(live) }

    LaunchedEffect(Unit) {
        runCatching { engine.connect(join) }.onFailure { note = it.message }
        while (true) {
            delay(5_000)
            runCatching { repository.live(live.id) }.onSuccess { fresh ->
                doorNow = fresh.door
                if (!fresh.door.onAir && note == null) {
                    note = "This live has ended."
                }
            }
        }
    }
    DisposableEffect(Unit) { onDispose { engine.disconnect() } }

    fun hostAct(action: String, member: String?) {
        scope.launch {
            runCatching { repository.hostLive(live.id, action, member) }.fold(
                onSuccess = {
                    runCatching { repository.live(live.id) }
                        .onSuccess { doorNow = it.door }
                },
                onFailure = { note = it.message },
            )
        }
    }

    Text(
        doorNow.title + if (doorNow.onAir) "" else " · ENDED",
        style = MaterialTheme.typography.titleMedium, color = GoldPale,
    )
    Spacer(Modifier.height(2.dp))
    Text(
        LiveWords.doorLine(doorNow) + " · $connection",
        style = MaterialTheme.typography.bodySmall, color = GoldPale,
    )
    Text(
        MeetingWords.RELAY_TRUTH,
        style = MaterialTheme.typography.bodySmall, color = VioletPale,
    )
    note?.let {
        Text(it, style = MaterialTheme.typography.bodyMedium, color = GoldBright)
        Spacer(Modifier.height(6.dp))
    }

    val shareFace = participants.firstOrNull { it.screenTrack != null }
    val cameraFaces = participants.filter { it.cameraTrack != null }
    if (shareFace != null) {
        VideoTile(
            track = shareFace.screenTrack!!,
            engine = engine,
            label = "${shareFace.name} — sharing",
            speaking = false,
            modifier = Modifier.fillMaxWidth().height(220.dp),
        )
        Spacer(Modifier.height(8.dp))
    }
    if (cameraFaces.isEmpty() && shareFace == null) {
        Text(
            "No faces on the stage yet.",
            style = MaterialTheme.typography.bodyMedium, color = VioletPale,
        )
        Spacer(Modifier.height(8.dp))
    } else if (cameraFaces.isNotEmpty()) {
        LazyVerticalGrid(
            columns = GridCells.Fixed(2),
            modifier = Modifier.fillMaxWidth().height(if (shareFace != null) 120.dp else 320.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            items(cameraFaces, key = { it.name + it.isLocal }) { face ->
                VideoTile(
                    track = face.cameraTrack!!,
                    engine = engine,
                    label = face.name,
                    speaking = face.isSpeaking,
                    modifier = Modifier.fillMaxWidth().height(140.dp),
                )
            }
        }
        Spacer(Modifier.height(8.dp))
    }

    if (role == "watch") {
        Text(
            "You are watching. Watchers have no microphone and no camera here. " +
                "To speak, write in the thread or choose a mark.",
            style = MaterialTheme.typography.bodySmall, color = VioletPale,
        )
        Spacer(Modifier.height(8.dp))
    }

    // Who is here, from the session itself — the host works
    // this list: a present watcher can be pulled up; a stage
    // member can be dropped. Presence is the session's truth,
    // never a guess from the door.
    val isHost = doorNow.host == myName
    Text("IN THE SESSION", style = MaterialTheme.typography.titleSmall, color = GoldPale)
    if (isHost) {
        Text(
            "As host, you can pull a watcher onto the stage, or drop a speaker back to watching.",
            style = MaterialTheme.typography.bodySmall, color = VioletPale,
        )
    }
    Spacer(Modifier.height(4.dp))
    participants.forEach { face ->
        Row(
            modifier = Modifier.fillMaxWidth().padding(vertical = 3.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Text(
                face.name + (if (face.name in doorNow.stage) " · on the stage" else " · watching"),
                style = MaterialTheme.typography.bodyMedium, color = Starlight,
            )
            if (isHost && !face.isLocal && doorNow.onAir) {
                if (face.name in doorNow.stage) {
                    MacksieSecondaryButton(onClick = { hostAct("drop", face.name) }) {
                        Text("DROP")
                    }
                } else {
                    MacksieSecondaryButton(onClick = { hostAct("pull_up", face.name) }) {
                        Text("PULL UP")
                    }
                }
            }
        }
    }

    Spacer(Modifier.height(10.dp))
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        if (role == "stage") {
            MacksieSecondaryButton(onClick = {
                scope.launch { engine.setCameraEnabled(!cameraOn) }
            }) { Text(if (cameraOn) "CAMERA OFF" else "CAMERA ON") }
            MacksieSecondaryButton(onClick = {
                scope.launch { engine.setMicrophoneEnabled(!micOn) }
            }) { Text(if (micOn) "MIC OFF" else "MIC ON") }
        }
        MacksieSecondaryButton(onClick = {
            engine.disconnect()
            onLeave()
        }) { Text("LEAVE") }
        if (isHost && doorNow.onAir) {
            MacksieSecondaryButton(onClick = { hostAct("end", null) }) { Text("END THE LIVE") }
        }
    }
}

/**
 * A HOUSE'S ROOM, entered from the house's door (slice W3,
 * §4.5): the house's one standing meeting room, stood up by
 * the houses road and entered here through the meetings
 * faces themselves — the room's thread first, then the
 * meeting. Nothing about the room is re-made for the house;
 * it is a meeting room like every other, with the house's
 * name over its door.
 */
@Composable
fun HouseRoomFace(
    repository: MeetingsRepository,
    roomId: String,
    myName: String,
    onBack: () -> Unit,
) {
    var live by remember { mutableStateOf<Pair<MeetingDoor, JoinAnswer>?>(null) }
    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(horizontal = 24.dp, vertical = 16.dp),
    ) {
        val here = live
        if (here != null) {
            MeetingLiveScreen(
                repository = repository,
                door = here.first,
                join = here.second,
                myName = myName,
                onLeave = { live = null },
            )
        } else {
            Row(modifier = Modifier.fillMaxWidth()) {
                MacksieTextButton(onClick = onBack) { Text("‹ THE HOUSE", color = VioletPale) }
            }
            MeetingRoomScreen(
                repository = repository,
                roomId = roomId,
                myName = myName,
                onEnter = { door, join -> live = door to join },
                onBack = onBack,
            )
        }
    }
}
