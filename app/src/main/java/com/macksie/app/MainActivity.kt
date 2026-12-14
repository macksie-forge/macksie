package com.macksie.app
import com.macksie.app.ui.theme.MacksieButton
import com.macksie.app.ui.theme.MacksieTextButton

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.macksie.app.seeds.EntryState
import com.macksie.app.ui.activation.ActivationScreen
import com.macksie.app.joining.FirstCommentState
import com.macksie.app.ui.antechamber.AntechamberScreen
import com.macksie.app.ui.antechamber.FirstCommentScreen
import com.macksie.app.ui.butterfly.ButterflyHomeScreen
import com.macksie.app.ui.opening.OpeningCeremony
import com.macksie.app.ui.openworld.OpenGridScreen
import com.macksie.app.ui.theme.CosmicField
import com.macksie.app.ui.theme.GoldBright
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.MacksieTheme

class MainActivity : ComponentActivity() {

    companion object {
        /** A notification's road into the house (run 7): the
         *  reminder notifications carry EXTRA_OPEN=OPEN_PLANNER,
         *  and the butterfly opens MY LISTS for it. */
        const val EXTRA_OPEN = "com.macksie.app.extra.OPEN"
        const val OPEN_PLANNER = "planner"
    }

    /** The widget host's listening follows the activity's own
     *  standing (the AppWidgetHost contract): listening while the
     *  home stands in front, silent while it does not. */
    private var widgetHostManager: com.macksie.app.launcher.WidgetHostManager? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        val app = application as MacksieApp
        noteOpenRequest(intent, app)
        notePass(intent, app)
        val manager = com.macksie.app.launcher.WidgetHostManager(this)
        widgetHostManager = manager
        app.widgetHostManager = manager
        setContent {
            MacksieTheme {
                CosmicField(modifier = Modifier.fillMaxSize()) {
                    MacksieRoot(app)
                }
            }
        }
    }

    override fun onStart() {
        super.onStart()
        runCatching { widgetHostManager?.host?.startListening() }
    }

    override fun onStop() {
        runCatching { widgetHostManager?.host?.stopListening() }
        super.onStop()
    }

    /**
     * Launcher mode (Slice B): a HOME press on the standing home
     * app arrives here (singleTask). Raise the pulse; the grid
     * screens fold their open rooms back to the butterfly, so
     * HOME always lands on the grid itself. A plain launcher-icon
     * re-entry carries no HOME category and changes nothing.
     */
    override fun onNewIntent(intent: android.content.Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        if (intent.categories?.contains(android.content.Intent.CATEGORY_HOME) == true) {
            val app = application as MacksieApp
            app.homePulse.value += 1
        }
        noteOpenRequest(intent, application as MacksieApp)
        notePass(intent, application as MacksieApp)
    }

    /**
     * A pass handed to the phone: a `.macksie-pass` file opened with
     * Macksie, or a `macksie://pass#…` link. Read here, offered by
     * the root; nothing is spent until the person says Open.
     */
    private fun notePass(intent: android.content.Intent?, app: MacksieApp) {
        val uri = intent?.takeIf { it.action == android.content.Intent.ACTION_VIEW }?.data ?: return
        val text = try {
            if (uri.scheme == "content" || uri.scheme == "file") {
                contentResolver.openInputStream(uri)?.use { stream ->
                    val buffer = java.io.ByteArrayOutputStream()
                    val chunk = ByteArray(1024)
                    while (buffer.size() <= com.macksie.app.auth.Pass.MAX_BYTES) {
                        val n = stream.read(chunk)
                        if (n < 0) break
                        buffer.write(chunk, 0, n)
                    }
                    // Too big to be a pass: not read at all.
                    if (buffer.size() > com.macksie.app.auth.Pass.MAX_BYTES) "" else buffer.toString(Charsets.UTF_8.name())
                }
            } else {
                uri.toString()
            }
        } catch (e: Exception) {
            null
        }
        // Handled once: a rotated or re-created activity must not offer it again.
        intent.data = null
        try {
            app.pendingPass.value = com.macksie.app.auth.Pass.parse(text)
        } catch (e: com.macksie.app.auth.Pass.NotRead) {
            app.passNotice.value = e.message
        }
    }

    private fun noteOpenRequest(intent: android.content.Intent?, app: MacksieApp) {
        if (intent?.getStringExtra(EXTRA_OPEN) == OPEN_PLANNER) {
            app.plannerPulse.value += 1
        }
    }
}

/**
 * The navigation model (APP-OPEN-WORLD.md): the butterfly grid is
 * the world, present from the first frame. No session -> the open
 * grid in its stranger state (public rooms lit, member rooms
 * knocking, the centre asleep); a session -> the entry gate;
 * entered -> the butterfly, lit. Being logged out is a state of
 * the grid, not a wall in front of it.
 *
 * The opening ceremony (APP-OPENING-AND-LAUNCHER.md §3) still
 * stands in front of the stranger's first entry: Dù flies, the
 * grid assembles — and now she lands on the open grid itself,
 * where the visitor may wander before ever knocking. A session's
 * road keeps its blink over the grid. A cold start asks the
 * session manager for the current session once — its own
 * documented contract — so a stored session is restored into the
 * flow. The door, activation, and login logic are unchanged; the
 * door has simply become space 33's sheet.
 */
@Composable
private fun MacksieRoot(app: MacksieApp) {
    val session by app.sessionManager.session.collectAsState()
    LaunchedEffect(Unit) {
        runCatching { app.sessionManager.current() }
    }
    val current = session
    // A pass opened while signed in cannot be used: say so, once.
    val pending by app.pendingPass.collectAsState()
    val context = androidx.compose.ui.platform.LocalContext.current
    LaunchedEffect(current != null, pending != null) {
        if (current != null && pending != null) {
            app.pendingPass.value = null
            android.widget.Toast.makeText(
                context, "You are signed in. Sign out first to open a pass.", android.widget.Toast.LENGTH_LONG,
            ).show()
        }
    }
    val notice by app.passNotice.collectAsState()
    LaunchedEffect(notice) {
        notice?.let {
            android.widget.Toast.makeText(context, it, android.widget.Toast.LENGTH_LONG).show()
            app.passNotice.value = null
        }
    }
    Box(modifier = Modifier.fillMaxSize()) {
        if (current == null) {
            OpenWorldRoot(app)
        } else {
            Box(modifier = Modifier.fillMaxSize()) {
                EntryGate(app, member = current.accountName)
                var openingSeen by remember { mutableStateOf(false) }
                if (!openingSeen) {
                    OpeningCeremony(
                        loggedIn = true,
                        modifier = Modifier.fillMaxSize(),
                        onFinished = { openingSeen = true },
                    )
                }
            }
        }
        // The player's dock stands at the foot of every road —
        // porch and butterfly alike — whenever something plays
        // (completion item (b)); silent, it is simply not there.
        com.macksie.app.ui.player.PlayerDock(
            host = app.playerHost,
            modifier = Modifier.align(androidx.compose.ui.Alignment.BottomCenter),
        )
        // The butterfly, always there (STEP 2, founder feedback
        // 2026-12-01): one small canonical mark in the chrome of
        // every road this root assembles — porch, gate, and grid —
        // and touching it raises the home pulse, folding every open
        // room back to the member's butterfly, the same road a HOME
        // press takes.
        com.macksie.app.ui.butterfly.ButterflyAnchor(
            onClick = { app.homePulse.value += 1 },
            modifier = Modifier
                .align(androidx.compose.ui.Alignment.TopEnd)
                .padding(top = 10.dp, end = 12.dp),
        )
    }
}

/**
 * The stranger's road: the ceremony in the open grid's own frame
 * (the same chrome, the same rect the standing grid will occupy),
 * then the open grid itself — so the assembled butterfly lands
 * seamlessly on the standing one. The member door, when knocked
 * for, is a sheet over the porch — the ActivationScreen untouched,
 * with a way back to the grid standing in its corner.
 */
@Composable
private fun OpenWorldRoot(app: MacksieApp) {
    var ceremonyDone by remember { mutableStateOf(false) }
    var doorOpen by remember { mutableStateOf(false) }
    var joinOpen by remember { mutableStateOf(false) }
    // An opened pass (file or link): offered first, then the door
    // starts at the password with the seat already named.
    val pass by app.pendingPass.collectAsState()
    var openedTicket by remember { mutableStateOf<com.macksie.app.auth.ActivationTicket?>(null) }
    val offered = pass
    if (openedTicket != null) {
        Box(modifier = Modifier.fillMaxSize()) {
            ActivationScreen(openedTicket = openedTicket)
        }
        return
    }
    if (offered != null) {
        com.macksie.app.ui.activation.OfferPassScreen(
            pass = offered,
            auth = app.authRepository,
            onOpened = { ticket ->
                app.pendingPass.value = null
                openedTicket = ticket
            },
            onCancel = { app.pendingPass.value = null },
        )
        return
    }
    if (doorOpen && joinOpen) {
        com.macksie.app.ui.devices.DeviceJoinScreen(onBack = { joinOpen = false })
        return
    }
    if (doorOpen) {
        // One screen, no scrolling (the fit law): the way back on
        // top, the door in the middle, the join road beneath it.
        Column(modifier = Modifier.fillMaxSize().padding(vertical = 8.dp)) {
            Row(modifier = Modifier.fillMaxWidth().padding(horizontal = 8.dp)) {
                MacksieTextButton(onClick = { doorOpen = false }) { Text("\u2190 Back") }
            }
            Box(modifier = Modifier.weight(1f).fillMaxWidth()) {
                ActivationScreen()
            }
            // LOG IN ONCE (item (g)): beside the activation door
            // stands the join road — this device asks, a device
            // already inside says YES to its code.
            MacksieTextButton(
                onClick = { joinOpen = true },
                modifier = Modifier.align(androidx.compose.ui.Alignment.CenterHorizontally),
            ) { Text("Already a member? Add this phone") }
        }
        return
    }
    if (!ceremonyDone) {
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
                Text("✿", style = MaterialTheme.typography.titleMedium, color = GoldBright)
            }
            Spacer(Modifier.height(16.dp))
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .weight(1f),
            ) {
                OpeningCeremony(
                    loggedIn = false,
                    modifier = Modifier.fillMaxSize(),
                    onFinished = { ceremonyDone = true },
                )
            }
        }
    } else {
        OpenGridScreen(
            repository = app.entranceRepository,
            trollRepository = app.trollRepository,
            onOpenDoor = { doorOpen = true },
            homePulse = app.homePulse,
        )
    }
}

@Composable
private fun EntryGate(app: MacksieApp, member: String) {
    var gate by remember(member) { mutableStateOf<EntryState?>(null) }
    LaunchedEffect(member) {
        gate = runCatching { app.seedsRepository.entryState() }
            .getOrDefault(EntryState.UNKNOWN)
    }
    when (gate) {
        null -> Box(modifier = Modifier.fillMaxSize()) { }
        EntryState.SEEDED -> AntechamberScreen(
            onEntered = { gate = EntryState.ENTERED },
        )
        else -> {
            // The first-comment step (Run #10, Lane C): past the
            // door, a member the Core marked at activation stands
            // this one step before the butterfly — no skip on the
            // face, completed by speaking. A member with no record
            // (everyone who joined before this run) reads
            // required = false and passes straight through, and a
            // step that cannot be read never traps anyone here.
            var firstStep by remember(member) { mutableStateOf<FirstCommentState?>(null) }
            var firstChecked by remember(member) { mutableStateOf(false) }
            LaunchedEffect(member) {
                firstStep = runCatching { app.joiningRepository.firstCommentState() }.getOrNull()
                firstChecked = true
            }
            when {
                !firstChecked -> Box(modifier = Modifier.fillMaxSize()) { }
                firstStep?.required == true && firstStep?.ready == true -> FirstCommentScreen(
                    onDone = { firstStep = firstStep?.copy(required = false, done = true) },
                )
                else -> ButterflyHomeScreen()
            }
        }
    }
}
