package com.macksie.app.ui.troll
import com.macksie.app.ui.theme.MacksieButton
import com.macksie.app.ui.theme.MacksieTextButton

import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.Checkbox
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import com.macksie.app.porch.EntranceRepository
import com.macksie.app.porch.PublicBoard
import com.macksie.app.porch.PublicPost
import com.macksie.app.troll.BoardProposal
import com.macksie.app.troll.ClaimHand
import com.macksie.app.troll.MyPost
import com.macksie.app.troll.RevealedClaim
import com.macksie.app.troll.TrollBoards
import com.macksie.app.troll.TrollFailure
import com.macksie.app.troll.TrollKey
import com.macksie.app.troll.TrollLetter
import com.macksie.app.troll.TrollLetterFull
import com.macksie.app.troll.TrollMailbox
import com.macksie.app.troll.TrollMe
import com.macksie.app.troll.TrollRepository
import com.macksie.app.ui.openworld.PostRow
import com.macksie.app.ui.theme.GoldBright
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.TabletPanel
import com.macksie.app.ui.theme.VioletPale
import kotlinx.coroutines.launch
import java.io.InputStream

/**
 * The Bridge, native (APP-OPEN-WORLD.md Slice 2): the troll road
 * walked inside the app. Keyless, it is the gate — claim a mask,
 * enter, recover — standing over the public board. With the key
 * held, it is the mask's porch: the face (standing as sockets, the
 * rope and the store as pips, the lesser-key row), the composer,
 * the mask's own posts in all their states, board petitions, and
 * the care of the key itself.
 *
 * The settlement's limits are the composer's too — text ≤ 500,
 * audio ≤ 3 MiB, video ≤ 9 MiB, the 33 MiB store, three posts a
 * day — checked here so a refusal is met before the road, and
 * enforced again by the entrance, whose word governs.
 */

private const val TEXT_MAX = 500
private const val AUDIO_MAX = 3 * 1024 * 1024
private const val VIDEO_MAX = 9 * 1024 * 1024

/** The mime kinds the bridge takes, and the kind each declares. */
private val TAKEN_MIMES = mapOf(
    "audio/mpeg" to "audio", "audio/mp3" to "audio", "audio/x-mp3" to "audio",
    "audio/mp4" to "audio", "audio/x-m4a" to "audio",
    "audio/ogg" to "audio", "audio/wav" to "audio", "audio/x-wav" to "audio",
    "video/mp4" to "video", "video/webm" to "video",
)

/** The declared type sent up the road for a picked kind. */
private fun declaredMime(mime: String): String = when (mime) {
    "audio/mp3", "audio/x-mp3" -> "audio/mpeg"
    "audio/x-m4a" -> "audio/mp4"
    "audio/x-wav" -> "audio/wav"
    else -> mime
}

@Composable
fun TrollBridgeRoom(
    entranceRepository: EntranceRepository,
    trollRepository: TrollRepository,
) {
    val key by trollRepository.key.collectAsState()
    val held = key
    if (held == null) {
        GateAndWall(entranceRepository, trollRepository)
    } else {
        MaskPorch(entranceRepository, trollRepository, held)
    }
}

/* ------------------------------- the gate ------------------------------- */

private enum class GateMode { CLAIM, ENTER, RECOVER }

@Composable
private fun GateAndWall(
    entranceRepository: EntranceRepository,
    trollRepository: TrollRepository,
) {
    var mode by remember { mutableStateOf(GateMode.ENTER) }
    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState()),
    ) {
        TabletPanel(modifier = Modifier.fillMaxWidth()) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                MacksieTextButton(onClick = { mode = GateMode.CLAIM }) {
                    Text("⚿ CLAIM", color = if (mode == GateMode.CLAIM) GoldBright else VioletPale)
                }
                MacksieTextButton(onClick = { mode = GateMode.ENTER }) {
                    Text("⚿ ENTER", color = if (mode == GateMode.ENTER) GoldBright else VioletPale)
                }
                MacksieTextButton(onClick = { mode = GateMode.RECOVER }) {
                    Text("↺ RECOVER", color = if (mode == GateMode.RECOVER) GoldBright else VioletPale)
                }
            }
            Spacer(Modifier.height(8.dp))
            when (mode) {
                GateMode.CLAIM -> ClaimForm(trollRepository) { mode = GateMode.ENTER }
                GateMode.ENTER -> EnterForm(trollRepository)
                GateMode.RECOVER -> RecoverForm(trollRepository)
            }
        }
        Spacer(Modifier.height(20.dp))
        Text(
            "THE BOARD",
            style = MaterialTheme.typography.titleMedium,
            color = GoldPale,
        )
        Spacer(Modifier.height(8.dp))
        WallColumn(entranceRepository)
    }
}

@Composable
private fun ClaimForm(repository: TrollRepository, onClaimed: () -> Unit) {
    val scope = rememberCoroutineScope()
    var name by remember { mutableStateOf("") }
    var email by remember { mutableStateOf("") }
    var password by remember { mutableStateOf("") }
    var consent by remember { mutableStateOf(false) }
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    var done by remember { mutableStateOf<String?>(null) }

    val finished = done
    if (finished != null) {
        Text(finished, style = MaterialTheme.typography.bodyMedium, color = GoldBright)
        Spacer(Modifier.height(4.dp))
        Text(
            "The word rides in a letter to your address. Speak it, then enter.",
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        Spacer(Modifier.height(12.dp))
        MacksieButton(onClick = onClaimed) { Text("⚿ ENTER") }
        return
    }
    OutlinedTextField(
        value = name, onValueChange = { name = it },
        label = { Text("Mask — a troll name") },
        singleLine = true, modifier = Modifier.fillMaxWidth(),
    )
    Spacer(Modifier.height(8.dp))
    OutlinedTextField(
        value = email, onValueChange = { email = it },
        label = { Text("Email") },
        singleLine = true, modifier = Modifier.fillMaxWidth(),
    )
    Spacer(Modifier.height(8.dp))
    OutlinedTextField(
        value = password, onValueChange = { password = it },
        label = { Text("Password — at least 10 characters") },
        singleLine = true,
        visualTransformation = PasswordVisualTransformation(),
        modifier = Modifier.fillMaxWidth(),
    )
    Spacer(Modifier.height(8.dp))
    Row(modifier = Modifier.fillMaxWidth()) {
        Checkbox(checked = consent, onCheckedChange = { consent = it })
        Spacer(Modifier.size(4.dp))
        Text(
            "✉ → ᚦ — write to me at this address so I can claim my name. " +
                "Your address is kept for this gate only. It is never sold or shared.",
            style = MaterialTheme.typography.bodySmall,
            color = VioletPale,
        )
    }
    error?.let {
        Spacer(Modifier.height(8.dp))
        Text(it, style = MaterialTheme.typography.bodyMedium, color = GoldBright)
    }
    Spacer(Modifier.height(12.dp))
    MacksieButton(
        enabled = !busy && consent && name.isNotBlank() && email.isNotBlank() && password.length >= 10,
        onClick = {
            busy = true; error = null
            scope.launch {
                runCatching { repository.signup(email.trim(), name.trim(), password) }
                    .fold(
                        onSuccess = { done = it },
                        onFailure = { error = it.message ?: "The gate refused."; busy = false },
                    )
            }
        },
    ) { Text("⚿ CLAIM THE NAME") }
}

@Composable
private fun EnterForm(repository: TrollRepository) {
    val scope = rememberCoroutineScope()
    var email by remember { mutableStateOf("") }
    var password by remember { mutableStateOf("") }
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    OutlinedTextField(
        value = email, onValueChange = { email = it },
        label = { Text("Email") },
        singleLine = true, modifier = Modifier.fillMaxWidth(),
    )
    Spacer(Modifier.height(8.dp))
    OutlinedTextField(
        value = password, onValueChange = { password = it },
        label = { Text("Password") },
        singleLine = true,
        visualTransformation = PasswordVisualTransformation(),
        modifier = Modifier.fillMaxWidth(),
    )
    error?.let {
        Spacer(Modifier.height(8.dp))
        Text(it, style = MaterialTheme.typography.bodyMedium, color = GoldBright)
    }
    Spacer(Modifier.height(12.dp))
    MacksieButton(
        enabled = !busy && email.isNotBlank() && password.isNotBlank(),
        onClick = {
            busy = true; error = null
            scope.launch {
                runCatching { repository.login(email.trim(), password) }
                    .onFailure { error = it.message ?: "The gate refused."; busy = false }
                // on success the key flow turns this room into the porch
            }
        },
    ) { Text("⚿ ENTER") }
    Spacer(Modifier.height(4.dp))
    Text(
        "Entering mints a fresh key — a key held anywhere else dies. That is by design.",
        style = MaterialTheme.typography.bodySmall,
        color = VioletPale,
    )
}

@Composable
private fun RecoverForm(repository: TrollRepository) {
    val scope = rememberCoroutineScope()
    var email by remember { mutableStateOf("") }
    var asked by remember { mutableStateOf(false) }
    var token by remember { mutableStateOf("") }
    var password by remember { mutableStateOf("") }
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    if (!asked) {
        OutlinedTextField(
            value = email, onValueChange = { email = it },
            label = { Text("Email") },
            singleLine = true, modifier = Modifier.fillMaxWidth(),
        )
        error?.let {
            Spacer(Modifier.height(8.dp))
            Text(it, style = MaterialTheme.typography.bodyMedium, color = GoldBright)
        }
        Spacer(Modifier.height(12.dp))
        MacksieButton(
            enabled = !busy && email.isNotBlank(),
            onClick = {
                busy = true; error = null
                scope.launch {
                    runCatching { repository.recover(email.trim()) }
                        .fold(
                            onSuccess = { asked = true },
                            onFailure = { error = it.message ?: "The gate refused." },
                        )
                    busy = false
                }
            },
        ) { Text("↺ ASK FOR THE LETTER") }
        return
    }
    Text(
        "If that address holds a mask, a letter is on its road — the word in it lives one hour. " +
            "Paste the word here with a new password.",
        style = MaterialTheme.typography.bodyMedium,
        color = VioletPale,
    )
    Spacer(Modifier.height(8.dp))
    OutlinedTextField(
        value = token, onValueChange = { token = it },
        label = { Text("The word from the letter") },
        singleLine = true, modifier = Modifier.fillMaxWidth(),
    )
    Spacer(Modifier.height(8.dp))
    OutlinedTextField(
        value = password, onValueChange = { password = it },
        label = { Text("New password — at least 10 characters") },
        singleLine = true,
        visualTransformation = PasswordVisualTransformation(),
        modifier = Modifier.fillMaxWidth(),
    )
    error?.let {
        Spacer(Modifier.height(8.dp))
        Text(it, style = MaterialTheme.typography.bodyMedium, color = GoldBright)
    }
    Spacer(Modifier.height(12.dp))
    MacksieButton(
        enabled = !busy && token.isNotBlank() && password.length >= 10,
        onClick = {
            busy = true; error = null
            scope.launch {
                runCatching { repository.reset(token.trim(), password) }
                    .onFailure { error = it.message ?: "The gate refused."; busy = false }
                // on success the fresh key turns this room into the porch
            }
        },
    ) { Text("⚿ SET THE PASSWORD") }
}

/* ------------------------------ the porch ------------------------------ */

@Composable
private fun MaskPorch(
    entranceRepository: EntranceRepository,
    trollRepository: TrollRepository,
    key: TrollKey,
) {
    var refresh by remember { mutableStateOf(0) }
    var me by remember { mutableStateOf<TrollMe?>(null) }
    var mine by remember { mutableStateOf<List<MyPost>>(emptyList()) }
    var boards by remember { mutableStateOf<TrollBoards?>(null) }
    var loadError by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(key, refresh) {
        runCatching {
            Triple(
                trollRepository.me(),
                trollRepository.myPosts(),
                trollRepository.myBoards(),
            )
        }.fold(
            onSuccess = { (m, p, b) -> me = m; mine = p; boards = b; loadError = null },
            onFailure = { loadError = it.message },
        )
    }
    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState()),
    ) {
        val face = me
        if (face == null) {
            Text(
                loadError ?: "On the road…",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
        } else {
            MaskFace(face)
        }
        Spacer(Modifier.height(20.dp))
        Composer(
            trollRepository = trollRepository,
            entranceRepository = entranceRepository,
            postsLeft = face?.quota?.postsLeft ?: 0,
            onPosted = { refresh++ },
        )
        Spacer(Modifier.height(20.dp))
        Text(
            "MY POSTS",
            style = MaterialTheme.typography.titleMedium,
            color = GoldPale,
        )
        Spacer(Modifier.height(8.dp))
        if (mine.isEmpty()) {
            Text(
                "Nothing under this mask yet. What you post stands on the board, waiting on the Table.",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
            Spacer(Modifier.height(8.dp))
        } else {
            mine.forEach { post -> MyPostRow(post) }
        }
        Spacer(Modifier.height(12.dp))
        boards?.let { BoardsPanel(trollRepository, it, me) { refresh++ } }
        Spacer(Modifier.height(20.dp))
        MailPanel(trollRepository) { refresh++ }
        Spacer(Modifier.height(20.dp))
        face?.let { KnockPanel(trollRepository, it) { refresh++ } }
        Spacer(Modifier.height(20.dp))
        KeyCare(trollRepository)
        Spacer(Modifier.height(20.dp))
        Text(
            "THE BOARD",
            style = MaterialTheme.typography.titleMedium,
            color = GoldPale,
        )
        Spacer(Modifier.height(8.dp))
        WallColumn(entranceRepository, trollRepository, key.name)
    }
}

/** The mask's face: standing as sockets, the pouch as pips, the
 *  lesser-key row in the settlement's own grammar. */
@Composable
private fun MaskFace(me: TrollMe) {
    TabletPanel(modifier = Modifier.fillMaxWidth()) {
        Text(
            "∩ ${me.name}",
            style = MaterialTheme.typography.titleLarge,
            color = GoldPale,
        )
        Spacer(Modifier.height(8.dp))
        // Standing: 33 sockets, lit as earned. Beyond the row, the count rides as data.
        Text(
            "●".repeat(me.reputation.coerceIn(0, 33)) +
                "○".repeat((33 - me.reputation).coerceIn(0, 33)) +
                if (me.reputation > 33) " +${me.reputation - 33}" else "",
            style = MaterialTheme.typography.bodyMedium,
            color = GoldBright,
        )
        Spacer(Modifier.height(4.dp))
        Text(
            when {
                me.granted -> "The door has opened for this mask."
                me.promoted -> "A troll of standing."
                else -> "Standing grows as the Table places and the road marks."
            },
            style = MaterialTheme.typography.bodySmall,
            color = VioletPale,
        )
        Spacer(Modifier.height(12.dp))
        // The rope: posts left today, as pips of the three.
        Text(
            "✎ " + "●".repeat(me.quota.postsLeft) + "○".repeat(me.quota.postsUsed.coerceAtMost(me.quota.postsCap)),
            style = MaterialTheme.typography.bodyMedium,
            color = GoldBright,
        )
        Text(
            "posts left today",
            style = MaterialTheme.typography.bodySmall,
            color = VioletPale,
        )
        Spacer(Modifier.height(8.dp))
        // The store: thirds of the 33 MiB, as pips; the bytes ride as data.
        Text(
            "▓".repeat(me.quota.mediaPips) + "░".repeat((3 - me.quota.mediaPips).coerceAtLeast(0)) +
                "  ${me.quota.mediaBytes / 1024} KiB of ${me.quota.mediaCapBytes / (1024 * 1024)} MiB",
            style = MaterialTheme.typography.bodyMedium,
            color = GoldBright,
        )
        Text(
            "the store under the bridge",
            style = MaterialTheme.typography.bodySmall,
            color = VioletPale,
        )
        Spacer(Modifier.height(12.dp))
        // The lesser-key row: lit for what this key opens, struck for what it cannot.
        Text(
            "✎  ⚔  ▦  ✉",
            style = MaterialTheme.typography.titleMedium,
            color = GoldBright,
        )
        Text(
            "ᚨ̸  ☎̸",
            style = MaterialTheme.typography.titleMedium,
            color = VioletPale,
        )
        if (me.mailAddress.isNotBlank()) {
            Spacer(Modifier.height(8.dp))
            Text(
                "✉ ${me.mailAddress}" +
                    if (me.mailUnread > 0) "  " + "●".repeat(me.mailUnread.coerceAtMost(33)) else "",
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
        }
    }
}

@Composable
private fun MyPostRow(post: MyPost) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(vertical = 8.dp),
    ) {
        Row {
            Text(
                when {
                    post.status == "rejected" -> "✕"
                    post.status == "held" -> "❚❚"
                    post.placed -> "✶"
                    else -> "◔"
                },
                style = MaterialTheme.typography.titleSmall,
                color = GoldBright,
            )
            Spacer(Modifier.size(8.dp))
            Text(
                post.createdAt.take(10),
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
            Spacer(Modifier.size(8.dp))
            Text(
                when {
                    post.status == "rejected" -> "refused" + (post.rejectedBy?.let { " · by $it" } ?: "")
                    post.status == "held" -> "held"
                    post.placed -> buildString {
                        append("placed")
                        if (post.placedPlaza) append(" · ⬡")
                        if (post.placedCommons) append(" · ◉")
                        if (post.placedBoard) append(" · ▦")
                    }
                    else -> "waiting"
                },
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
        }
        if (post.text.isNotBlank()) {
            Spacer(Modifier.height(2.dp))
            Text(post.text, style = MaterialTheme.typography.bodyLarge, color = VioletPale)
        }
        if (post.mediaKind != null) {
            Spacer(Modifier.height(2.dp))
            Text(
                if (post.mediaKind == "audio") "♫" else "❧",
                style = MaterialTheme.typography.bodySmall,
                color = GoldBright,
            )
        }
        if (post.markTotal > 0) {
            Spacer(Modifier.height(2.dp))
            Text(
                listOf("blade" to "⚔", "candle" to "🕯", "skull" to "💀")
                    .mapNotNull { (kind, sign) -> post.marks[kind]?.let { "$sign $it" } }
                    .joinToString("  ")
                    .ifBlank { "●".repeat(post.markTotal.coerceAtMost(33)) },
                style = MaterialTheme.typography.bodySmall,
                color = GoldBright,
            )
        }
    }
}

/* ------------------------------ the composer ------------------------------ */

private data class PickedMedia(val bytes: ByteArray, val mime: String, val kind: String)

@Composable
private fun Composer(
    trollRepository: TrollRepository,
    entranceRepository: EntranceRepository,
    postsLeft: Int,
    onPosted: () -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var text by remember { mutableStateOf("") }
    var picked by remember { mutableStateOf<PickedMedia?>(null) }
    var pickError by remember { mutableStateOf<String?>(null) }
    var boards by remember { mutableStateOf<List<PublicBoard>>(emptyList()) }
    var boardId by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    var note by remember { mutableStateOf<String?>(null) }

    LaunchedEffect(Unit) {
        boards = runCatching { entranceRepository.boards() }.getOrDefault(emptyList())
    }
    val picker = rememberLauncherForActivityResult(ActivityResultContracts.GetContent()) { uri: Uri? ->
        pickError = null
        if (uri == null) return@rememberLauncherForActivityResult
        scope.launch {
            runCatching {
                val mime = context.contentResolver.getType(uri) ?: ""
                val kind = TAKEN_MIMES[mime]
                    ?: throw TrollFailure(415, "The bridge takes mp3, m4a, ogg, wav, mp4, webm — not that kind.")
                val cap = if (kind == "audio") AUDIO_MAX else VIDEO_MAX
                val bytes = readBounded(context.contentResolver.openInputStream(uri), cap + 1)
                    ?: throw TrollFailure(0, "That offering could not be read.")
                if (bytes.size > cap) {
                    throw TrollFailure(
                        413,
                        if (kind == "audio") "Audio is capped at 3 MB." else "Video is capped at 9 MB.",
                    )
                }
                PickedMedia(bytes, declaredMime(mime), kind)
            }.fold(
                onSuccess = { picked = it },
                onFailure = { pickError = it.message },
            )
        }
    }

    TabletPanel(modifier = Modifier.fillMaxWidth()) {
        Text(
            "✎ POST UNDER THE BRIDGE",
            style = MaterialTheme.typography.titleMedium,
            color = GoldPale,
        )
        Spacer(Modifier.height(8.dp))
        OutlinedTextField(
            value = text,
            onValueChange = { text = it },
            label = { Text("Your words — $TEXT_MAX at most") },
            modifier = Modifier.fillMaxWidth(),
            minLines = 2,
        )
        Spacer(Modifier.height(4.dp))
        Text(
            "${text.length} / $TEXT_MAX",
            style = MaterialTheme.typography.bodySmall,
            color = if (text.length > TEXT_MAX) GoldBright else VioletPale,
        )
        Spacer(Modifier.height(8.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            MacksieTextButton(onClick = { picker.launch("*/*") }) { Text("♫ ❧ OFFERING") }
            picked?.let { media ->
                MacksieTextButton(onClick = { picked = null }) {
                    Text("${if (media.kind == "audio") "♫" else "❧"} ${media.bytes.size / 1024} KiB ✕")
                }
            }
        }
        pickError?.let { Text(it, style = MaterialTheme.typography.bodySmall, color = GoldBright) }
        if (boards.isNotEmpty()) {
            Spacer(Modifier.height(4.dp))
            Row(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState()),
            ) {
                MacksieTextButton(onClick = { boardId = null }) {
                    Text("∩ alone", color = if (boardId == null) GoldBright else VioletPale)
                }
                boards.forEach { board ->
                    MacksieTextButton(onClick = { boardId = board.id }) {
                        Text("▦ ${board.title}", color = if (boardId == board.id) GoldBright else VioletPale)
                    }
                }
            }
        }
        error?.let {
            Spacer(Modifier.height(8.dp))
            Text(it, style = MaterialTheme.typography.bodyMedium, color = GoldBright)
        }
        note?.let {
            Spacer(Modifier.height(8.dp))
            Text(it, style = MaterialTheme.typography.bodyMedium, color = GoldBright)
        }
        Spacer(Modifier.height(12.dp))
        MacksieButton(
            enabled = !busy && postsLeft > 0 && text.length <= TEXT_MAX &&
                (text.isNotBlank() || picked != null),
            onClick = {
                busy = true; error = null; note = null
                val media = picked
                scope.launch {
                    runCatching {
                        val mediaId = media?.let {
                            trollRepository.uploadMedia(it.bytes, it.mime).id
                        }
                        trollRepository.createPost(text.trim(), mediaId, boardId)
                    }.fold(
                        onSuccess = {
                            text = ""; picked = null; boardId = null
                            note = "◔ It stands on the board, waiting on the Table."
                            onPosted()
                        },
                        onFailure = { error = it.message ?: "The bridge refused." },
                    )
                    busy = false
                }
            },
        ) { Text("✎ POST") }
        if (postsLeft <= 0) {
            Spacer(Modifier.height(4.dp))
            Text(
                "The rope is spent — three posts a day. It rewinds by morning.",
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
        }
    }
}

/** Read at most [limit] bytes — enough to prove an offering is over
 *  its cap without ever holding the whole of a huge file. */
private fun readBounded(input: InputStream?, limit: Int): ByteArray? {
    if (input == null) return null
    return input.use { stream ->
        val buffer = ByteArray(limit)
        var read = 0
        while (read < limit) {
            val n = stream.read(buffer, read, limit - read)
            if (n < 0) break
            read += n
        }
        buffer.copyOf(read)
    }
}

/* ------------------------------- boards ------------------------------- */

@Composable
private fun BoardsPanel(
    trollRepository: TrollRepository,
    boards: TrollBoards,
    me: TrollMe?,
    onChanged: () -> Unit,
) {
    val scope = rememberCoroutineScope()
    var title by remember { mutableStateOf("") }
    var about by remember { mutableStateOf("") }
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    TabletPanel(modifier = Modifier.fillMaxWidth()) {
        Text(
            "▦ BOARDS",
            style = MaterialTheme.typography.titleMedium,
            color = GoldPale,
        )
        Spacer(Modifier.height(8.dp))
        val open = boards.proposals.firstOrNull { it.status == "open" } ?: me?.boards?.openProposal
        when {
            open != null -> Text(
                "◔ “${open.title}” stands before the Table.",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
            boards.canPropose -> {
                OutlinedTextField(
                    value = title, onValueChange = { title = it },
                    label = { Text("A board's name — 3 to 60") },
                    singleLine = true, modifier = Modifier.fillMaxWidth(),
                )
                Spacer(Modifier.height(8.dp))
                OutlinedTextField(
                    value = about, onValueChange = { about = it },
                    label = { Text("What the board is for — 300 at most") },
                    modifier = Modifier.fillMaxWidth(),
                )
                error?.let {
                    Spacer(Modifier.height(8.dp))
                    Text(it, style = MaterialTheme.typography.bodyMedium, color = GoldBright)
                }
                Spacer(Modifier.height(12.dp))
                MacksieButton(
                    enabled = !busy && title.trim().length >= 3 && about.length <= 300,
                    onClick = {
                        busy = true; error = null
                        scope.launch {
                            runCatching { trollRepository.proposeBoard(title.trim(), about.trim()) }
                                .fold(
                                    onSuccess = { title = ""; about = ""; onChanged() },
                                    onFailure = { error = it.message ?: "The Table could not be reached." },
                                )
                            busy = false
                        }
                    },
                ) { Text("▦ PETITION THE TABLE") }
            }
            else -> Text(
                "Standing 3 opens the petition. Yours is ${boards.reputation}.",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
        }
        val ruled = boards.proposals.filter { it.status != "open" }
        if (ruled.isNotEmpty()) {
            Spacer(Modifier.height(12.dp))
            ruled.forEach { proposal: BoardProposal ->
                Text(
                    (if (proposal.status == "opened") "● " else "✕ ") + "“${proposal.title}”" +
                        (proposal.decidedBy?.let { " · by $it" } ?: ""),
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                )
                Spacer(Modifier.height(4.dp))
            }
        }
        if (boards.hosted.isNotEmpty()) {
            Spacer(Modifier.height(12.dp))
            boards.hosted.forEach { board ->
                Column(modifier = Modifier.padding(vertical = 4.dp)) {
                    Text(
                        (if (board.live) "● " else if (board.status == "fallen") "✕ " else "◔ ") + board.title,
                        style = MaterialTheme.typography.titleSmall,
                        color = if (board.live) GoldBright else GoldPale,
                    )
                    if (board.status != "fallen") {
                        Text(
                            "●".repeat(board.streak.coerceIn(0, board.streakGoal)) +
                                "○".repeat((board.streakGoal - board.streak).coerceAtLeast(0)),
                            style = MaterialTheme.typography.bodySmall,
                            color = GoldBright,
                        )
                    }
                    Text(
                        "${board.placed} placed by the Table",
                        style = MaterialTheme.typography.bodySmall,
                        color = VioletPale,
                    )
                }
            }
        }
    }
}

/* ------------------------------- the box ------------------------------- */

private const val LETTER_MAX_BYTES = 33 * 1024
private const val SUBJECT_MAX = 200

/**
 * The mask's box (Slice 3): letters inside the kingdom only —
 * <mask>@troll.macksie.com, 33 KiB a letter, 33 letters a box.
 * The inbox, the opened letter, and the writing of one, in the
 * Bridge room. An empty box says so; a full one refuses openly at
 * the entrance, whose words are shown whole.
 */
@Composable
private fun MailPanel(
    trollRepository: TrollRepository,
    onChanged: () -> Unit,
) {
    val scope = rememberCoroutineScope()
    var box by remember { mutableStateOf<TrollMailbox?>(null) }
    var open by remember { mutableStateOf<TrollLetterFull?>(null) }
    var loadError by remember { mutableStateOf<String?>(null) }
    var reload by remember { mutableStateOf(0) }
    var to by remember { mutableStateOf("") }
    var subject by remember { mutableStateOf("") }
    var body by remember { mutableStateOf("") }
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    var note by remember { mutableStateOf<String?>(null) }

    LaunchedEffect(reload) {
        runCatching { trollRepository.mailInbox() }
            .fold(
                onSuccess = { box = it; loadError = null },
                onFailure = { loadError = it.message },
            )
    }

    TabletPanel(modifier = Modifier.fillMaxWidth()) {
        Text(
            "✉ THE BOX",
            style = MaterialTheme.typography.titleMedium,
            color = GoldPale,
        )
        val opened = open
        if (opened != null) {
            Spacer(Modifier.height(8.dp))
            Text(
                opened.letter.subject.ifBlank { "(no subject)" },
                style = MaterialTheme.typography.titleSmall,
                color = GoldBright,
            )
            Text(
                "${opened.letter.fromName} · ${opened.letter.from}",
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
            Spacer(Modifier.height(8.dp))
            Text(
                opened.body,
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
            Spacer(Modifier.height(12.dp))
            MacksieTextButton(onClick = { open = null }) { Text("← THE BOX") }
            return@TabletPanel
        }
        val mailbox = box
        when {
            mailbox == null -> Text(
                loadError ?: "On the road…",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
            else -> {
                if (mailbox.address.isNotBlank()) {
                    Spacer(Modifier.height(4.dp))
                    Text(
                        "✉ ${mailbox.address}",
                        style = MaterialTheme.typography.bodySmall,
                        color = VioletPale,
                    )
                }
                Spacer(Modifier.height(8.dp))
                if (mailbox.letters.isEmpty()) {
                    Text(
                        "The box is empty. No letter has come under the bridge for this mask.",
                        style = MaterialTheme.typography.bodyMedium,
                        color = VioletPale,
                    )
                } else {
                    mailbox.letters.forEach { letter ->
                        LetterRow(letter) {
                            scope.launch {
                                runCatching { trollRepository.mailRead(letter.id) }
                                    .fold(
                                        onSuccess = { open = it; onChanged() },
                                        onFailure = { error = it.message ?: "That letter could not be read." },
                                    )
                            }
                        }
                    }
                }
            }
        }
        Spacer(Modifier.height(16.dp))
        Text(
            "WRITE",
            style = MaterialTheme.typography.titleSmall,
            color = GoldPale,
        )
        Spacer(Modifier.height(8.dp))
        OutlinedTextField(
            value = to, onValueChange = { to = it },
            label = { Text("To — a mask's address inside the kingdom") },
            singleLine = true, modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(8.dp))
        OutlinedTextField(
            value = subject, onValueChange = { subject = it },
            label = { Text("Subject") },
            singleLine = true, modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(8.dp))
        OutlinedTextField(
            value = body, onValueChange = { body = it },
            label = { Text("The letter") },
            modifier = Modifier.fillMaxWidth(),
            minLines = 3,
        )
        error?.let {
            Spacer(Modifier.height(8.dp))
            Text(it, style = MaterialTheme.typography.bodyMedium, color = GoldBright)
        }
        note?.let {
            Spacer(Modifier.height(8.dp))
            Text(it, style = MaterialTheme.typography.bodyMedium, color = GoldBright)
        }
        Spacer(Modifier.height(12.dp))
        MacksieButton(
            enabled = !busy && to.isNotBlank() && body.isNotBlank() &&
                subject.length <= SUBJECT_MAX &&
                body.toByteArray(Charsets.UTF_8).size <= LETTER_MAX_BYTES,
            onClick = {
                busy = true; error = null; note = null
                scope.launch {
                    runCatching { trollRepository.mailSend(to.trim(), subject.trim(), body) }
                        .fold(
                            onSuccess = { sentTo ->
                                to = ""; subject = ""; body = ""
                                note = "✉ Sent — it stands in $sentTo's box."
                                reload++
                            },
                            onFailure = { error = it.message ?: "The letter could not be sent." },
                        )
                    busy = false
                }
            },
        ) { Text("✉ SEND THE LETTER") }
        Spacer(Modifier.height(4.dp))
        Text(
            "Letters travel inside these walls only — to another mask, or to knight@ / dame@ here in the kingdom.",
            style = MaterialTheme.typography.bodySmall,
            color = VioletPale,
        )
    }
}

@Composable
private fun LetterRow(letter: TrollLetter, onOpen: () -> Unit) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(vertical = 6.dp),
    ) {
        Row {
            Text(
                if (letter.read) "✉" else "●",
                style = MaterialTheme.typography.bodyMedium,
                color = GoldBright,
            )
            Spacer(Modifier.size(8.dp))
            Text(
                letter.subject.ifBlank { "(no subject)" },
                style = MaterialTheme.typography.bodyLarge,
                color = if (letter.read) VioletPale else GoldPale,
            )
        }
        Text(
            "${letter.fromName} · ${letter.at.take(10)}",
            style = MaterialTheme.typography.bodySmall,
            color = VioletPale,
        )
        if (letter.snippet.isNotBlank()) {
            Text(
                letter.snippet,
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
        }
        MacksieTextButton(onClick = onOpen) { Text("READ") }
    }
}

/* --------------------------- the knock & claim --------------------------- */

private const val ANSWER_MAX = 600

/**
 * The end of the troll road (Slice 4): the knock, the Table's
 * grant, and the one look at the claim. The claim token, once
 * revealed, lives in this panel's memory and in [ClaimHand] —
 * never on disk — exactly as the website shows it once on the
 * page and never again. From the reveal, the troll carries it to
 * the door at the centre (33) themselves.
 */
@Composable
private fun KnockPanel(
    trollRepository: TrollRepository,
    me: TrollMe,
    onChanged: () -> Unit,
) {
    val scope = rememberCoroutineScope()
    val clipboard = LocalClipboardManager.current
    var answer by remember { mutableStateOf("") }
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    var revealed by remember { mutableStateOf<RevealedClaim?>(null) }
    var carried by remember { mutableStateOf(false) }

    TabletPanel(modifier = Modifier.fillMaxWidth()) {
        Text(
            "⚿ THE DOOR AT THE CENTRE",
            style = MaterialTheme.typography.titleMedium,
            color = GoldPale,
        )
        Spacer(Modifier.height(8.dp))
        val claim = me.claim
        when {
            claim != null -> {
                when {
                    claim.status == "redeemed" -> Text(
                        "✶ The claim has opened its door. What the mask earned stands at the centre now.",
                        style = MaterialTheme.typography.bodyMedium,
                        color = VioletPale,
                    )
                    claim.status == "revoked" -> Text(
                        "✕ The Table took the claim back.",
                        style = MaterialTheme.typography.bodyMedium,
                        color = VioletPale,
                    )
                    else -> {
                        val shown = revealed
                        if (shown != null) {
                            // The one look. It is never stored; when
                            // this panel leaves composition, it is gone.
                            Text(
                                "⚿ ✶ shown once — keep it safe; it is never shown again",
                                style = MaterialTheme.typography.bodySmall,
                                color = GoldBright,
                            )
                            Spacer(Modifier.height(8.dp))
                            Text(
                                shown.token,
                                style = MaterialTheme.typography.bodyMedium,
                                color = GoldPale,
                            )
                            if (shown.expiresAt.isNotBlank()) {
                                Spacer(Modifier.height(4.dp))
                                Text(
                                    "It fades on ${shown.expiresAt.take(10)}.",
                                    style = MaterialTheme.typography.bodySmall,
                                    color = VioletPale,
                                )
                            }
                            Spacer(Modifier.height(12.dp))
                            MacksieButton(
                                enabled = !carried,
                                onClick = {
                                    ClaimHand.place(shown.token)
                                    clipboard.setText(AnnotatedString(shown.token))
                                    carried = true
                                },
                            ) { Text(if (carried) "⚿ IT RIDES TO THE DOOR" else "⚿ CARRY IT TO THE DOOR") }
                            if (carried) {
                                Spacer(Modifier.height(4.dp))
                                Text(
                                    "Knock at the centre (33): the sealed note is already in the door's hand. It is also on your clipboard.",
                                    style = MaterialTheme.typography.bodySmall,
                                    color = VioletPale,
                                )
                            }
                        } else if (claim.revealed) {
                            Text(
                                "⚿ ✶ The claim was shown once. The note itself is kept by you alone now — the entrance will not show it again.",
                                style = MaterialTheme.typography.bodyMedium,
                                color = VioletPale,
                            )
                            if (ClaimHand.holding()) {
                                Spacer(Modifier.height(4.dp))
                                Text(
                                    "It still rides in the hand to the door at the centre (33).",
                                    style = MaterialTheme.typography.bodySmall,
                                    color = VioletPale,
                                )
                            }
                        } else {
                            Text(
                                "⚿ The Table granted your knock, and a sealed note waits. It is shown once — be somewhere you can keep it.",
                                style = MaterialTheme.typography.bodyMedium,
                                color = VioletPale,
                            )
                            error?.let {
                                Spacer(Modifier.height(8.dp))
                                Text(it, style = MaterialTheme.typography.bodyMedium, color = GoldBright)
                            }
                            Spacer(Modifier.height(12.dp))
                            MacksieButton(
                                enabled = !busy,
                                onClick = {
                                    busy = true; error = null
                                    scope.launch {
                                        runCatching { trollRepository.revealClaim() }
                                            .fold(
                                                onSuccess = { revealed = it; onChanged() },
                                                onFailure = { error = it.message ?: "The claim could not be shown." },
                                            )
                                        busy = false
                                    }
                                },
                            ) { Text("⚿ ◔ SHOW THE CLAIM") }
                        }
                    }
                }
            }
            me.granted -> Text(
                "The door has opened for this mask.",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
            me.applicationStatus == "open" -> Text(
                "◔ Your knock is before the founders. The Table will answer in its own time.",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
            me.canApply || me.applicationStatus == "declined" -> {
                if (me.applicationStatus == "declined") {
                    Text(
                        "The Table declined the last knock. Earn 3 more standing, and knock again.",
                        style = MaterialTheme.typography.bodyMedium,
                        color = VioletPale,
                    )
                    Spacer(Modifier.height(8.dp))
                }
                Text(
                    "Why do you knock?",
                    style = MaterialTheme.typography.titleSmall,
                    color = GoldPale,
                )
                Spacer(Modifier.height(8.dp))
                OutlinedTextField(
                    value = answer, onValueChange = { answer = it },
                    label = { Text("Your answer — $ANSWER_MAX at most") },
                    modifier = Modifier.fillMaxWidth(),
                    minLines = 2,
                )
                Spacer(Modifier.height(4.dp))
                Text(
                    "${answer.length} / $ANSWER_MAX",
                    style = MaterialTheme.typography.bodySmall,
                    color = if (answer.length > ANSWER_MAX) GoldBright else VioletPale,
                )
                error?.let {
                    Spacer(Modifier.height(8.dp))
                    Text(it, style = MaterialTheme.typography.bodyMedium, color = GoldBright)
                }
                Spacer(Modifier.height(12.dp))
                MacksieButton(
                    enabled = !busy && answer.isNotBlank() && answer.length <= ANSWER_MAX,
                    onClick = {
                        busy = true; error = null
                        scope.launch {
                            runCatching { trollRepository.apply(answer.trim()) }
                                .fold(
                                    onSuccess = { answer = ""; onChanged() },
                                    onFailure = { error = it.message ?: "The knock could not be made." },
                                )
                            busy = false
                        }
                    },
                ) { Text("⚿ KNOCK") }
            }
            else -> {
                Text(
                    "●".repeat(me.reputation.coerceIn(0, 33)) +
                        "○".repeat((33 - me.reputation).coerceIn(0, 33)),
                    style = MaterialTheme.typography.bodyMedium,
                    color = GoldBright,
                )
                Spacer(Modifier.height(4.dp))
                Text(
                    "The knock opens at standing 33. Standing grows as the Table places and the road marks.",
                    style = MaterialTheme.typography.bodySmall,
                    color = VioletPale,
                )
            }
        }
    }
}

/* ------------------------------ key care ------------------------------ */

@Composable
private fun KeyCare(trollRepository: TrollRepository) {
    val scope = rememberCoroutineScope()
    var current by remember { mutableStateOf("") }
    var fresh by remember { mutableStateOf("") }
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    var note by remember { mutableStateOf<String?>(null) }
    TabletPanel(modifier = Modifier.fillMaxWidth()) {
        Text(
            "⚿ THE KEY",
            style = MaterialTheme.typography.titleMedium,
            color = GoldPale,
        )
        Spacer(Modifier.height(8.dp))
        OutlinedTextField(
            value = current, onValueChange = { current = it },
            label = { Text("Current password") },
            singleLine = true,
            visualTransformation = PasswordVisualTransformation(),
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(8.dp))
        OutlinedTextField(
            value = fresh, onValueChange = { fresh = it },
            label = { Text("New password — at least 10 characters") },
            singleLine = true,
            visualTransformation = PasswordVisualTransformation(),
            modifier = Modifier.fillMaxWidth(),
        )
        error?.let {
            Spacer(Modifier.height(8.dp))
            Text(it, style = MaterialTheme.typography.bodyMedium, color = GoldBright)
        }
        note?.let {
            Spacer(Modifier.height(8.dp))
            Text(it, style = MaterialTheme.typography.bodyMedium, color = GoldBright)
        }
        Spacer(Modifier.height(12.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            MacksieButton(
                enabled = !busy && current.isNotBlank() && fresh.length >= 10,
                onClick = {
                    busy = true; error = null; note = null
                    scope.launch {
                        runCatching { trollRepository.setPassword(current, fresh) }
                            .fold(
                                onSuccess = { current = ""; fresh = ""; note = "✓ The word is changed." },
                                onFailure = { error = it.message ?: "The gate refused." },
                            )
                        busy = false
                    }
                },
            ) { Text("⚿ CHANGE THE WORD") }
            MacksieTextButton(onClick = { trollRepository.logout() }) { Text("PUT THE KEY DOWN") }
        }
        Spacer(Modifier.height(4.dp))
        Text(
            "Putting the key down forgets it on this phone. The mask itself stands — enter again anywhere and this key dies.",
            style = MaterialTheme.typography.bodySmall,
            color = VioletPale,
        )
    }
}

/* ------------------------------ the wall ------------------------------ */

/** The troll board, for the gate and the porch alike. With a key
 *  held, other masks' posts carry the marks and the flag. */
@Composable
private fun WallColumn(
    entranceRepository: EntranceRepository,
    trollRepository: TrollRepository? = null,
    ownName: String? = null,
) {
    var posts by remember { mutableStateOf<List<PublicPost>?>(null) }
    var failure by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(Unit) {
        runCatching { entranceRepository.trollBoard() }
            .fold(
                onSuccess = { posts = it; failure = null },
                onFailure = { failure = it.message },
            )
    }
    val wall = posts
    when {
        failure != null && wall == null -> Text(
            failure!!,
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        wall == null -> Text(
            "On the road…",
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        wall.isEmpty() -> Text(
            "The board is empty. No troll has posted where anyone can see.",
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        else -> wall.forEach { post ->
            PostRow(post = post, trollRepository = trollRepository, ownName = ownName)
        }
    }
}
