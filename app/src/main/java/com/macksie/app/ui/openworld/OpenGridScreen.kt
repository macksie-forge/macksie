package com.macksie.app.ui.openworld
import com.macksie.app.ui.theme.MacksieButton
import com.macksie.app.ui.theme.GardenPrimaryButton

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.compose.runtime.collectAsState
import com.macksie.app.porch.EntranceRepository
import com.macksie.app.troll.TrollRepository
import com.macksie.app.ui.butterfly.ButterflyGrid
import com.macksie.app.ui.butterfly.ButterflyLayout
import com.macksie.app.ui.butterfly.Modules
import com.macksie.app.ui.opening.OpeningCeremony
import com.macksie.app.ui.theme.GoldBright
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.TabletPanel
import com.macksie.app.ui.theme.VioletPale
import kotlinx.coroutines.delay

/**
 * The stranger's grid (APP-OPEN-WORLD.md §2): the same 33 spaces a
 * member sees, in the state a keyless visitor meets them. Public
 * rooms stand lit; member rooms stand visible and knocking — dim,
 * never hidden; Dù sits at 22 awake; the centre sleeps and opens
 * the member door's sheet. Nothing member-only is shown, and
 * nothing public pretends to be more than it is.
 *
 * The grid fills the screen: it takes every bit of height the
 * header and the (occasional) panel leave it. The porch's one
 * spoken caption is no longer a layout block — it is a hint laid
 * over the night on a first arrival, fading after a few seconds
 * or at the first touch, and never shown again.
 *
 * [onOpenDoor] hands the threshold to the root, which shows the
 * member door (login + activation, logic untouched) as space 33's
 * sheet.
 */
@Composable
fun OpenGridScreen(
    repository: EntranceRepository,
    trollRepository: TrollRepository,
    onOpenDoor: () -> Unit,
    homePulse: kotlinx.coroutines.flow.StateFlow<Int>,
) {
    var selected by remember { mutableStateOf<Int?>(null) }
    var atRoom by remember { mutableStateOf<PublicRoom?>(null) }
    var atMeet by remember { mutableStateOf(false) }
    var atShops by remember { mutableStateOf(false) }
    var replayingDu by remember { mutableStateOf(false) }
    var atApps by remember { mutableStateOf(false) }
    var keeping by remember { mutableStateOf(false) }

    // The phone's own troll: made on the first open, no login. The
    // grid is already the troll's grid; this is the standing and
    // the one small way to keep it.
    val app = LocalContext.current.applicationContext as com.macksie.app.MacksieApp
    var standing by remember { mutableStateOf<com.macksie.app.troll.LocalTroll.Standing?>(null) }
    LaunchedEffect(Unit) {
        standing = kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.Default) {
            runCatching { app.localTroll.standing() }.getOrNull()
        }
    }

    // Launcher mode (Slice B): a HOME press folds the porch back
    // to the grid, the same law as the member's house.
    val pulse by homePulse.collectAsState()
    LaunchedEffect(pulse) {
        if (pulse > 0) {
            atRoom = null
            selected = null
            atApps = false
            atShops = false
            replayingDu = false
        }
    }
    val trollKey by trollRepository.key.collectAsState()
    val keyState = if (trollKey != null) KeyState.TROLL else KeyState.STRANGER

    // The fading hint: shown once, on a first arrival; gone for good
    // after it fades or at the first touch of the grid.
    val context = LocalContext.current
    val prefs = remember {
        context.getSharedPreferences("macksie-butterfly", android.content.Context.MODE_PRIVATE)
    }
    var hintShown by remember {
        mutableStateOf(!prefs.getBoolean("open-grid-hint-seen", false))
    }
    val hintAlpha by animateFloatAsState(
        targetValue = if (hintShown) 1f else 0f,
        animationSpec = tween(durationMillis = 900),
        label = "porchHint",
    )
    LaunchedEffect(Unit) {
        if (hintShown) {
            delay(4200)
            hintShown = false
            prefs.edit().putBoolean("open-grid-hint-seen", true).apply()
        }
    }
    // Said once, the first time this phone is a troll.
    val trollToldBefore = remember { prefs.getBoolean("troll-told", false) }
    var trollLine by remember { mutableStateOf(!trollToldBefore) }
    LaunchedEffect(Unit) {
        if (trollLine) {
            delay(6000)
            trollLine = false
            prefs.edit().putBoolean("troll-told", true).apply()
        }
    }
    val dismissHint = {
        if (hintShown) {
            hintShown = false
            prefs.edit().putBoolean("open-grid-hint-seen", true).apply()
        }
    }

    if (keeping) {
        com.macksie.app.ui.troll.KeepScreen(
            troll = app.localTroll,
            onKept = { kept -> standing = kept; keeping = false },
            onBack = { keeping = false },
        )
        return
    }

    if (atApps) {
        com.macksie.app.ui.launcher.AppDrawerScreen(onBack = { atApps = false })
        return
    }

    // Meet (space 29) opens for the troll key as the mask's own
    // room — the Bridge precedent: the lesser key held, the room
    // stands open. A stranger without a key knocks like the other
    // member doors (the panel below).
    if (atMeet) {
        val meetApp = LocalContext.current.applicationContext as com.macksie.app.MacksieApp
        com.macksie.app.ui.meet.MeetScreen(
            meetRepository = meetApp.meetRepository(memberKey = false),
            bondRepository = null,
            isMember = false,
            playerHost = meetApp.playerHost,
            onBack = { atMeet = false },
        )
        return
    }

    // THE SHOPS (space 31) opens for the troll key: the troll
    // shops and the public river to read, and the mask's own
    // shop to keep — its wares wait for the Table's placement,
    // and the room says so in plain words. A stranger without
    // a key knocks at 31 like the other member doors.
    if (atShops) {
        val shopsApp = LocalContext.current.applicationContext as com.macksie.app.MacksieApp
        com.macksie.app.ui.shop.ShopsScreen(
            shopRepository = shopsApp.shopRepository,
            trollShopRepository = shopsApp.trollShopRepository,
            memberRepository = null,
            isMember = false,
            trollKeyName = trollKey?.name,
            onBack = { atShops = false },
            trollRepository = trollRepository,
        )
        return
    }

    val room = atRoom
    if (room != null) {
        PublicRoomScreen(
            room = room,
            repository = repository,
            onBack = { atRoom = null },
            trollRepository = trollRepository,
            trollKeyName = trollKey?.name,
            podcastRepository =
                (LocalContext.current.applicationContext as com.macksie.app.MacksieApp)
                    .podcastRepository,
            heraldRepository =
                (LocalContext.current.applicationContext as com.macksie.app.MacksieApp)
                    .heraldRepository,
            playerHost =
                (LocalContext.current.applicationContext as com.macksie.app.MacksieApp)
                    .playerHost,
            iptvRepository =
                (LocalContext.current.applicationContext as com.macksie.app.MacksieApp)
                    .iptvRepository,
            iptvStore =
                (LocalContext.current.applicationContext as com.macksie.app.MacksieApp)
                    .iptvStore,
            recordingsStore =
                (LocalContext.current.applicationContext as com.macksie.app.MacksieApp)
                    .recordingsStore,
            splitRepository =
                (LocalContext.current.applicationContext as com.macksie.app.MacksieApp)
                    .splitRepository,
        )
        return
    }
    if (replayingDu) {
        OpeningCeremony(
            loggedIn = false,
            modifier = Modifier.fillMaxSize(),
            onFinished = { replayingDu = false },
        )
        return
    }

    Box(modifier = Modifier.fillMaxSize()) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(horizontal = 24.dp, vertical = 16.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Text("Macksie", style = MaterialTheme.typography.titleMedium, color = GoldPale)
                // Who this phone is: the mask, with Keep beside it
                // until the troll is kept. Never covers, never blocks.
                val who = standing
                if (who != null) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text(who.displayName, style = MaterialTheme.typography.labelLarge, color = VioletPale)
                        if (!who.saved) {
                            com.macksie.app.ui.theme.MacksieTextButton(onClick = { keeping = true }) {
                                Text("Keep")
                            }
                        }
                    }
                }
                Text("✿", style = MaterialTheme.typography.titleMedium, color = GoldBright)
            }
            Spacer(Modifier.height(16.dp))

            ButterflyGrid(
                selected = selected,
                onSelect = { cell ->
                    dismissHint()
                    selected = cell
                },
                modifier = Modifier
                    .fillMaxWidth()
                    .weight(1f),
                dim = OpenFaces.dimSpaces,
                dimCentre = true,
                // Space 30 (ALL APPS) stands lit for everyone: the
                // phone's own shelf belongs to the device, not to
                // any key. The troll key adds the Bridge, as before.
                lit = setOf(30) +
                    (if (keyState == KeyState.TROLL) setOf(PublicRoom.BRIDGE.space, 29, 31) else emptySet()),
            )

            // The way in is never hidden: a plain button, always there.
            Spacer(Modifier.height(16.dp))
            GardenPrimaryButton(
                onClick = onOpenDoor,
                modifier = Modifier.fillMaxWidth(),
            ) { Text("Sign in or join") }

            val cell = selected
            if (cell != null) {
                Spacer(Modifier.height(24.dp))
                when {
                    cell == ButterflyLayout.CENTRE -> TabletPanel(modifier = Modifier.fillMaxWidth()) {
                        Text(
                            "☉",
                            style = MaterialTheme.typography.headlineMedium,
                            color = GoldBright,
                        )
                        Spacer(Modifier.height(4.dp))
                        Text(
                            "THE CENTRE",
                            style = MaterialTheme.typography.titleLarge,
                            color = GoldPale,
                        )
                        Spacer(Modifier.height(4.dp))
                        Text(
                            "This is the middle of Macksie. It opens when you sign in. Tap Sign in.",
                            style = MaterialTheme.typography.bodyMedium,
                            color = VioletPale,
                        )
                        Spacer(Modifier.height(16.dp))
                        MacksieButton(onClick = onOpenDoor) { Text("Sign in") }
                    }

                    cell == 22 -> TabletPanel(modifier = Modifier.fillMaxWidth()) {
                        Text(
                            "✿",
                            style = MaterialTheme.typography.headlineMedium,
                            color = GoldBright,
                        )
                        Spacer(Modifier.height(4.dp))
                        Text(
                            "Dù",
                            style = MaterialTheme.typography.titleLarge,
                            color = GoldPale,
                        )
                        Spacer(Modifier.height(4.dp))
                        Text(
                            "The fairy's post. She showed the members this house; she sits here still.",
                            style = MaterialTheme.typography.bodyMedium,
                            color = VioletPale,
                        )
                        Spacer(Modifier.height(16.dp))
                        MacksieButton(onClick = { replayingDu = true }) { Text("Dù") }
                    }

                    PublicRoom.at(cell) != null -> {
                        val publicRoom = PublicRoom.at(cell)!!
                        TabletPanel(modifier = Modifier.fillMaxWidth()) {
                            Text(
                                publicRoom.sigil,
                                style = MaterialTheme.typography.headlineMedium,
                                color = GoldBright,
                            )
                            Spacer(Modifier.height(4.dp))
                            Text(
                                publicRoom.roomName,
                                style = MaterialTheme.typography.titleLarge,
                                color = GoldPale,
                            )
                            Spacer(Modifier.height(4.dp))
                            Text(
                                if (publicRoom == PublicRoom.BRIDGE && keyState == KeyState.TROLL) {
                                    "The key is held by ${trollKey?.name}. The porch stands open."
                                } else {
                                    publicRoom.note
                                },
                                style = MaterialTheme.typography.bodyMedium,
                                color = VioletPale,
                            )
                            Spacer(Modifier.height(16.dp))
                            MacksieButton(onClick = { atRoom = publicRoom }) { Text("${publicRoom.sigil} ${publicRoom.roomName}") }
                        }
                    }

                    cell == 30 -> TabletPanel(modifier = Modifier.fillMaxWidth()) {
                        // ALL APPS: the phone's own shelf. Not a
                        // member door and never knocking — being the
                        // phone's home is a fact of the device, so
                        // the drawer stands open on the porch too.
                        Text(
                            "▩",
                            style = MaterialTheme.typography.headlineMedium,
                            color = GoldBright,
                        )
                        Spacer(Modifier.height(4.dp))
                        Text(
                            "ALL APPS",
                            style = MaterialTheme.typography.titleLarge,
                            color = GoldPale,
                        )
                        Spacer(Modifier.height(4.dp))
                        Text(
                            "Every app on this phone, on one shelf — seek, and open.",
                            style = MaterialTheme.typography.bodyMedium,
                            color = VioletPale,
                        )
                        Spacer(Modifier.height(16.dp))
                        MacksieButton(onClick = { atApps = true }) { Text("▩ All apps") }
                    }

                    cell in OpenFaces.memberDoorSpaces -> {
                        val slot = Modules.slotFor(cell)
                        TabletPanel(modifier = Modifier.fillMaxWidth()) {
                            Text(
                                slot.name,
                                style = MaterialTheme.typography.titleLarge,
                                color = GoldPale,
                            )
                            Spacer(Modifier.height(4.dp))
                            Text(
                                when {
                                    cell == 29 && keyState == KeyState.TROLL ->
                                        "The key is held by ${trollKey?.name}. Meet stands open for the mask."
                                    cell == 31 && keyState == KeyState.TROLL ->
                                        "The key is held by ${trollKey?.name}. The troll shops and the public river stand open to read."
                                    else ->
                                        "This room is for members. It stands here, knocking — not hidden."
                                },
                                style = MaterialTheme.typography.bodyMedium,
                                color = VioletPale,
                            )
                            Spacer(Modifier.height(16.dp))
                            Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                                MacksieButton(onClick = onOpenDoor) { Text("Sign in") }
                                MacksieButton(onClick = { atRoom = PublicRoom.BRIDGE }) { Text("∩ The bridge") }
                                if (cell == 29 && keyState == KeyState.TROLL) {
                                    MacksieButton(onClick = { atMeet = true }) { Text("♡ Meet") }
                                }
                                if (cell == 31 && keyState == KeyState.TROLL) {
                                    MacksieButton(onClick = { atShops = true }) { Text("The Shops") }
                                }
                            }
                        }
                    }

                    else -> {
                        val slot = Modules.slotFor(cell)
                        TabletPanel(modifier = Modifier.fillMaxWidth()) {
                            Text(
                                slot.name,
                                style = MaterialTheme.typography.titleLarge,
                                color = GoldPale,
                            )
                            Spacer(Modifier.height(4.dp))
                            Text(
                                slot.note,
                                style = MaterialTheme.typography.bodyMedium,
                                color = VioletPale,
                            )
                        }
                    }
                }
            }
        }

        if (trollLine && standing != null) {
            Text(
                "You're a troll here: free, private, no sign-in. Keep it any time.",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
                modifier = Modifier.align(Alignment.TopCenter).padding(top = 52.dp, start = 24.dp, end = 24.dp),
            )
        }

        // The hint, laid over the night — never a layout block.
        if (hintShown || hintAlpha > 0.01f) {
            Text(
                "33 spaces. The lit ones are open to everyone.",
                style = MaterialTheme.typography.bodyLarge,
                color = VioletPale.copy(alpha = hintAlpha),
                modifier = Modifier
                    .align(Alignment.BottomCenter)
                    .padding(bottom = 30.dp),
            )
        }
    }
}
