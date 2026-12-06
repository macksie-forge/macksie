package com.macksie.app.ui.meet
import com.macksie.app.ui.theme.MacksieTextField
import com.macksie.app.ui.theme.MacksieButton
import com.macksie.app.ui.theme.MacksieSecondaryButton

import android.Manifest
import android.content.pm.PackageManager
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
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
import androidx.core.content.ContextCompat
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import com.macksie.app.MacksieApp
import com.macksie.app.calls.CallUiState
import com.macksie.app.calls.CallViewModel
import com.macksie.app.meet.MeetLadder
import com.macksie.app.meet.MeetRepository
import com.macksie.app.meet.MeetThreadFull
import com.macksie.app.player.PlayerHost
import com.macksie.app.talk.VoiceRecorder
import com.macksie.app.ui.butterfly.VoiceNoteBubble
import com.macksie.app.ui.theme.GoldBright
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.Starlight
import com.macksie.app.ui.theme.VioletPale
import java.io.File
import java.util.UUID
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/**
 * One Meet thread: words and voice beside each other, and the
 * ladder shown as marks — counts each way, the clear face, the
 * two video yeses, the finished calls, the names. Every rung's
 * button appears only when the rung stands (§4). Calls are never
 * recorded; there is no record control here, nothing to refuse.
 */
@Composable
fun MeetThreadScreen(
    threadId: String,
    meetRepository: MeetRepository,
    isMember: Boolean,
    playerHost: PlayerHost,
    onBack: () -> Unit,
) {
    val context = LocalContext.current
    val app = context.applicationContext as MacksieApp
    val scope = rememberCoroutineScope()
    var full by remember { mutableStateOf<MeetThreadFull?>(null) }
    var note by remember { mutableStateOf<String?>(null) }
    var draft by remember { mutableStateOf("") }
    var confirmingEnd by remember { mutableStateOf(false) }
    var confirmingReveal by remember { mutableStateOf(false) }

    fun refresh() {
        scope.launch {
            runCatching { meetRepository.thread(threadId) }.fold(
                onSuccess = { full = it },
                onFailure = { note = it.message },
            )
        }
    }
    LaunchedEffect(threadId) { refresh() }

    // Voice: the same recorder Talk uses, capped the same way.
    val recorder = remember { VoiceRecorder() }
    var recording by remember { mutableStateOf(false) }
    var recordFile by remember { mutableStateOf<File?>(null) }
    var recordSeconds by remember { mutableStateOf(0) }
    var capNote by remember { mutableStateOf<String?>(null) }
    var earClosed by remember { mutableStateOf(false) }

    fun beginRecording() {
        val file = File(File(context.filesDir, "meet-media"), "voice-${System.currentTimeMillis()}.${VoiceRecorder.EXTENSION}")
        runCatching { recorder.start(file) }.onSuccess {
            recordFile = file
            recording = true
            earClosed = false
            capNote = null
        }
    }
    val micPermission = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
        if (granted) beginRecording() else earClosed = true
    }
    fun stopAndSend() {
        val file = recordFile ?: return
        recording = false
        recordFile = null
        if (recorder.stop()) {
            scope.launch {
                runCatching { meetRepository.sendVoice(threadId, file, VoiceRecorder.MIME) }.fold(
                    onSuccess = { refresh() },
                    onFailure = { note = it.message },
                )
            }
        } else {
            file.delete()
        }
    }
    LaunchedEffect(recording) {
        if (recording) {
            recordSeconds = 0
            while (true) {
                delay(1_000)
                recordSeconds += 1
                if (recordSeconds >= VoiceRecorder.MAX_SECONDS) {
                    capNote = "That is the longest note the room carries (${VoiceRecorder.MAX_SECONDS} seconds). It sends as it stands."
                    stopAndSend()
                    break
                }
            }
        }
    }
    DisposableEffect(Unit) { onDispose { recorder.release() } }

    // The call road (member ↔ member): the house CallViewModel,
    // addressed by the partner's member name when Meet shows it.
    val callVm: CallViewModel = viewModel(
        factory = viewModelFactory {
            initializer { CallViewModel(app, app.callsRepository) }
        },
    )
    val callState by callVm.state.collectAsState()
    var pendingCallId by remember { mutableStateOf<String?>(null) }
    var connectedAtMs by remember { mutableStateOf<Long?>(null) }
    LaunchedEffect(callState) {
        val state = callState
        if (state is CallUiState.InCall && state.connection == "connected" && connectedAtMs == null) {
            connectedAtMs = System.currentTimeMillis()
        }
        if ((state is CallUiState.Idle || state is CallUiState.Note) && pendingCallId != null) {
            val started = connectedAtMs
            val callId = pendingCallId
            pendingCallId = null
            connectedAtMs = null
            if (started != null && callId != null &&
                System.currentTimeMillis() - started >= 60_000
            ) {
                runCatching { meetRepository.callDone(threadId, callId) }
                refresh()
            }
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(horizontal = 24.dp, vertical = 16.dp),
    ) {
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            Text("A THREAD", style = MaterialTheme.typography.titleLarge, color = GoldPale)
            MacksieSecondaryButton(onClick = onBack) { Text("BACK") }
        }
        val current = full
        if (current == null) {
            Spacer(Modifier.height(12.dp))
            Text(note ?: "The thread is being read…", color = VioletPale)
            return
        }
        val view = current.view
        val bothMembers = isMember && view.partner.member
        val ladder = MeetLadder.read(view, bothMembers)
        Spacer(Modifier.height(10.dp))
        Row(verticalAlignment = Alignment.CenterVertically) {
            MeetPhoto(
                photoUrl = view.partner.photoUrl,
                blurred = !view.photoClear,
                meetRepository = meetRepository,
                sizeDp = 72,
            )
            Spacer(Modifier.height(0.dp))
            Column(modifier = Modifier.padding(start = 12.dp)) {
                Text(
                    (ladder.partnerName ?: view.partner.name) + " " + view.partner.symbols.joinToString(" "),
                    style = MaterialTheme.typography.titleMedium, color = GoldBright,
                )
                Text(
                    "Words: you ${view.countsMine} · them ${view.countsTheirs} of ${view.unblurAt} each way",
                    style = MaterialTheme.typography.bodySmall, color = VioletPale,
                )
                Text(
                    if (view.photoClear) "The face is clear." else "The face clears at ${view.unblurAt} each way — you need ${ladder.toClearMine} more, they need ${ladder.toClearTheirs} more.",
                    style = MaterialTheme.typography.bodySmall, color = VioletPale,
                )
                if (view.videoCalls > 0 || ladder.rung4Open) {
                    Text(
                        "Video calls finished: ${view.videoCalls} of ${MeetLadder.CALLS_FOR_NAMES} for names.",
                        style = MaterialTheme.typography.bodySmall, color = VioletPale,
                    )
                }
            }
        }
        note?.let {
            Spacer(Modifier.height(6.dp))
            Text(it, style = MaterialTheme.typography.bodySmall, color = GoldBright)
        }
        Spacer(Modifier.height(10.dp))
        LazyColumn(
            modifier = Modifier.fillMaxWidth().weight(1f),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            items(current.messages, key = { it.id }) { message ->
                if (message.kind == "voice" && message.media != null) {
                    var localPath by remember(message.id) { mutableStateOf<String?>(null) }
                    VoiceNoteBubble(
                        fromLabel = if (message.mine) "You" else (ladder.partnerName ?: view.partner.name),
                        sizeBytes = null,
                        localPath = localPath,
                        playerHost = playerHost,
                        onNeedMedia = {
                            scope.launch {
                                runCatching { meetRepository.mediaFile(message.media) }
                                    .onSuccess { localPath = it.absolutePath }
                            }
                        },
                    )
                } else {
                    Text(
                        (if (message.mine) "You: " else "") + (message.text ?: ""),
                        style = MaterialTheme.typography.bodyMedium,
                        color = if (message.mine) Starlight else GoldPale,
                    )
                }
            }
        }
        if (view.sealed) {
            Text("This thread is sealed. No more writing, ever.", color = VioletPale)
        } else {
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
                    val text = draft.trim()
                    if (text.isNotEmpty()) {
                        draft = ""
                        scope.launch {
                            runCatching { meetRepository.send(threadId, text) }.fold(
                                onSuccess = { refresh() },
                                onFailure = { note = it.message },
                            )
                        }
                    }
                }) { Text("Send") }
            }
            Spacer(Modifier.height(6.dp))
            if (earClosed) {
                Text(
                    "The ear is closed. Without leave to use the microphone, a voice note cannot be spoken.",
                    style = MaterialTheme.typography.bodySmall, color = VioletPale,
                )
            }
            capNote?.let { Text(it, style = MaterialTheme.typography.bodySmall, color = GoldBright) }
            if (recording) {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                    Text("Speaking… ${recordSeconds}s", color = GoldPale)
                    MacksieButton(onClick = ::stopAndSend) { Text("Stop & send") }
                    MacksieSecondaryButton(onClick = {
                        recording = false
                        recorder.stop()
                        recordFile?.delete()
                        recordFile = null
                    }) { Text("Discard") }
                }
            } else {
                MacksieSecondaryButton(onClick = {
                    val granted = ContextCompat.checkSelfPermission(
                        context, Manifest.permission.RECORD_AUDIO,
                    ) == PackageManager.PERMISSION_GRANTED
                    if (granted) beginRecording() else micPermission.launch(Manifest.permission.RECORD_AUDIO)
                }) { Text("Voice") }
            }
        }
        // Rung 3: video by two yeses.
        if (ladder.showVideoButtons) {
            Spacer(Modifier.height(10.dp))
            Text("VIDEO", style = MaterialTheme.typography.titleMedium, color = GoldPale)
            view.videoNote?.let {
                Text(it, style = MaterialTheme.typography.bodySmall, color = VioletPale)
            }
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                if (view.videoMine) {
                    MacksieSecondaryButton(onClick = {
                        scope.launch {
                            runCatching { meetRepository.video(threadId, false) }.fold(
                                onSuccess = { refresh() },
                                onFailure = { note = it.message },
                            )
                        }
                    }) { Text("MY YES: YES — TAKE IT BACK") }
                } else {
                    MacksieButton(onClick = {
                        scope.launch {
                            runCatching { meetRepository.video(threadId, true) }.fold(
                                onSuccess = { refresh() },
                                onFailure = { note = it.message },
                            )
                        }
                    }) { Text("VIDEO: YES") }
                }
                Text(
                    if (view.videoTheirs) "Their yes: YES" else "Their yes: not yet",
                    style = MaterialTheme.typography.bodySmall, color = VioletPale,
                    modifier = Modifier.align(Alignment.CenterVertically),
                )
            }
            if (ladder.showCallButton) {
                Spacer(Modifier.height(6.dp))
                when (val state = callState) {
                    is CallUiState.Ringing -> {
                        Text(
                            if (state.outgoing) "Calling…" else "They are calling…",
                            color = GoldPale,
                        )
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            if (!state.outgoing) {
                                MacksieButton(onClick = { callVm.accept() }) { Text("ANSWER") }
                                MacksieSecondaryButton(onClick = { callVm.decline() }) { Text("NO") }
                            }
                            MacksieSecondaryButton(onClick = { callVm.hangup() }) { Text("END") }
                        }
                    }
                    is CallUiState.InCall -> {
                        Text("On a call (${state.connection}). Calls are never recorded.", color = GoldPale)
                        MacksieSecondaryButton(onClick = { callVm.hangup() }) { Text("END THE CALL") }
                    }
                    else -> MacksieButton(onClick = {
                        val name = ladder.partnerName
                        if (name == null) {
                            note = "Calls ride the member road, and Meet keeps your partner's name masked until the names rung. Your video yeses are kept."
                        } else {
                            pendingCallId = UUID.randomUUID().toString()
                            connectedAtMs = null
                            callVm.startCall(name, "video")
                        }
                    }) { Text("CALL") }
                }
            }
        }
        // Rung 4: names, each shown only by its owner's press.
        if (ladder.showRevealButton) {
            Spacer(Modifier.height(10.dp))
            if (confirmingReveal) {
                Text("Show your name? A shown name cannot be unshown to this person.", color = VioletPale)
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    MacksieButton(onClick = {
                        confirmingReveal = false
                        scope.launch {
                            runCatching { meetRepository.reveal(threadId) }.fold(
                                onSuccess = { refresh() },
                                onFailure = { note = it.message },
                            )
                        }
                    }) { Text("YES — SHOW MY NAME") }
                    MacksieSecondaryButton(onClick = { confirmingReveal = false }) { Text("NO") }
                }
            } else {
                MacksieButton(onClick = { confirmingReveal = true }) { Text("SHOW MY NAME") }
            }
        }
        if (view.namesMine) {
            Text("Your name is shown to them.", style = MaterialTheme.typography.bodySmall, color = VioletPale)
        }
        Spacer(Modifier.height(12.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            if (confirmingEnd) {
                MacksieButton(onClick = {
                    confirmingEnd = false
                    scope.launch {
                        runCatching { meetRepository.endThread(threadId) }.fold(
                            onSuccess = { onBack() },
                            onFailure = { note = it.message },
                        )
                    }
                }) { Text("YES — END THE THREAD") }
                MacksieSecondaryButton(onClick = { confirmingEnd = false }) { Text("NO") }
            } else if (!view.sealed) {
                MacksieSecondaryButton(onClick = { confirmingEnd = true }) { Text("END THREAD") }
            }
            MacksieSecondaryButton(onClick = {
                scope.launch {
                    runCatching { meetRepository.reportThread(threadId, "other") }.fold(
                        onSuccess = { note = "Laid before the Table." },
                        onFailure = { note = it.message },
                    )
                }
            }) { Text("REPORT") }
        }
        Spacer(Modifier.height(12.dp))
    }
}
