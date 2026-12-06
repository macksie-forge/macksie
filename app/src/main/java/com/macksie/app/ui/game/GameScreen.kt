package com.macksie.app.ui.game
import com.macksie.app.ui.theme.MacksieTextField
import com.macksie.app.ui.theme.MacksieButton
import com.macksie.app.ui.theme.MacksieSecondaryButton

import android.Manifest
import android.content.Context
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
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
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
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalLifecycleOwner
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.content.ContextCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import com.macksie.app.game.DwellTracker
import com.macksie.app.game.FieldFixSource
import com.macksie.app.game.Flower
import com.macksie.app.game.GameFix
import com.macksie.app.game.GameMine
import com.macksie.app.game.GameRepository
import com.macksie.app.game.RvView
import com.macksie.app.game.Stone
import com.macksie.app.game.StoneNear
import com.macksie.app.nav.GlyphServer
import com.macksie.app.nav.PackStore
import com.macksie.app.location.LocationController
import com.macksie.app.ui.nav.NavStyle
import com.macksie.app.ui.theme.GoldBright
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.Starlight
import com.macksie.app.ui.theme.TabletPanel
import com.macksie.app.ui.theme.VioletPale
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import org.maplibre.android.MapLibre
import org.maplibre.android.camera.CameraPosition
import org.maplibre.android.camera.CameraUpdateFactory
import org.maplibre.android.geometry.LatLng
import org.maplibre.android.maps.MapLibreMap
import org.maplibre.android.maps.MapView
import org.maplibre.android.maps.Style
import org.maplibre.android.style.layers.CircleLayer
import org.maplibre.android.style.layers.PropertyFactory
import org.maplibre.android.style.sources.GeoJsonSource
import org.maplibre.geojson.Feature
import org.maplibre.geojson.FeatureCollection
import org.maplibre.geojson.Point

/**
 * THE FIELD (space 23, ❖) — the GPS game (GPS-GAME.md): three
 * faces behind three buttons. STONES: waystones planted where
 * a member stands, opened by another hand within 33 paces.
 * MEET ME: the Rendezvous — a compass, a band of words, a
 * 33-minute window, no map and no pin. THE BLOOM: flowers
 * where three or more members have walked, and no one's road
 * anywhere. The Sentry's consent binds the whole room: with
 * the Sentry dark the room says so and offers the switch.
 */
@Composable
fun GameScreen(
    repository: GameRepository,
    locationController: LocationController,
    packStore: PackStore,
    onBack: () -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()

    var face by remember { mutableStateOf(FieldFace.STONES) }
    var mine by remember { mutableStateOf<GameMine?>(null) }
    var refused by remember { mutableStateOf<String?>(null) }
    var note by remember { mutableStateOf<String?>(null) }
    var gift by remember { mutableStateOf<Stone?>(null) }

    fun refreshMine() {
        scope.launch {
            runCatching { repository.mine() }
                .onSuccess { mine = it; refused = null }
                .onFailure { error ->
                    if (mine == null) refused = error.message ?: "The Field would not open."
                    else note = error.message
                }
        }
    }
    LaunchedEffect(Unit) { refreshMine() }

    // --- the sky -------------------------------------------------
    var hasPermission by remember {
        mutableStateOf(
            ContextCompat.checkSelfPermission(
                context, Manifest.permission.ACCESS_FINE_LOCATION,
            ) == PackageManager.PERMISSION_GRANTED,
        )
    }
    val permissionLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.RequestPermission(),
    ) { granted -> hasPermission = granted }
    LaunchedEffect(Unit) {
        if (!hasPermission) permissionLauncher.launch(Manifest.permission.ACCESS_FINE_LOCATION)
    }
    val fixSource = remember { FieldFixSource(context) }
    DisposableEffect(hasPermission) {
        if (hasPermission) fixSource.start()
        onDispose { fixSource.stop() }
    }
    val fix by fixSource.fix.collectAsState()
    val heading by fixSource.heading.collectAsState()

    // --- the map's pack ------------------------------------------
    var tiles by remember { mutableStateOf<java.io.File?>(null) }
    LaunchedEffect(Unit) {
        val packId = packStore.installedIds().firstOrNull()
        tiles = packId?.let { packStore.tilesFile(it) }?.takeIf { it.exists() }
    }

    // --- stones near ----------------------------------------------
    var near by remember { mutableStateOf<List<StoneNear>>(emptyList()) }
    var lastNearAt by remember { mutableStateOf<GameFix?>(null) }
    LaunchedEffect(fix, face, mine?.sharing) {
        val here = fix ?: return@LaunchedEffect
        if (face != FieldFace.STONES || mine?.sharing != true) return@LaunchedEffect
        val last = lastNearAt
        val moved = last == null ||
            com.macksie.app.game.GameMath.haversineM(last.lat, last.lon, here.lat, here.lon) > 25.0
        if (moved) {
            lastNearAt = here
            runCatching { repository.near(here.lat, here.lon, 10_000.0) }
                .onSuccess { near = it }
        }
    }

    // --- the Bloom --------------------------------------------------
    val prefs = remember {
        context.getSharedPreferences("macksie.field", Context.MODE_PRIVATE)
    }
    var bloomOn by remember { mutableStateOf(prefs.getBoolean("bloom", false)) }
    var flowers by remember { mutableStateOf<List<Flower>>(emptyList()) }
    var lastBloomCell by remember { mutableStateOf<Pair<Long, Long>?>(null) }
    LaunchedEffect(fix, bloomOn, mine?.sharing) {
        val here = fix ?: return@LaunchedEffect
        if (mine?.sharing == true) {
            runCatching { repository.bloomFlowers(here.lat, here.lon, 10_000.0) }
                .onSuccess { flowers = it }
        }
        if (!bloomOn || mine?.sharing != true) return@LaunchedEffect
        val cell = com.macksie.app.game.GameMath.cellOf(here.lat, here.lon)
        if (cell != lastBloomCell) {
            lastBloomCell = cell
            runCatching { repository.bloomContribute(here.lat, here.lon) }
        }
    }

    // --- the dwell ---------------------------------------------------
    val dwell = remember { DwellTracker() }
    LaunchedEffect(fix) { fix?.let { dwell.feed(it.lat, it.lon, System.currentTimeMillis()) } }
    var tick by remember { mutableStateOf(System.currentTimeMillis()) }
    LaunchedEffect(Unit) {
        while (true) {
            tick = System.currentTimeMillis()
            delay(1_000)
        }
    }

    // --- the rendezvous ------------------------------------------------
    var rv by remember { mutableStateOf<RvView?>(null) }
    fun refreshRv() {
        scope.launch {
            runCatching { repository.rendezvous() }
                .onSuccess { rv = it }
                .onFailure { note = it.message }
        }
    }
    LaunchedEffect(face) {
        if (face != FieldFace.MEET) return@LaunchedEffect
        while (true) {
            refreshRv()
            delay(5_000)
        }
    }
    val rvOpen = rv?.standing == "together"
    LaunchedEffect(rvOpen, fix) {
        if (!rvOpen) return@LaunchedEffect
        // One fix now, then the loop below keeps the steps coming.
        fix?.let { here -> runCatching { repository.rendezvousFix(here) } }
    }
    LaunchedEffect(rvOpen) {
        if (!rvOpen) return@LaunchedEffect
        while (true) {
            delay(10_000)
            val here = fix ?: continue
            runCatching { repository.rendezvousFix(here) }
        }
    }

    val sharingNow by locationController.sharingLive.collectAsState()
    LaunchedEffect(sharingNow) { if (sharingNow) refreshMine() }

    Column(modifier = Modifier.fillMaxSize().padding(16.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            MacksieSecondaryButton(onClick = onBack) { Text("‹ THE BUTTERFLY") }
            Text(
                "  ❖ THE FIELD",
                color = GoldPale,
                style = MaterialTheme.typography.titleLarge,
            )
        }
        Spacer(Modifier.height(10.dp))

        val refusal = refused
        val standing = mine
        when {
            refusal != null && standing == null -> {
                // The room's whole face is the refusal, in the
                // Core's own plain words (the family's law
                // speaks here).
                TabletPanel(modifier = Modifier.fillMaxWidth()) {
                    Text(
                        refusal,
                        color = Starlight,
                        modifier = Modifier.padding(16.dp),
                    )
                }
            }
            standing == null -> Text("Opening the Field…", color = VioletPale)
            !standing.sharing -> {
                TabletPanel(modifier = Modifier.fillMaxWidth()) {
                    Column(modifier = Modifier.padding(16.dp)) {
                        Text(
                            "The Field plays only while the Sentry is lit. " +
                                "Your place is shared with your invite circle only, " +
                                "the latest step only — and turning the Sentry off " +
                                "wipes even that.",
                            color = Starlight,
                        )
                        Spacer(Modifier.height(12.dp))
                        MacksieButton(onClick = {
                            scope.launch {
                                locationController.setSharing(true)
                                refreshMine()
                            }
                        }) {
                            Text("LIGHT THE SENTRY")
                        }
                    }
                }
            }
            else -> {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    for ((which, label) in listOf(
                        FieldFace.STONES to "STONES",
                        FieldFace.MEET to "MEET ME",
                        FieldFace.BLOOM to "THE BLOOM",
                    )) {
                        if (which == face) {
                            MacksieButton(onClick = { face = which }) { Text(label) }
                        } else {
                            MacksieSecondaryButton(onClick = { face = which }) { Text(label) }
                        }
                    }
                }
                note?.let { message ->
                    Text(
                        message,
                        color = GoldBright,
                        style = MaterialTheme.typography.bodySmall,
                        modifier = Modifier.padding(top = 8.dp),
                    )
                }
                Spacer(Modifier.height(10.dp))
                when (face) {
                    FieldFace.STONES -> StonesFace(
                        mine = standing,
                        near = near,
                        tiles = tiles,
                        flowers = flowers,
                        fix = fix,
                        dwell = dwell,
                        nowMillis = tick,
                        gift = gift,
                        onGiftClose = { gift = null },
                        onPlant = { kind, words ->
                            val here = fix
                            if (here == null) {
                                note = "Waiting for the sky to find you…"
                            } else {
                                scope.launch {
                                    runCatching {
                                        repository.plant(
                                            kind, words, here,
                                            dwell.dwellSeconds(System.currentTimeMillis()),
                                        )
                                    }.onSuccess {
                                        note = "Your stone stands. It fades in 33 days if no hand opens it."
                                        refreshMine()
                                    }.onFailure { note = it.message }
                                }
                            }
                        },
                        onOpen = { stone ->
                            val here = fix
                            if (here == null) {
                                note = "Waiting for the sky to find you…"
                            } else {
                                scope.launch {
                                    runCatching { repository.open(stone.id, here) }
                                        .onSuccess { opened ->
                                            gift = opened
                                            refreshMine()
                                        }
                                        .onFailure { note = it.message }
                                }
                            }
                        },
                    )
                    FieldFace.MEET -> MeetFace(
                        mine = standing,
                        rv = rv,
                        heading = heading,
                        onAsk = { name ->
                            scope.launch {
                                runCatching { repository.rendezvousAsk(name) }
                                    .onSuccess { refreshRv() }
                                    .onFailure { note = it.message }
                            }
                        },
                        onAnswer = { yes ->
                            scope.launch {
                                runCatching { repository.rendezvousAnswer(yes) }
                                    .onSuccess { refreshRv() }
                                    .onFailure { note = it.message }
                            }
                        },
                        onLeave = {
                            scope.launch {
                                runCatching { repository.rendezvousLeave() }
                                    .onSuccess { refreshRv() }
                                    .onFailure { note = it.message }
                            }
                        },
                        onDone = { rv = null; refreshRv() },
                    )
                    FieldFace.BLOOM -> BloomFace(
                        tiles = tiles,
                        flowers = flowers,
                        fix = fix,
                        bloomOn = bloomOn,
                        onBloomChange = { on ->
                            bloomOn = on
                            prefs.edit().putBoolean("bloom", on).apply()
                        },
                    )
                }
            }
        }
    }
}

private enum class FieldFace { STONES, MEET, BLOOM }

/** The kind signs (GPS-GAME.md §3): time ⧗, talent ✦, treasure ●. */
private fun kindSign(kind: String): String = when (kind) {
    "time" -> "⧗"
    "talent" -> "✦"
    else -> "●"
}

private fun kindWord(kind: String): String = when (kind) {
    "time" -> "TIME"
    "talent" -> "TALENT"
    else -> "TREASURE"
}

private fun ageWords(unixSeconds: Long): String {
    val age = (System.currentTimeMillis() / 1000L - unixSeconds).coerceAtLeast(0L)
    return when {
        age < 90 -> "just now"
        age < 3_600 -> "${age / 60} minutes ago"
        age < 86_400 -> "${age / 3_600} hours ago"
        else -> "${age / 86_400} days ago"
    }
}

private fun distanceWords(meters: Double): String = when {
    meters < 100 -> "${meters.toInt()} paces away"
    meters < 1_000 -> "${(meters / 10).toInt() * 10} paces away"
    else -> "${(meters / 100).toInt() / 10.0} km away"
}


@Composable
private fun StonesFace(
    mine: GameMine,
    near: List<StoneNear>,
    tiles: java.io.File?,
    flowers: List<Flower>,
    fix: GameFix?,
    dwell: DwellTracker,
    nowMillis: Long,
    gift: Stone?,
    onGiftClose: () -> Unit,
    onPlant: (String, String) -> Unit,
    onOpen: (StoneNear) -> Unit,
) {
    var kind by remember { mutableStateOf<String?>(null) }
    var words by remember { mutableStateOf("") }
    Column(
        modifier = Modifier.fillMaxSize().verticalScroll(rememberScrollState()),
    ) {
        // The pouch: three pips, filled as stones stand.
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text("YOUR POUCH  ", color = GoldPale)
            for (slot in 0 until 3) {
                Text(
                    if (slot < mine.pouch) "● " else "○ ",
                    color = GoldBright,
                    fontSize = 20.sp,
                )
            }
            Text("  ${mine.pouch} of 3 standing", color = VioletPale)
        }
        Spacer(Modifier.height(10.dp))

        gift?.let { opened ->
            TabletPanel(modifier = Modifier.fillMaxWidth()) {
                Column(modifier = Modifier.padding(16.dp)) {
                    Text(
                        "${kindSign(opened.kind)} A GIFT OF ${kindWord(opened.kind)}",
                        color = GoldPale,
                        style = MaterialTheme.typography.titleMedium,
                    )
                    Spacer(Modifier.height(6.dp))
                    Text(opened.note, color = Starlight)
                    Spacer(Modifier.height(6.dp))
                    Text("— planted by ${opened.planter}", color = VioletPale)
                    Spacer(Modifier.height(10.dp))
                    MacksieButton(onClick = onGiftClose) { Text("CARRY IT WITH ME") }
                }
            }
            Spacer(Modifier.height(12.dp))
        }

        if (tiles != null) {
            FieldMap(
                tiles = tiles,
                near = near,
                flowers = flowers,
                fix = fix,
                modifier = Modifier.fillMaxWidth().height(240.dp),
            )
            Spacer(Modifier.height(10.dp))
        }

        if (near.isEmpty()) {
            Text(
                "No stones stand near. Walk, and stand somewhere a while — " +
                    "a stone of your own may be the first.",
                color = VioletPale,
            )
        } else {
            Text("STONES NEAR", color = GoldPale)
            for (stone in near) {
                TabletPanel(
                    modifier = Modifier.fillMaxWidth().padding(top = 8.dp),
                ) {
                    Column(modifier = Modifier.padding(12.dp)) {
                        Text(
                            "${kindSign(stone.kind)} ${kindWord(stone.kind)}",
                            color = Starlight,
                        )
                        Text(
                            "${distanceWords(stone.distanceM)} · planted ${ageWords(stone.plantedAt)}",
                            color = VioletPale,
                            style = MaterialTheme.typography.bodySmall,
                        )
                        if (stone.distanceM <= 33.0) {
                            Spacer(Modifier.height(8.dp))
                            MacksieButton(onClick = { onOpen(stone) }) { Text("OPEN THE GIFT") }
                        }
                    }
                }
            }
        }
        Spacer(Modifier.height(16.dp))

        // Planting: the dwell ring first, then the gift's shape.
        Text("PLANT A STONE", color = GoldPale)
        if (fix == null) {
            Text("Waiting for the sky to find you…", color = VioletPale)
        } else if (!dwell.standing) {
            val seconds = dwell.dwellSeconds(nowMillis)
            Text(
                "Stand here a little longer — $seconds of 180 breaths.",
                color = Starlight,
                modifier = Modifier.padding(top = 6.dp),
            )
            LinearProgressIndicator(
                progress = dwell.progress(nowMillis),
                modifier = Modifier.fillMaxWidth().padding(top = 8.dp),
            )
        } else if (mine.pouch >= 3) {
            Text(
                "Your pouch is full. A stone must be opened, or fade, before another stands.",
                color = Starlight,
                modifier = Modifier.padding(top = 6.dp),
            )
        } else {
            Row(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                modifier = Modifier.padding(top = 8.dp),
            ) {
                for ((value, label) in listOf(
                    "time" to "⧗ TIME",
                    "talent" to "✦ TALENT",
                    "treasure" to "● TREASURE",
                )) {
                    if (kind == value) {
                        MacksieButton(onClick = { kind = value }) { Text(label) }
                    } else {
                        MacksieSecondaryButton(onClick = { kind = value }) { Text(label) }
                    }
                }
            }
            MacksieTextField(singleLine = false,
                value = words,
                onValueChange = { if (it.length <= 600) words = it },
                label = "The gift, in your words",
                modifier = Modifier.fillMaxWidth().padding(top = 10.dp),
                minLines = 2,
            )
            MacksieButton(
                onClick = { kind?.let { chosen -> onPlant(chosen, words); words = ""; kind = null } },
                enabled = kind != null && words.isNotBlank(),
                modifier = Modifier.padding(top = 10.dp),
            ) { Text("PLANT THE STONE") }
        }

        if (mine.planted.isNotEmpty()) {
            Spacer(Modifier.height(16.dp))
            Text("STONES YOU PLANTED", color = GoldPale)
            for (stone in mine.planted) {
                Text(
                    "${kindSign(stone.kind)} ${kindWord(stone.kind)} — ${stone.state}" +
                        " · planted ${ageWords(stone.plantedAt)}",
                    color = VioletPale,
                    style = MaterialTheme.typography.bodySmall,
                    modifier = Modifier.padding(top = 4.dp),
                )
            }
        }
        if (mine.received.isNotEmpty()) {
            Spacer(Modifier.height(16.dp))
            Text("GIFTS YOU CARRY", color = GoldPale)
            for (stone in mine.received) {
                TabletPanel(
                    modifier = Modifier.fillMaxWidth().padding(top = 8.dp),
                ) {
                    Column(modifier = Modifier.padding(12.dp)) {
                        Text(
                            "${kindSign(stone.kind)} ${kindWord(stone.kind)} — from ${stone.planter}",
                            color = Starlight,
                        )
                        Text(stone.note, color = VioletPale)
                    }
                }
            }
        }
        Spacer(Modifier.height(24.dp))
    }
}

@Composable
private fun MeetFace(
    mine: GameMine,
    rv: RvView?,
    heading: Float?,
    onAsk: (String) -> Unit,
    onAnswer: (Boolean) -> Unit,
    onLeave: () -> Unit,
    onDone: () -> Unit,
) {
    val nowSeconds = System.currentTimeMillis() / 1000L
    val partnerName = rv?.partner ?: "Your partner"
    fun minutesLeft(until: Long?): String =
        if (until == null) "" else "${((until - nowSeconds).coerceAtLeast(0) + 59) / 60}"
    Column(
        modifier = Modifier.fillMaxSize().verticalScroll(rememberScrollState()),
    ) {
        when {
            rv == null -> Text("Asking the Field…", color = VioletPale)
            rv.standing == "none" && rv.ended != null -> {
                Text(
                    when (rv.ended) {
                        "left" -> "The meeting ended — the other side stepped out."
                        "window" -> "The window closed."
                        else -> "The meeting ended."
                    },
                    color = Starlight,
                )
                Text(
                    "Nothing of it is kept. There is no record of where either of you walked.",
                    color = VioletPale,
                    style = MaterialTheme.typography.bodySmall,
                )
                Spacer(Modifier.height(12.dp))
                MacksieButton(onClick = onDone) { Text("BACK TO THE FIELD") }
            }
            rv.standing == "none" -> {
                Text(
                    "The Rendezvous is played with your invite circle and your bond — " +
                        "never a stranger, never a pin on a map. You see a needle and " +
                        "a band of words; when either of you steps out, it is wiped whole.",
                    color = Starlight,
                )
                Spacer(Modifier.height(12.dp))
                if (mine.partners.isEmpty()) {
                    Text(
                        "No one stands in your circle yet. The Rendezvous wakes " +
                            "with your first invite.",
                        color = VioletPale,
                    )
                } else {
                    for (partner in mine.partners) {
                        MacksieButton(
                            onClick = { onAsk(partner) },
                            modifier = Modifier.fillMaxWidth().padding(top = 8.dp),
                        ) {
                            Text("MEET ${partner.uppercase()}")
                        }
                    }
                }
            }
            rv.standing == "asked_out" -> {
                Text(
                    "You asked $partnerName. The ask fades on its own — " +
                        "a little under ${minutesLeft(rv.expiresAt)} minutes left.",
                    color = Starlight,
                )
                Spacer(Modifier.height(12.dp))
                MacksieSecondaryButton(onClick = onLeave) { Text("TAKE THE ASK BACK") }
            }
            rv.standing == "asked_in" -> {
                Text(
                    "$partnerName asks to meet in the fog. No map, no pin — " +
                        "a needle and a band of words, for 33 minutes.",
                    color = Starlight,
                )
                Spacer(Modifier.height(12.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    MacksieButton(onClick = { onAnswer(true) }) { Text("YES — MEET") }
                    MacksieSecondaryButton(onClick = { onAnswer(false) }) { Text("NO") }
                }
            }
            rv.standing == "together" -> {
                val compass = rv.compass
                Column(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    if (compass?.bearingDeg != null) {
                        val rotation = (compass.bearingDeg - (heading?.toDouble() ?: 0.0)).toFloat()
                        Text(
                            "▲",
                            color = GoldBright,
                            fontSize = 110.sp,
                            modifier = Modifier.rotate(rotation),
                        )
                        Text(
                            compass.band.uppercase(),
                            color = GoldPale,
                            style = MaterialTheme.typography.titleLarge,
                        )
                        compass.distanceM?.let { meters ->
                            Text("about $meters paces", color = Starlight)
                        }
                    } else {
                        Text(
                            "Waiting — no fresh step from $partnerName yet.",
                            color = Starlight,
                        )
                    }
                    Spacer(Modifier.height(8.dp))
                    Text(
                        "${minutesLeft(rv.endsAt ?: rv.expiresAt)} minutes left in the window",
                        color = VioletPale,
                    )
                    Spacer(Modifier.height(14.dp))
                    MacksieSecondaryButton(onClick = onLeave) { Text("STEP OUT") }
                }
            }
            else -> Text("The fog is unclear. Step back and try again.", color = VioletPale)
        }
    }
}

@Composable
private fun BloomFace(
    tiles: java.io.File?,
    flowers: List<Flower>,
    fix: GameFix?,
    bloomOn: Boolean,
    onBloomChange: (Boolean) -> Unit,
) {
    Column(
        modifier = Modifier.fillMaxSize().verticalScroll(rememberScrollState()),
    ) {
        Text(
            "A flower stands where three or more members have walked within 33 days. " +
                "It never says who. It keeps no one's road — the flower is all that remains.",
            color = Starlight,
        )
        Spacer(Modifier.height(12.dp))
        Row(verticalAlignment = Alignment.CenterVertically) {
            Switch(checked = bloomOn, onCheckedChange = onBloomChange)
            Text(
                "  Walk for the Bloom",
                color = if (bloomOn) GoldBright else VioletPale,
            )
        }
        Text(
            "Your steps count toward flowers only while this stands on and the Sentry is lit. " +
                "What leaves this phone is a token for the square of ground — never your name, " +
                "never your path.",
            color = VioletPale,
            style = MaterialTheme.typography.bodySmall,
        )
        Spacer(Modifier.height(14.dp))
        if (tiles != null) {
            FieldMap(
                tiles = tiles,
                near = emptyList(),
                flowers = flowers,
                fix = fix,
                modifier = Modifier.fillMaxWidth().height(300.dp),
            )
        } else {
            Text(
                if (flowers.isEmpty()) {
                    "No flowers stand near — or no map pack stands on this phone to draw them on."
                } else {
                    "${flowers.size} flowers stand within a walk of here."
                },
                color = VioletPale,
            )
        }
    }
}

/** The Field's map: the pack's tiles, gold stones, violet
 *  flowers, and the member's own step — the Road's glass,
 *  borrowed whole (NavStyle, the bundled glyphs). */
@Composable
private fun FieldMap(
    tiles: java.io.File,
    near: List<StoneNear>,
    flowers: List<Flower>,
    fix: GameFix?,
    modifier: Modifier = Modifier,
) {
    val context = LocalContext.current
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    val mapView = remember {
        MapLibre.getInstance(context.applicationContext)
        MapView(context)
    }
    var map by remember { mutableStateOf<MapLibreMap?>(null) }
    var styleReady by remember { mutableStateOf(0) }
    var centred by remember { mutableStateOf(false) }

    val glyphServer = remember { GlyphServer(context.applicationContext) }
    val glyphsUrl = remember { glyphServer.start() }
    DisposableEffect(glyphServer) { onDispose { glyphServer.stop() } }

    DisposableEffect(lifecycle, mapView) {
        val observer = LifecycleEventObserver { _, event ->
            when (event) {
                Lifecycle.Event.ON_START -> mapView.onStart()
                Lifecycle.Event.ON_RESUME -> mapView.onResume()
                Lifecycle.Event.ON_PAUSE -> mapView.onPause()
                Lifecycle.Event.ON_STOP -> mapView.onStop()
                Lifecycle.Event.ON_DESTROY -> mapView.onDestroy()
                else -> Unit
            }
        }
        lifecycle.addObserver(observer)
        onDispose {
            lifecycle.removeObserver(observer)
            runCatching { mapView.onDestroy() }
        }
    }

    AndroidView(
        factory = {
            mapView.apply {
                onCreate(null)
                getMapAsync { loaded ->
                    map = loaded
                    loaded.setStyle(Style.Builder().fromJson(NavStyle.styleJson(tiles, glyphsUrl))) { style ->
                        style.addSource(GeoJsonSource(FIELD_STONES_SOURCE))
                        style.addLayer(
                            CircleLayer(FIELD_STONES_LAYER, FIELD_STONES_SOURCE)
                                .withProperties(
                                    PropertyFactory.circleColor("#FFC98A"),
                                    PropertyFactory.circleRadius(8f),
                                    PropertyFactory.circleStrokeColor("#0E1220"),
                                    PropertyFactory.circleStrokeWidth(2f),
                                ),
                        )
                        style.addSource(GeoJsonSource(FIELD_FLOWERS_SOURCE))
                        style.addLayer(
                            CircleLayer(FIELD_FLOWERS_LAYER, FIELD_FLOWERS_SOURCE)
                                .withProperties(
                                    PropertyFactory.circleColor("#B79CFF"),
                                    PropertyFactory.circleRadius(7f),
                                    PropertyFactory.circleStrokeColor("#F7F5FF"),
                                    PropertyFactory.circleStrokeWidth(1.5f),
                                ),
                        )
                        style.addSource(GeoJsonSource(FIELD_ME_SOURCE))
                        style.addLayer(
                            CircleLayer(FIELD_ME_LAYER, FIELD_ME_SOURCE)
                                .withProperties(
                                    PropertyFactory.circleColor("#F7F5FF"),
                                    PropertyFactory.circleRadius(6f),
                                    PropertyFactory.circleStrokeColor("#FFC98A"),
                                    PropertyFactory.circleStrokeWidth(2f),
                                ),
                        )
                        styleReady++
                    }
                }
            }
        },
        modifier = modifier,
    )

    LaunchedEffect(styleReady, near, flowers, fix) {
        val loaded = map ?: return@LaunchedEffect
        if (styleReady == 0) return@LaunchedEffect
        val style = loaded.style ?: return@LaunchedEffect
        style.getSourceAs<GeoJsonSource>(FIELD_STONES_SOURCE)?.setGeoJson(
            FeatureCollection.fromFeatures(
                near.map { Feature.fromGeometry(Point.fromLngLat(it.lon, it.lat)) },
            ),
        )
        style.getSourceAs<GeoJsonSource>(FIELD_FLOWERS_SOURCE)?.setGeoJson(
            FeatureCollection.fromFeatures(
                flowers.map { Feature.fromGeometry(Point.fromLngLat(it.lon, it.lat)) },
            ),
        )
        style.getSourceAs<GeoJsonSource>(FIELD_ME_SOURCE)?.setGeoJson(
            FeatureCollection.fromFeatures(
                listOfNotNull(
                    fix?.let { Feature.fromGeometry(Point.fromLngLat(it.lon, it.lat)) },
                ),
            ),
        )
        if (!centred && fix != null) {
            centred = true
            loaded.animateCamera(
                CameraUpdateFactory.newCameraPosition(
                    CameraPosition.Builder()
                        .target(LatLng(fix.lat, fix.lon))
                        .zoom(15.0)
                        .build(),
                ),
            )
        }
    }
}

private const val FIELD_STONES_SOURCE = "field-stones"
private const val FIELD_STONES_LAYER = "field-stones-layer"
private const val FIELD_FLOWERS_SOURCE = "field-flowers"
private const val FIELD_FLOWERS_LAYER = "field-flowers-layer"
private const val FIELD_ME_SOURCE = "field-me"
private const val FIELD_ME_LAYER = "field-me-layer"
