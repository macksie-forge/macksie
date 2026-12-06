package com.macksie.app.ui.meet
import com.macksie.app.ui.theme.MacksieTextField
import com.macksie.app.ui.theme.MacksieButton
import com.macksie.app.ui.theme.MacksieSecondaryButton

import android.Manifest
import android.content.pm.PackageManager
import android.graphics.BitmapFactory
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Image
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
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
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
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.blur
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import com.macksie.app.MacksieApp
import com.macksie.app.bond.BondRepository
import com.macksie.app.bond.BondStanding
import com.macksie.app.meet.MeetCard
import com.macksie.app.meet.MeetLadder
import com.macksie.app.meet.MeetRepository
import com.macksie.app.meet.MeetState
import com.macksie.app.meet.MeetThreadView
import com.macksie.app.player.PlayerHost
import com.macksie.app.ui.theme.GoldBright
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.Starlight
import com.macksie.app.ui.theme.VioletPale
import java.io.File
import kotlinx.coroutines.launch

/** The signs Meet offers, when the room's own list has not been
 *  read yet — the entrance's PROFILE_SIGNS, word for word. The
 *  room's state answer is the authority once it lands. */
val MEET_SIGNS_FALLBACK = listOf(
    "✶", "☾", "☼", "❧", "♫", "⬡", "◉", "△", "☥", "⚒", "ᚦ", "✿",
    "≋", "◎", "∩", "✎", "⚡", "⛓", "🕯", "⚔", "💀", "▸", "⚜", "ᛟ",
)

/**
 * THE MEET ROOM (member space 29, sign ♡; completion item (c)):
 * the oath, the profile making, the shelf, matches and threads
 * with the whole ladder, and — for a member key — the YOUR BOND
 * panel at its head. A troll key opens the same room as the mask.
 * Buttons and pickers, YES/NO where the act is binary, plain
 * simple words everywhere.
 */
@Composable
fun MeetScreen(
    meetRepository: MeetRepository,
    bondRepository: BondRepository?,
    isMember: Boolean,
    playerHost: PlayerHost,
    onBack: () -> Unit,
) {
    val scope = rememberCoroutineScope()
    var note by remember { mutableStateOf<String?>(null) }
    var meetState by remember { mutableStateOf<MeetState?>(null) }
    var cards by remember { mutableStateOf<List<MeetCard>>(emptyList()) }
    var shelfMode by remember { mutableStateOf("courting") }
    var threads by remember { mutableStateOf<List<MeetThreadView>>(emptyList()) }
    var openThreadId by remember { mutableStateOf<String?>(null) }
    var bond by remember { mutableStateOf<BondStanding?>(null) }
    var bondLoaded by remember { mutableStateOf(false) }

    fun refreshBond() {
        if (bondRepository == null) {
            bondLoaded = true
            return
        }
        scope.launch {
            runCatching { bondRepository.standing() }.fold(
                onSuccess = { bond = it; bondLoaded = true },
                onFailure = { note = it.message; bondLoaded = true },
            )
        }
    }

    fun refreshRoom() {
        scope.launch {
            runCatching { meetRepository.state() }.fold(
                onSuccess = { state ->
                    meetState = state
                    if (state.entered) {
                        runCatching { meetRepository.cards() }.onSuccess { (mode, list) ->
                            shelfMode = mode
                            cards = MeetLadder.cardsForShelf(list, mode)
                        }
                        runCatching { meetRepository.threads() }.onSuccess { threads = it }
                    }
                },
                onFailure = { note = it.message },
            )
        }
    }

    LaunchedEffect(Unit) {
        refreshBond()
        refreshRoom()
    }

    val threadId = openThreadId
    if (threadId != null) {
        MeetThreadScreen(
            threadId = threadId,
            meetRepository = meetRepository,
            isMember = isMember,
            playerHost = playerHost,
            onBack = {
                openThreadId = null
                refreshRoom()
            },
        )
        return
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(horizontal = 24.dp, vertical = 16.dp)
            .verticalScroll(rememberScrollState()),
    ) {
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            Text("♡ MEET", style = MaterialTheme.typography.titleLarge, color = GoldPale)
            MacksieSecondaryButton(onClick = onBack) { Text("BACK") }
        }
        Spacer(Modifier.height(8.dp))
        Text(
            "The room for finding people. Two shelves: courting, and kindred.",
            style = MaterialTheme.typography.bodyMedium, color = VioletPale,
        )
        note?.let {
            Spacer(Modifier.height(8.dp))
            Text(it, style = MaterialTheme.typography.bodySmall, color = GoldBright)
        }

        if (isMember && bondRepository != null) {
            Spacer(Modifier.height(20.dp))
            BondPanel(
                bondRepository = bondRepository,
                standing = bond,
                loaded = bondLoaded,
                onChanged = { fresh -> bond = fresh },
                onNote = { note = it },
            )
        }

        Spacer(Modifier.height(20.dp))
        val state = meetState
        when {
            state == null -> Text("The room is being read…", color = VioletPale)
            !state.entered -> {
                Text("THE OATH", style = MaterialTheme.typography.titleMedium, color = GoldPale)
                Spacer(Modifier.height(6.dp))
                Text(
                    "This room is for adults. Swear you are 18 or older, and the room opens. The oath is logged.",
                    style = MaterialTheme.typography.bodyMedium, color = Starlight,
                )
                Spacer(Modifier.height(10.dp))
                MacksieButton(onClick = {
                    scope.launch {
                        runCatching { meetRepository.enter() }.fold(
                            onSuccess = { refreshRoom() },
                            onFailure = { note = it.message },
                        )
                    }
                }) { Text("YES — I AM 18 OR OLDER") }
            }
            state.profile == null -> ProfileMaker(
                signs = state.signs.ifEmpty { MEET_SIGNS_FALLBACK },
                meetRepository = meetRepository,
                onNote = { note = it },
                onMade = { refreshRoom() },
            )
            else -> {
                ProfileMaker(
                    signs = state.signs.ifEmpty { MEET_SIGNS_FALLBACK },
                    meetRepository = meetRepository,
                    existingMode = state.profile?.mode,
                    onNote = { note = it },
                    onMade = { refreshRoom() },
                )
                Spacer(Modifier.height(20.dp))
                Text(
                    if (shelfMode == "kindred") "❧ THE KINDRED SHELF" else "♡ THE COURTING SHELF",
                    style = MaterialTheme.typography.titleMedium, color = GoldPale,
                )
                Spacer(Modifier.height(6.dp))
                if (cards.isEmpty()) {
                    Text(
                        "No cards stand on this shelf yet.",
                        style = MaterialTheme.typography.bodyMedium, color = VioletPale,
                    )
                } else {
                    cards.forEach { card ->
                        CardRow(
                            card = card,
                            meetRepository = meetRepository,
                            onNote = { note = it },
                            onLiked = { refreshRoom() },
                        )
                        Spacer(Modifier.height(10.dp))
                    }
                }
                Spacer(Modifier.height(20.dp))
                Text("YOUR MATCHES", style = MaterialTheme.typography.titleMedium, color = GoldPale)
                Spacer(Modifier.height(6.dp))
                if (threads.isEmpty()) {
                    Text(
                        "No matches yet. A ♡ from both sides opens a thread.",
                        style = MaterialTheme.typography.bodyMedium, color = VioletPale,
                    )
                } else {
                    threads.forEach { thread ->
                        Column(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable { openThreadId = thread.id }
                                .padding(vertical = 6.dp),
                        ) {
                            Text(
                                thread.partner.name + " " + thread.partner.symbols.joinToString(" "),
                                style = MaterialTheme.typography.titleMedium, color = GoldBright,
                            )
                            Text(
                                "Words: you ${thread.countsMine} · them ${thread.countsTheirs}" +
                                    if (thread.sealed) " · sealed" else "",
                                style = MaterialTheme.typography.bodySmall, color = VioletPale,
                            )
                        }
                    }
                }
            }
        }
        Spacer(Modifier.height(24.dp))
    }
}

@Composable
private fun BondPanel(
    bondRepository: BondRepository,
    standing: BondStanding?,
    loaded: Boolean,
    onChanged: (BondStanding) -> Unit,
    onNote: (String?) -> Unit,
) {
    val scope = rememberCoroutineScope()
    var askName by remember { mutableStateOf("") }
    var confirmingEnd by remember { mutableStateOf(false) }
    var stone by remember { mutableStateOf<String?>(null) }
    var letter by remember { mutableStateOf("") }

    fun act(block: suspend () -> BondStanding) {
        scope.launch {
            runCatching { block() }.fold(
                onSuccess = { onChanged(it); onNote(null) },
                onFailure = { onNote(it.message) },
            )
        }
    }

    Text("YOUR BOND", style = MaterialTheme.typography.titleMedium, color = GoldPale)
    Spacer(Modifier.height(6.dp))
    if (!loaded || standing == null) {
        Text("Your bond is being read…", style = MaterialTheme.typography.bodyMedium, color = VioletPale)
        return
    }
    val bond = standing.bond
    if (bond != null) {
        Text(
            "❂ " + bond.badgeWords() + ".",
            style = MaterialTheme.typography.bodyLarge, color = Starlight,
        )
        Spacer(Modifier.height(8.dp))
        if (confirmingEnd) {
            Text("End the bond? It ends at once, quietly.", color = VioletPale)
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                MacksieButton(onClick = {
                    confirmingEnd = false
                    scope.launch {
                        runCatching { bondRepository.end() }.fold(
                            onSuccess = { act { bondRepository.standing() } },
                            onFailure = { onNote(it.message) },
                        )
                    }
                }) { Text("YES — END IT") }
                MacksieSecondaryButton(onClick = { confirmingEnd = false }) { Text("NO") }
            }
        } else {
            MacksieSecondaryButton(onClick = { confirmingEnd = true }) { Text("END THE BOND") }
        }
        // The Proposal, from this door (the ceremony itself
        // renders in Talk; this is the same act, §3a of the brief).
        val standingProposal = standing.standingProposal
        when {
            standingProposal != null && standingProposal.from == bond.with -> {
                // A proposal TO me stands: the record's from is
                // the proposer, and here the proposer is the partner.
                Spacer(Modifier.height(12.dp))
                Text(
                    "❂ THE RING STANDS: ${standingProposal.stone}",
                    style = MaterialTheme.typography.titleMedium, color = GoldBright,
                )
                standingProposal.letter?.let {
                    Text(it, style = MaterialTheme.typography.bodyMedium, color = Starlight)
                }
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    MacksieButton(onClick = {
                        scope.launch {
                            runCatching { bondRepository.proposeAnswer(true) }.fold(
                                onSuccess = { act { bondRepository.standing() } },
                                onFailure = { onNote(it.message) },
                            )
                        }
                    }) { Text("YES") }
                    MacksieSecondaryButton(onClick = {
                        scope.launch {
                            runCatching { bondRepository.proposeAnswer(false) }.fold(
                                onSuccess = { act { bondRepository.standing() } },
                                onFailure = { onNote(it.message) },
                            )
                        }
                    }) { Text("NO") }
                }
            }
            standingProposal != null -> {
                Spacer(Modifier.height(12.dp))
                Text(
                    "❂ Your ring stands with ${bond.with}: ${standingProposal.stone}. Waiting for their answer.",
                    style = MaterialTheme.typography.bodyMedium, color = VioletPale,
                )
            }
            standing.canPropose -> {
                Spacer(Modifier.height(12.dp))
                val cooldown = standing.cooldownWords(System.currentTimeMillis() / 1000)
                if (cooldown != null) {
                    Text(cooldown, style = MaterialTheme.typography.bodyMedium, color = VioletPale)
                } else {
                    Text("PROPOSE", style = MaterialTheme.typography.titleMedium, color = GoldPale)
                    Spacer(Modifier.height(6.dp))
                    Text("Choose the stone for the Ring:", color = VioletPale)
                    SignPicker(
                        signs = MEET_SIGNS_FALLBACK,
                        chosen = listOfNotNull(stone),
                        max = 1,
                        onToggle = { stone = if (stone == it) null else it },
                    )
                    Spacer(Modifier.height(8.dp))
                    MacksieTextField(singleLine = false,
                        value = letter,
                        onValueChange = { letter = it },
                        label = "A letter, if you will (333 words at most)",
                        modifier = Modifier.fillMaxWidth(),
                        minLines = 3,
                    )
                    Spacer(Modifier.height(8.dp))
                    MacksieButton(
                        enabled = stone != null,
                        onClick = {
                            val chosen = stone ?: return@MacksieButton
                            scope.launch {
                                runCatching { bondRepository.propose(chosen, letter.ifBlank { null }) }.fold(
                                    onSuccess = {
                                        letter = ""
                                        stone = null
                                        act { bondRepository.standing() }
                                    },
                                    onFailure = { onNote(it.message) },
                                )
                            }
                        },
                    ) { Text("❂ SEND THE RING") }
                }
            }
        }
    } else {
        standing.askIn?.let { ask ->
            Text(
                "${ask.with} asks for your bond.",
                style = MaterialTheme.typography.bodyLarge, color = Starlight,
            )
            Spacer(Modifier.height(8.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                MacksieButton(onClick = { act { bondRepository.answer(true) } }) { Text("YES") }
                MacksieSecondaryButton(onClick = { act { bondRepository.answer(false) } }) { Text("NO") }
            }
            Spacer(Modifier.height(12.dp))
        }
        standing.askOut?.let { ask ->
            Text(
                "Your ask stands with ${ask.with}. It fades if it is not answered.",
                style = MaterialTheme.typography.bodyMedium, color = VioletPale,
            )
            Spacer(Modifier.height(12.dp))
        }
        if (standing.askIn == null && standing.askOut == null) {
            Text(
                "No bond stands. Ask a member by name — the bond stands only when they say yes too.",
                style = MaterialTheme.typography.bodyMedium, color = VioletPale,
            )
            Spacer(Modifier.height(8.dp))
            MacksieTextField(
                value = askName,
                onValueChange = { askName = it },
                label = "Their name",
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
            )
            Spacer(Modifier.height(8.dp))
            MacksieButton(
                enabled = askName.isNotBlank(),
                onClick = { act { bondRepository.ask(askName) } },
            ) { Text("ASK") }
        }
        standing.askCooldowns.forEach { cooldown ->
            val days = ((cooldown.until - System.currentTimeMillis() / 1000) + 86_399) / 86_400
            if (days > 0) {
                Text(
                    "${cooldown.with} said not now. Asking again opens in $days day${if (days == 1L) "" else "s"}.",
                    style = MaterialTheme.typography.bodySmall, color = VioletPale,
                )
            }
        }
    }
}

@Composable
private fun SignPicker(
    signs: List<String>,
    chosen: List<String>,
    max: Int,
    onToggle: (String) -> Unit,
) {
    Column {
        signs.chunked(8).forEach { rowSigns ->
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                rowSigns.forEach { sign ->
                    val isChosen = sign in chosen
                    MacksieButton(
                        onClick = { onToggle(sign) },
                        enabled = isChosen || chosen.size < max,
                    ) { Text(if (isChosen) "[$sign]" else sign) }
                }
            }
            Spacer(Modifier.height(6.dp))
        }
    }
}

@Composable
private fun ProfileMaker(
    signs: List<String>,
    meetRepository: MeetRepository,
    existingMode: String? = null,
    onNote: (String?) -> Unit,
    onMade: () -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var chosen by remember { mutableStateOf<List<String>>(emptyList()) }
    var mode by remember { mutableStateOf(existingMode ?: "courting") }
    var photoId by remember { mutableStateOf<String?>(null) }
    var photoName by remember { mutableStateOf<String?>(null) }

    val picker = rememberLauncherForActivityResult(ActivityResultContracts.GetContent()) { uri ->
        if (uri != null) {
            scope.launch {
                runCatching {
                    val mime = context.contentResolver.getType(uri) ?: "image/jpeg"
                    val bytes = context.contentResolver.openInputStream(uri)?.use { it.readBytes() }
                        ?: throw IllegalStateException("That photo could not be read.")
                    meetRepository.uploadPhoto(bytes, mime)
                }.fold(
                    onSuccess = { id -> photoId = id; photoName = "Your face is brought." },
                    onFailure = { onNote(it.message) },
                )
            }
        }
    }

    Text(
        if (existingMode == null) "MAKE YOUR PROFILE" else "YOUR PROFILE",
        style = MaterialTheme.typography.titleMedium, color = GoldPale,
    )
    Spacer(Modifier.height(6.dp))
    Text("One face, blurred until the ladder clears it:", color = VioletPale)
    Spacer(Modifier.height(6.dp))
    MacksieButton(onClick = { picker.launch("image/*") }) { Text("BRING A PHOTO") }
    photoName?.let { Text(it, style = MaterialTheme.typography.bodySmall, color = GoldBright) }
    Spacer(Modifier.height(10.dp))
    Text("Choose exactly three signs to speak for you:", color = VioletPale)
    SignPicker(
        signs = signs,
        chosen = chosen,
        max = 3,
        onToggle = { sign ->
            chosen = if (sign in chosen) chosen - sign else chosen + sign
        },
    )
    Spacer(Modifier.height(6.dp))
    Text("Which shelf do you stand on?", color = VioletPale)
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        MacksieButton(onClick = { mode = "courting" }) {
            Text(if (mode == "courting") "[♡ COURTING]" else "♡ COURTING")
        }
        MacksieButton(onClick = { mode = "kindred" }) {
            Text(if (mode == "kindred") "[❧ KINDRED]" else "❧ KINDRED")
        }
    }
    Spacer(Modifier.height(10.dp))
    MacksieButton(
        enabled = chosen.size == 3 && (photoId != null || existingMode != null),
        onClick = {
            scope.launch {
                // Changing only the shelf keeps the standing face:
                // the profile road needs a photo of yours, so a
                // mode-only change re-reads state and re-sends the
                // standing photoId when no new face was brought.
                val id = photoId
                if (id == null) {
                    onNote("Bring one face first (a photo of yours).")
                    return@launch
                }
                runCatching { meetRepository.setProfile(chosen, id, mode) }.fold(
                    onSuccess = { onMade() },
                    onFailure = { onNote(it.message) },
                )
            }
        },
    ) { Text("STAND ON THE SHELF") }
    if (existingMode != null) {
        Text(
            "To change only your signs or shelf, bring the photo again — the room keeps no copy here.",
            style = MaterialTheme.typography.bodySmall, color = VioletPale,
        )
    }
}

@Composable
private fun CardRow(
    card: MeetCard,
    meetRepository: MeetRepository,
    onNote: (String?) -> Unit,
    onLiked: () -> Unit,
) {
    val scope = rememberCoroutineScope()
    Column(modifier = Modifier.fillMaxWidth()) {
        MeetPhoto(
            photoUrl = card.photoUrl,
            blurred = true,
            meetRepository = meetRepository,
            sizeDp = 96,
        )
        Spacer(Modifier.height(4.dp))
        Text(
            card.name + " " + card.symbols.joinToString(" "),
            style = MaterialTheme.typography.titleMedium, color = GoldBright,
        )
        Text(
            if (card.mode == "kindred") "❧ KINDRED" else "♡ COURTING",
            style = MaterialTheme.typography.bodySmall, color = VioletPale,
        )
        card.bond?.let {
            Text("❂ " + it.words(), style = MaterialTheme.typography.bodySmall, color = GoldPale)
        }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            MacksieButton(onClick = {
                scope.launch {
                    runCatching { meetRepository.like(card.profileId) }.fold(
                        onSuccess = { json ->
                            onNote(
                                if (json.optBoolean("matched")) "A match. A thread stands open."
                                else "Your ♡ is given."
                            )
                            onLiked()
                        },
                        onFailure = { onNote(it.message) },
                    )
                }
            }) { Text("♡") }
            MacksieSecondaryButton(onClick = {
                scope.launch {
                    runCatching { meetRepository.reportCard(card.profileId, "other") }.fold(
                        onSuccess = { onNote("Laid before the Table.") },
                        onFailure = { onNote(it.message) },
                    )
                }
            }) { Text("REPORT") }
        }
    }
}

/** A face in the room: fetched with the room's key, shown blurred
 *  until the pair's ladder clears it. The blur is presentation
 *  only — the room's named debt, unchanged (§4). On phones below
 *  API 31 the blur cannot render, so a veil stands in its place. */
@Composable
fun MeetPhoto(
    photoUrl: String?,
    blurred: Boolean,
    meetRepository: MeetRepository,
    sizeDp: Int,
) {
    var bitmap by remember(photoUrl) { mutableStateOf<android.graphics.Bitmap?>(null) }
    LaunchedEffect(photoUrl) {
        if (photoUrl != null) {
            runCatching { meetRepository.photoFile(photoUrl) }.getOrNull()?.let { file ->
                bitmap = runCatching { BitmapFactory.decodeFile(file.absolutePath) }.getOrNull()
            }
        }
    }
    val shown = bitmap
    Box(modifier = Modifier.size(sizeDp.dp)) {
        if (shown != null) {
            val imageModifier = if (blurred && android.os.Build.VERSION.SDK_INT >= 31) {
                Modifier.fillMaxSize().blur(24.dp)
            } else {
                Modifier.fillMaxSize()
            }
            Image(
                bitmap = shown.asImageBitmap(),
                contentDescription = "A face in Meet",
                modifier = imageModifier,
            )
            if (blurred && android.os.Build.VERSION.SDK_INT < 31) {
                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .padding(0.dp),
                ) {
                    Text("· · ·", color = GoldPale, modifier = Modifier.align(Alignment.Center))
                }
            }
        } else {
            Text("ᚦ", style = MaterialTheme.typography.headlineMedium, color = VioletPale)
        }
    }
}
