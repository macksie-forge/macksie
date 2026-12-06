package com.macksie.app.ui.nav
import com.macksie.app.ui.theme.MacksieTextField
import com.macksie.app.ui.theme.MacksieButton
import com.macksie.app.ui.theme.MacksieTextButton
import com.macksie.app.ui.theme.MacksieSecondaryButton

import android.Manifest
import android.content.Context
import android.content.pm.PackageManager
import android.location.Location
import android.location.LocationListener
import android.location.LocationManager
import android.os.Looper
import android.speech.tts.TextToSpeech
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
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
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalLifecycleOwner
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.content.ContextCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import com.macksie.app.MacksieApp
import com.macksie.app.nav.GeoPoint
import com.macksie.app.nav.NavMath
import com.macksie.app.nav.NavRoute
import com.macksie.app.nav.PackInfo
import com.macksie.app.nav.PlaceHit
import com.macksie.app.nav.PlaceIndex
import com.macksie.app.nav.Probe
import com.macksie.app.nav.RegionRequest
import com.macksie.app.nav.RoadRouter
import com.macksie.app.nav.TrafficSegment
import com.macksie.app.ui.theme.GoldBright
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.IndigoDeep
import com.macksie.app.ui.theme.Starlight
import com.macksie.app.ui.theme.TabletPanel
import com.macksie.app.ui.theme.VioletPale
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.maplibre.android.MapLibre
import org.maplibre.android.camera.CameraPosition
import org.maplibre.android.camera.CameraUpdateFactory
import org.maplibre.android.geometry.LatLng
import org.maplibre.android.geometry.LatLngBounds
import org.maplibre.android.maps.MapLibreMap
import org.maplibre.android.maps.MapView
import org.maplibre.android.maps.Style
import org.maplibre.android.style.layers.CircleLayer
import org.maplibre.android.style.layers.LineLayer
import org.maplibre.android.style.layers.Property
import org.maplibre.android.style.layers.PropertyFactory
import org.maplibre.android.style.sources.GeoJsonSource
import org.maplibre.geojson.Feature
import org.maplibre.geojson.FeatureCollection
import org.maplibre.geojson.LineString
import org.maplibre.geojson.Point
import java.io.File
import java.security.MessageDigest
import java.util.Locale
import kotlin.math.roundToInt

/** One live fix from the sky, in the road's tongue. */

/**
 * THE ROAD (space 28) — full navigation from the member's own
 * region packs: a real map on the pack's vector tiles, search
 * over the pack's index, routing by GraphHopper on this very
 * phone, spoken guidance, and — only at the driver's own
 * switch — anonymous traffic probes that teach the road its
 * own speed. Nothing here needs signal after the pack lands;
 * nothing here shares the driver with anyone.
 */
@Composable
fun NavScreen(onBack: () -> Unit, familyMode: Boolean = false) {
    val context = LocalContext.current
    val app = remember { context.applicationContext as MacksieApp }
    val repository = app.navRepository
    val packStore = app.navPackStore
    val scope = rememberCoroutineScope()

    val prefs = remember {
        context.getSharedPreferences("macksie.nav", Context.MODE_PRIVATE)
    }
    var trafficAsked by remember { mutableStateOf(prefs.getBoolean("traffic.asked", false)) }
    var trafficOn by remember { mutableStateOf(prefs.getBoolean("traffic.on", false)) }
    var trafficAskOpen by remember { mutableStateOf(false) }

    var phase by remember { mutableStateOf(RoadPhaseMirror.SHELF) }
    var shelf by remember { mutableStateOf<List<PackInfo>>(emptyList()) }
    var shelfNote by remember { mutableStateOf<String?>(null) }
    var installed by remember { mutableStateOf(packStore.installedIds()) }
    var downloads by remember { mutableStateOf<Map<String, Pair<Long, Long>>>(emptyMap()) }
    var activePack by remember { mutableStateOf<String?>(null) }
    var placeIndex by remember { mutableStateOf<PlaceIndex?>(null) }
    var router by remember { mutableStateOf<RoadRouter?>(null) }
    var note by remember { mutableStateOf<String?>(null) }

    // --- the bench: this member's region asks ------------------
    var myRequests by remember { mutableStateOf<List<RegionRequest>>(emptyList()) }
    var askRegion by remember { mutableStateOf("") }
    var askNote by remember { mutableStateOf("") }
    var askWord by remember { mutableStateOf<String?>(null) }

    fun refreshRequests() {
        scope.launch {
            runCatching { repository.requests() }
                .onSuccess { requests -> myRequests = requests }
        }
    }

    fun refreshShelf() {
        scope.launch {
            runCatching { repository.packs() }
                .onSuccess { packs ->
                    shelf = packs
                    shelfNote = if (packs.isEmpty()) {
                        "The node's shelf is empty — no region has been built yet."
                    } else null
                }
                .onFailure { error ->
                    shelfNote = error.message ?: "The road home is quiet."
                }
            installed = packStore.installedIds()
        }
        refreshRequests()
    }
    LaunchedEffect(Unit) { refreshShelf() }

    fun openPack(id: String) {
        activePack = id
        note = null
        scope.launch {
            val loaded = withContext(Dispatchers.IO) {
                runCatching {
                    val index = PlaceIndex.load(packStore.placesFile(id))
                    val engine = RoadRouter()
                    engine.load(id, packStore.graphDir(id))
                    index to engine
                }
            }
            loaded.onSuccess { (index, engine) ->
                placeIndex = index
                router = engine
                phase = RoadPhaseMirror.MAP
            }.onFailure { error ->
                note = error.message ?: "That pack would not open."
                activePack = null
            }
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(IndigoDeep)
            .padding(16.dp),
    ) {
        Row(modifier = Modifier.fillMaxWidth()) {
            MacksieTextButton(onClick = onBack) { Text("‹ THE BUTTERFLY", color = GoldBright) }
            Column {
                Text(
                    "THE ROAD",
                    style = MaterialTheme.typography.titleLarge,
                    color = GoldPale,
                    modifier = Modifier.padding(top = 8.dp),
                )
                Text(
                    "Full navigation from your own region packs — a real map, a voice, the way there and back.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                )
            }
            Spacer(Modifier.weight(1f))
            if (phase != RoadPhaseMirror.SHELF) {
                MacksieTextButton(onClick = {
                    phase = RoadPhaseMirror.SHELF
                    activePack = null
                    router?.close()
                    router = null
                    placeIndex = null
                }) { Text("PACKS", color = VioletPale) }
            }
        }

        if (trafficAskOpen) {
            AlertDialog(
                onDismissRequest = { trafficAskOpen = false },
                title = { Text("Teach the road its speed?") },
                text = {
                    Text(
                        "While you navigate, this phone can offer the road anonymous " +
                            "movement probes: a road segment, its speed, and a five-minute " +
                            "time bucket — under a fresh random salt per trip. No name, no " +
                            "account, no trip is ever sent or kept; the first and last " +
                            "stretch of every drive is trimmed away. The node keeps probes " +
                            "in memory for fifteen minutes and publishes a segment only " +
                            "when three different trips agree. Off is a whole answer.",
                    )
                },
                confirmButton = {
                    MacksieButton(onClick = {
                        trafficOn = true
                        trafficAsked = true
                        prefs.edit().putBoolean("traffic.asked", true)
                            .putBoolean("traffic.on", true).apply()
                        trafficAskOpen = false
                    }) { Text("SHARE SPEEDS") }
                },
                dismissButton = {
                    MacksieSecondaryButton(onClick = {
                        trafficOn = false
                        trafficAsked = true
                        prefs.edit().putBoolean("traffic.asked", true)
                            .putBoolean("traffic.on", false).apply()
                        trafficAskOpen = false
                    }) { Text("KEEP QUIET") }
                },
            )
        }

        when (phase) {
            RoadPhaseMirror.SHELF -> {
                note?.let {
                    Text(it, color = GoldBright, style = MaterialTheme.typography.bodyMedium)
                    Spacer(Modifier.height(8.dp))
                }
                if (!familyMode) {
                Row(modifier = Modifier.fillMaxWidth()) {
                    Text(
                        "Traffic probes",
                        color = Starlight,
                        style = MaterialTheme.typography.bodyLarge,
                        modifier = Modifier.padding(top = 12.dp),
                    )
                    Spacer(Modifier.weight(1f))
                    Switch(
                        checked = trafficOn,
                        onCheckedChange = { wanted ->
                            if (!trafficAsked && wanted) {
                                trafficAskOpen = true
                            } else {
                                trafficOn = wanted
                                trafficAsked = true
                                prefs.edit().putBoolean("traffic.asked", true)
                                    .putBoolean("traffic.on", wanted).apply()
                            }
                        },
                    )
                }
                Text(
                    "Anonymous segment speeds while you navigate — never a name, " +
                        "never a trip. Off unless you turn it on.",
                    color = VioletPale,
                    style = MaterialTheme.typography.bodySmall,
                )
                } else {
                    // THE ROAD, the family face (§2 space 28):
                    // maps and routes work; the traffic/probes
                    // switch is not shown, and no probe is sent.
                    Text(
                        com.macksie.app.familymode.FamilyMode.ROAD_NOTE,
                        color = VioletPale,
                        style = MaterialTheme.typography.bodySmall,
                    )
                }
                Spacer(Modifier.height(12.dp))
                shelfNote?.let {
                    Text(it, color = VioletPale, style = MaterialTheme.typography.bodyMedium)
                    Spacer(Modifier.height(8.dp))
                }
                Column(
                    modifier = Modifier.verticalScroll(rememberScrollState()),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    for (pack in shelf) {
                        val isIn = installed.contains(pack.id)
                        val progress = downloads[pack.id]
                        TabletPanel(modifier = Modifier.fillMaxWidth()) {
                            Column(modifier = Modifier.padding(14.dp)) {
                                Text(
                                    pack.name,
                                    color = GoldPale,
                                    style = MaterialTheme.typography.titleMedium,
                                )
                                Text(
                                    "${formatBytes(pack.sizeBytes)} · " +
                                        "${pack.placesIndexed} named places and roads · " +
                                        pack.profiles.joinToString(", "),
                                    color = VioletPale,
                                    style = MaterialTheme.typography.bodySmall,
                                )
                                Spacer(Modifier.height(8.dp))
                                when {
                                    progress != null -> Text(
                                        "Bringing it home: ${formatBytes(progress.first)}" +
                                            " of ${formatBytes(progress.second)}",
                                        color = GoldBright,
                                        style = MaterialTheme.typography.bodyMedium,
                                    )
                                    isIn -> MacksieButton(onClick = { openPack(pack.id) }) {
                                        Text("TAKE THE ROAD")
                                    }
                                    else -> MacksieButton(onClick = {
                                        scope.launch {
                                            val part = File(
                                                context.cacheDir,
                                                "pack-${pack.id}.zip.part",
                                            )
                                            runCatching {
                                                repository.downloadPack(pack.id, part) { have, total ->
                                                    downloads = downloads + (pack.id to (have to total))
                                                }
                                                withContext(Dispatchers.IO) {
                                                    packStore.install(pack.id, part)
                                                }
                                                part.delete()
                                            }.onFailure { error ->
                                                note = error.message
                                            }
                                            downloads = downloads - pack.id
                                            installed = packStore.installedIds()
                                        }
                                    }) { Text("DOWNLOAD") }
                                }
                            }
                        }
                    }
                    // Packs already on the phone open even when the
                    // node is out of reach — the road is local.
                    for (id in installed) {
                        if (shelf.none { it.id == id }) {
                            TabletPanel(modifier = Modifier.fillMaxWidth()) {
                                Column(modifier = Modifier.padding(14.dp)) {
                                    Text(
                                        id,
                                        color = GoldPale,
                                        style = MaterialTheme.typography.titleMedium,
                                    )
                                    Text(
                                        "On this phone.",
                                        color = VioletPale,
                                        style = MaterialTheme.typography.bodySmall,
                                    )
                                    Spacer(Modifier.height(8.dp))
                                    MacksieButton(onClick = { openPack(id) }) { Text("TAKE THE ROAD") }
                                }
                            }
                        }
                    }
                    // The bench: ask for a road the shelf lacks.
                    TabletPanel(modifier = Modifier.fillMaxWidth()) {
                        Column(modifier = Modifier.padding(14.dp)) {
                            Text(
                                "ASK FOR A ROAD",
                                color = GoldPale,
                                style = MaterialTheme.typography.titleMedium,
                            )
                            Text(
                                "Name a region the shelf doesn't hold. The ask lands " +
                                    "on the founder's bench; when its pack is built it " +
                                    "stands on this shelf, and your ask reads Built.",
                                color = VioletPale,
                                style = MaterialTheme.typography.bodySmall,
                            )
                            Spacer(Modifier.height(8.dp))
                            MacksieTextField(
                                value = askRegion,
                                onValueChange = { askRegion = it },
                                label = "Region",
                                singleLine = true,
                                modifier = Modifier.fillMaxWidth(),
                            )
                            MacksieTextField(
                                value = askNote,
                                onValueChange = { askNote = it },
                                label = "Note (optional)",
                                singleLine = true,
                                modifier = Modifier.fillMaxWidth(),
                            )
                            askWord?.let {
                                Text(
                                    it,
                                    color = GoldBright,
                                    style = MaterialTheme.typography.bodySmall,
                                    modifier = Modifier.padding(top = 6.dp),
                                )
                            }
                            MacksieButton(
                                onClick = {
                                    val region = askRegion.trim()
                                    val noteText = askNote.trim()
                                    scope.launch {
                                        runCatching { repository.requestRegion(region, noteText) }
                                            .onSuccess {
                                                askRegion = ""
                                                askNote = ""
                                                askWord = "Your ask stands at the bench."
                                                refreshRequests()
                                            }
                                            .onFailure { error ->
                                                askWord = error.message
                                            }
                                    }
                                },
                                enabled = askRegion.isNotBlank(),
                                modifier = Modifier.padding(top = 8.dp),
                            ) { Text("ASK") }
                            for (ask in myRequests) {
                                Spacer(Modifier.height(10.dp))
                                Row(modifier = Modifier.fillMaxWidth()) {
                                    Column(modifier = Modifier.weight(1f)) {
                                        Text(ask.region, color = Starlight)
                                        if (ask.note.isNotBlank()) {
                                            Text(
                                                ask.note,
                                                color = VioletPale,
                                                style = MaterialTheme.typography.bodySmall,
                                            )
                                        }
                                    }
                                    Text(
                                        if (ask.built) "Built — on the shelf" else "Waiting at the bench",
                                        color = if (ask.built) GoldBright else VioletPale,
                                        style = MaterialTheme.typography.bodySmall,
                                    )
                                }
                            }
                        }
                    }
                }
            }
            else -> {
                RoadMapRoom(
                    packId = activePack!!,
                    packStore = packStore,
                    placeIndex = placeIndex,
                    router = router,
                    repository = repository,
                    trafficOn = trafficOn && !familyMode,
                    trafficAsked = trafficAsked || familyMode,
                    onAskTraffic = { trafficAskOpen = true },
                    initialPhase = phase,
                    onPhase = { phase = it },
                    onNote = { note = it },
                )
            }
        }
    }
}

private fun formatBytes(bytes: Long): String = when {
    bytes < 1024 -> "$bytes B"
    bytes < 1024 * 1024 -> "${bytes / 1024} KiB"
    bytes < 1024 * 1024 * 1024 -> "${bytes / (1024 * 1024)} MiB"
    else -> String.format(Locale.US, "%.2f GiB", bytes / (1024.0 * 1024 * 1024))
}
