package com.macksie.app.ui.nav
import com.macksie.app.ui.theme.MacksieTextField
import com.macksie.app.ui.theme.MacksieButton
import com.macksie.app.ui.theme.MacksieSecondaryButton

import android.Manifest
import android.content.Context
import android.content.pm.PackageManager
import android.location.Location
import android.location.LocationListener
import android.location.LocationManager
import android.os.Looper
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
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
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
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
import com.macksie.app.nav.GeoPoint
import com.macksie.app.nav.Fix
import com.macksie.app.nav.GlyphServer
import com.macksie.app.nav.GuidanceEngine
import com.macksie.app.nav.GuidanceHost
import com.macksie.app.nav.NavGuidanceService
import com.macksie.app.nav.NavMath
import com.macksie.app.nav.NavRepository
import com.macksie.app.nav.NavRoute
import com.macksie.app.nav.PackStore
import com.macksie.app.nav.PlaceHit
import com.macksie.app.nav.PlaceIndex
import com.macksie.app.nav.ProbeSender
import com.macksie.app.nav.RoadRouter
import com.macksie.app.nav.TrafficSegment
import com.macksie.app.ui.theme.GoldBright
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.Starlight
import com.macksie.app.ui.theme.TabletPanel
import com.macksie.app.ui.theme.VioletPale
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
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
import java.security.MessageDigest
import java.security.SecureRandom


/* The drive itself — its route-following, its voice, its
 * probe satchel — lives in nav/GuidanceEngine now, kept by
 * nav/GuidanceHost and bodied by nav/NavGuidanceService, so
 * the counsel survives the screen going dark. This room is
 * the drive's glass: it starts the drive, feeds the machine
 * its own fixes while lit, and shows what the machine says. */

/**
 * The map room of THE ROAD: the pack's tiles under MapLibre,
 * search over the pack's index, a route drawn and driven —
 * guidance with a voice, off-route re-routing on the device,
 * traffic read for time and tint, and (only at the driver's
 * switch) anonymous probes written back.
 */
@Composable
fun RoadMapRoom(
    packId: String,
    packStore: PackStore,
    placeIndex: PlaceIndex?,
    router: RoadRouter?,
    repository: NavRepository,
    trafficOn: Boolean,
    trafficAsked: Boolean,
    onAskTraffic: () -> Unit,
    initialPhase: RoadPhaseMirror,
    onPhase: (RoadPhaseMirror) -> Unit,
    onNote: (String?) -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val probeSender = remember { ProbeSender(repositoryBase(context)) }

    var phase by remember { mutableStateOf(initialPhase) }
    fun setPhase(next: RoadPhaseMirror) {
        phase = next
        onPhase(next)
    }

    // --- the sky: permission and fixes --------------------------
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
    var fix by remember { mutableStateOf<Fix?>(null) }
    DisposableEffect(hasPermission) {
        if (!hasPermission) return@DisposableEffect onDispose { }
        val manager = context.getSystemService(Context.LOCATION_SERVICE) as LocationManager
        val listener = LocationListener { location: Location ->
            val seen = Fix(
                at = GeoPoint(location.latitude, location.longitude),
                speedKmh = if (location.hasSpeed()) location.speed * 3.6 else null,
                accuracyM = if (location.hasAccuracy()) location.accuracy.toDouble() else 999.0,
                atMillis = location.time,
            )
            fix = seen
            // While a drive stands, the room's fixes feed the
            // same machine the service feeds in the dark; the
            // engine refuses a fix it has already seen, so the
            // two feeders can never double its counsel.
            GuidanceHost.onFix(seen)
        }
        runCatching {
            manager.requestLocationUpdates(
                LocationManager.GPS_PROVIDER, 1000L, 5f, listener, Looper.getMainLooper(),
            )
        }
        runCatching {
            manager.requestLocationUpdates(
                LocationManager.NETWORK_PROVIDER, 3000L, 10f, listener, Looper.getMainLooper(),
            )
        }
        manager.getLastKnownLocation(LocationManager.GPS_PROVIDER)?.let { location ->
            val seen = Fix(
                GeoPoint(location.latitude, location.longitude),
                if (location.hasSpeed()) location.speed * 3.6 else null,
                if (location.hasAccuracy()) location.accuracy.toDouble() else 999.0,
                location.time,
            )
            fix = seen
            GuidanceHost.onFix(seen)
        }
        onDispose { runCatching { manager.removeUpdates(listener) } }
    }

    // --- the voice ----------------------------------------------
    // The drive's voice lives in the guidance service now —
    // one voice, lit screen or dark. This room keeps no throat
    // of its own, so the counsel can never speak twice.

    // --- search, route, traffic ---------------------------------
    var query by remember { mutableStateOf("") }
    var results by remember { mutableStateOf<List<PlaceHit>>(emptyList()) }
    LaunchedEffect(query, placeIndex) {
        if (query.isBlank() || placeIndex == null) {
            results = emptyList()
            return@LaunchedEffect
        }
        delay(200)
        val near = fix?.at
        results = withContext(Dispatchers.Default) { placeIndex.search(query, near, 10) }
    }

    var profile by remember { mutableStateOf("car") }
    var route by remember { mutableStateOf<NavRoute?>(null) }
    var destHit by remember { mutableStateOf<PlaceHit?>(null) }
    var routing by remember { mutableStateOf(false) }
    var traffic by remember { mutableStateOf<Map<Int, TrafficSegment>>(emptyMap()) }

    fun loadTraffic() {
        scope.launch {
            runCatching { repository.traffic(packId) }
                .onSuccess { segments -> traffic = segments.associateBy { it.edgeId } }
        }
    }
    LaunchedEffect(packId) {
        loadTraffic()
        while (true) {
            delay(300_000)
            loadTraffic()
        }
    }

    fun computeRoute(destination: PlaceHit) {
        val origin = fix?.at
        if (origin == null) {
            onNote("Waiting for the sky to find you — the road starts where you stand.")
            return
        }
        if (router == null) {
            onNote("The pack's graph is still opening.")
            return
        }
        routing = true
        scope.launch {
            runCatching {
                withContext(Dispatchers.Default) {
                    router.route(origin, GeoPoint(destination.lat, destination.lon), profile)
                }
            }.onSuccess { computed ->
                route = computed
                destHit = destination
                setPhase(RoadPhaseMirror.PREVIEW)
                onNote(null)
            }.onFailure { error ->
                onNote(error.message ?: "No road runs there from here.")
            }
            routing = false
        }
    }

    // --- the drive ------------------------------------------------
    // The machine stands in the host; this room watches its
    // state the way the notification does.
    val guidance by GuidanceHost.state.collectAsState()
    val notificationLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.RequestPermission(),
    ) { }

    fun startDrive() {
        val currentRoute = route ?: return
        val destination = destHit ?: return
        if (!trafficAsked) {
            // Asked once, at the first setting-out, in plain
            // words — the switch's home is also the shelf.
            onAskTraffic()
            return
        }
        // The ongoing notification is the drive's face in the
        // dark; ask for its permission here, in context, once
        // per setting-out until it is granted.
        if (android.os.Build.VERSION.SDK_INT >= 33 &&
            ContextCompat.checkSelfPermission(
                context, Manifest.permission.POST_NOTIFICATIONS,
            ) != PackageManager.PERMISSION_GRANTED
        ) {
            notificationLauncher.launch(Manifest.permission.POST_NOTIFICATIONS)
        }
        val saltBytes = ByteArray(32).also { SecureRandom().nextBytes(it) }
        val salt = MessageDigest.getInstance("SHA-256").digest(saltBytes)
            .joinToString("") { "%02x".format(it) }
        GuidanceHost.start(
            engine = GuidanceEngine(
                initialRoute = currentRoute,
                dest = GeoPoint(destination.lat, destination.lon),
                destName = destination.name,
                salt = salt,
                trafficOn = trafficOn,
            ),
            router = router,
            probeSender = probeSender,
            packId = packId,
            profile = profile,
        )
        ContextCompat.startForegroundService(
            context,
            android.content.Intent(context, NavGuidanceService::class.java),
        )
        setPhase(RoadPhaseMirror.DRIVING)
    }

    fun endDrive() {
        GuidanceHost.stop()
        setPhase(RoadPhaseMirror.MAP)
    }

    // The room follows the machine's word: arrival turns the
    // glass, an ending elsewhere (the notification's END)
    // folds the drive away, and a drive already standing when
    // the room opens is taken up where it stands.
    LaunchedEffect(guidance) {
        val current = guidance
        when {
            current?.snapshot?.arrived == true && phase == RoadPhaseMirror.DRIVING ->
                setPhase(RoadPhaseMirror.ARRIVED)
            current == null && phase == RoadPhaseMirror.DRIVING ->
                setPhase(RoadPhaseMirror.MAP)
            current != null && !current.snapshot.arrived && phase == RoadPhaseMirror.MAP ->
                setPhase(RoadPhaseMirror.DRIVING)
        }
    }

    // --- traffic's counsel ---------------------------------------
    fun adjustedDuration(target: NavRoute): Double {
        var extra = 0.0
        for (edge in target.edges) {
            val live = traffic[edge.edgeId] ?: continue
            val liveTime = edge.lengthM / (live.speedKmh / 3.6)
            val freeTime = edge.graphTimeS
                ?: edge.freeSpeedKmh?.takeIf { it > 0 }?.let { edge.lengthM / (it / 3.6) }
            if (freeTime != null && liveTime > freeTime) extra += liveTime - freeTime
        }
        return target.durationS + extra
    }

    fun slowStretches(target: NavRoute): List<List<GeoPoint>> {
        val stretches = ArrayList<List<GeoPoint>>()
        for (edge in target.edges) {
            val live = traffic[edge.edgeId] ?: continue
            val free = edge.freeSpeedKmh ?: continue
            if (free <= 0 || live.speedKmh >= 0.6 * free) continue
            val slice = ArrayList<GeoPoint>()
            for (i in target.points.indices) {
                val along = target.cumulativeM[i]
                if (along >= edge.fromM - 5 && along <= edge.toM + 5) slice.add(target.points[i])
            }
            if (slice.size >= 2) stretches.add(slice)
        }
        return stretches
    }

    // --- the glass --------------------------------------------------
    Box(modifier = Modifier.fillMaxSize()) {
        RoadMapView(
            tiles = packStore.tilesFile(packId),
            bounds = remember(packId) {
                packStore.manifest(packId)?.optJSONArray("bounds")?.let { array ->
                    if (array.length() == 4) {
                        LatLngBounds.Builder()
                            .include(LatLng(array.optDouble(1), array.optDouble(0)))
                            .include(LatLng(array.optDouble(3), array.optDouble(2)))
                            .build()
                    } else null
                }
            },
            route = guidance?.route ?: route,
            slow = (guidance?.route ?: route)?.let { slowStretches(it) } ?: emptyList(),
            myFix = fix?.at,
            dest = destHit?.let { GeoPoint(it.lat, it.lon) },
            follow = phase == RoadPhaseMirror.DRIVING,
        )

        Column(modifier = Modifier.fillMaxSize()) {
            when (phase) {
                RoadPhaseMirror.MAP, RoadPhaseMirror.PREVIEW -> {
                    TabletPanel(modifier = Modifier.fillMaxWidth()) {
                        Column(modifier = Modifier.padding(12.dp)) {
                            MacksieTextField(
                                value = query,
                                onValueChange = { query = it },
                                label = "Where to?",
                                singleLine = true,
                                modifier = Modifier.fillMaxWidth(),
                            )
                            for (hit in results) {
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .clickable { computeRoute(hit) }
                                        .padding(vertical = 8.dp),
                                ) {
                                    Column {
                                        Text(hit.name, color = Starlight)
                                        Text(
                                            listOfNotNull(
                                                hit.kind,
                                                hit.distanceM?.let { d -> NavMath.formatDist(d) },
                                            ).joinToString(" · "),
                                            color = VioletPale,
                                            style = MaterialTheme.typography.bodySmall,
                                        )
                                    }
                                }
                            }
                            if (query.isNotBlank() && placeIndex != null && results.isEmpty()) {
                                Text(
                                    "Nothing in this pack answers to that name.",
                                    color = VioletPale,
                                    style = MaterialTheme.typography.bodySmall,
                                    modifier = Modifier.padding(top = 6.dp),
                                )
                            }
                            if (fix == null) {
                                Text(
                                    "Waiting for the sky to find you…",
                                    color = GoldBright,
                                    style = MaterialTheme.typography.bodySmall,
                                    modifier = Modifier.padding(top = 6.dp),
                                )
                            }
                        }
                    }
                    Spacer(Modifier.weight(1f))
                    if (phase == RoadPhaseMirror.PREVIEW && route != null && destHit != null) {
                        val current = route!!
                        val adjusted = adjustedDuration(current)
                        val slowCount = slowStretches(current).size
                        TabletPanel(modifier = Modifier.fillMaxWidth()) {
                            Column(modifier = Modifier.padding(14.dp)) {
                                Text(
                                    destHit!!.name,
                                    color = GoldPale,
                                    style = MaterialTheme.typography.titleMedium,
                                )
                                Text(
                                    "${NavMath.formatDist(current.distanceM)} · " +
                                        NavMath.formatDuration(adjusted) +
                                        if (adjusted > current.durationS + 30) {
                                            " (traffic counted)"
                                        } else "",
                                    color = Starlight,
                                )
                                if (slowCount > 0) {
                                    Text(
                                        "Traffic is crawling on $slowCount stretch" +
                                            if (slowCount == 1) "" else "es" + " of this road.",
                                        color = GoldBright,
                                        style = MaterialTheme.typography.bodySmall,
                                    )
                                }
                                Row(modifier = Modifier.padding(top = 8.dp)) {
                                    for (option in listOf("car", "bike", "foot")) {
                                        MacksieSecondaryButton(
                                            onClick = {
                                                if (profile != option) {
                                                    profile = option
                                                    destHit?.let { computeRoute(it) }
                                                }
                                            },
                                            modifier = Modifier.padding(end = 6.dp),
                                        ) {
                                            Text(
                                                option.uppercase(),
                                                color = if (profile == option) GoldBright else VioletPale,
                                            )
                                        }
                                    }
                                }
                                Row {
                                    MacksieButton(
                                        onClick = { startDrive() },
                                        modifier = Modifier.padding(end = 8.dp),
                                    ) { Text("START") }
                                    MacksieSecondaryButton(onClick = {
                                        route = null
                                        destHit = null
                                        setPhase(RoadPhaseMirror.MAP)
                                    }) { Text("NOT THIS ONE") }
                                }
                            }
                        }
                    }
                }
                RoadPhaseMirror.DRIVING -> {
                    val current = guidance
                    if (current != null) {
                        val snapshot = current.snapshot
                        val driven = current.route
                        TabletPanel(modifier = Modifier.fillMaxWidth()) {
                            Column(modifier = Modifier.padding(16.dp)) {
                                if (snapshot.nextStepWords != null) {
                                    Text(
                                        NavMath.formatDist(snapshot.toNextStepM ?: 0.0),
                                        color = GoldBright,
                                        style = MaterialTheme.typography.headlineMedium,
                                    )
                                    Text(
                                        snapshot.nextStepWords,
                                        color = Starlight,
                                        style = MaterialTheme.typography.titleLarge,
                                    )
                                }
                                if (snapshot.rerouting) {
                                    Text(
                                        "Re-routing…",
                                        color = GoldBright,
                                        style = MaterialTheme.typography.bodySmall,
                                    )
                                }
                            }
                        }
                        Spacer(Modifier.weight(1f))
                        TabletPanel(modifier = Modifier.fillMaxWidth()) {
                            Row(modifier = Modifier.padding(12.dp)) {
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(
                                        snapshot.nextStepName
                                            ?.ifBlank { "The road" } ?: "The road",
                                        color = GoldPale,
                                    )
                                    Text(
                                        "${NavMath.formatDist(snapshot.remainingM)} left · " +
                                            NavMath.formatDuration(
                                                adjustedDuration(driven) *
                                                    (snapshot.remainingM / driven.distanceM)
                                                        .coerceIn(0.0, 1.0),
                                            ),
                                        color = VioletPale,
                                        style = MaterialTheme.typography.bodySmall,
                                    )
                                }
                                MacksieSecondaryButton(onClick = { endDrive() }) { Text("END") }
                            }
                        }
                    }
                }
                RoadPhaseMirror.ARRIVED -> {
                    Spacer(Modifier.weight(1f))
                    TabletPanel(modifier = Modifier.fillMaxWidth()) {
                        Column(modifier = Modifier.padding(16.dp)) {
                            Text(
                                "You've arrived",
                                color = GoldPale,
                                style = MaterialTheme.typography.titleLarge,
                            )
                            Text(
                                guidance?.snapshot?.destName ?: destHit?.name ?: "",
                                color = Starlight,
                            )
                            Spacer(Modifier.height(10.dp))
                            MacksieButton(onClick = {
                                GuidanceHost.stop()
                                route = null
                                destHit = null
                                setPhase(RoadPhaseMirror.MAP)
                            }) { Text("DONE") }
                        }
                    }
                }
                RoadPhaseMirror.SHELF -> Unit
            }
            if (routing) {
                Text(
                    "Drawing the road…",
                    color = GoldBright,
                    modifier = Modifier.padding(8.dp),
                )
            }
        }
    }
}

/** The phase names the room and the screen share. */
enum class RoadPhaseMirror { SHELF, MAP, PREVIEW, DRIVING, ARRIVED }

/** The probe sender's base — the same road home as the rest of
 *  the member's Core traffic (the build's configured base). */
private fun repositoryBase(context: Context): String =
    com.macksie.app.BuildConfig.MACKSIE_API_BASE_URL

/** The map itself: MapLibre over the pack's tiles, the house
 *  style, and the runtime layers (route, traffic, markers). */
@Composable
private fun RoadMapView(
    tiles: java.io.File,
    bounds: LatLngBounds?,
    route: NavRoute?,
    slow: List<List<GeoPoint>>,
    myFix: GeoPoint?,
    dest: GeoPoint?,
    follow: Boolean,
) {
    val context = LocalContext.current
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    val mapView = remember {
        MapLibre.getInstance(context.applicationContext)
        MapView(context)
    }
    var map by remember { mutableStateOf<MapLibreMap?>(null) }
    var styleReady by remember { mutableStateOf(0) }

    // The map's letters: the bundled glyphs, served from the
    // app itself over loopback. A null URL (the port could not
    // be had) builds the label-less style — the road degrades
    // to shapes, never to a dead screen.
    val glyphServer = remember { GlyphServer(context.applicationContext) }
    val glyphsUrl = remember { glyphServer.start() }
    DisposableEffect(glyphServer) {
        onDispose { glyphServer.stop() }
    }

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
                        style.addSource(GeoJsonSource(NavStyle.TRAFFIC_SOURCE))
                        style.addLayer(
                            LineLayer(NavStyle.TRAFFIC_LAYER, NavStyle.TRAFFIC_SOURCE)
                                .withProperties(
                                    PropertyFactory.lineColor("#F2A7C3"),
                                    PropertyFactory.lineWidth(5f),
                                    PropertyFactory.lineOpacity(0.85f),
                                    PropertyFactory.lineCap(Property.LINE_CAP_ROUND),
                                ),
                        )
                        style.addSource(GeoJsonSource(NavStyle.ROUTE_SOURCE))
                        style.addLayer(
                            LineLayer(NavStyle.ROUTE_CASING_LAYER, NavStyle.ROUTE_SOURCE)
                                .withProperties(
                                    PropertyFactory.lineColor("#0E1220"),
                                    PropertyFactory.lineWidth(9f),
                                    PropertyFactory.lineCap(Property.LINE_CAP_ROUND),
                                    PropertyFactory.lineJoin(Property.LINE_JOIN_ROUND),
                                ),
                        )
                        style.addLayer(
                            LineLayer(NavStyle.ROUTE_LAYER, NavStyle.ROUTE_SOURCE)
                                .withProperties(
                                    PropertyFactory.lineColor("#FFC98A"),
                                    PropertyFactory.lineWidth(5f),
                                    PropertyFactory.lineCap(Property.LINE_CAP_ROUND),
                                    PropertyFactory.lineJoin(Property.LINE_JOIN_ROUND),
                                ),
                        )
                        style.addSource(GeoJsonSource(NavStyle.MARKER_SOURCE))
                        style.addLayer(
                            CircleLayer(NavStyle.MARKER_LAYER, NavStyle.MARKER_SOURCE)
                                .withProperties(
                                    PropertyFactory.circleColor("#F7F5FF"),
                                    PropertyFactory.circleRadius(6f),
                                    PropertyFactory.circleStrokeColor("#FFC98A"),
                                    PropertyFactory.circleStrokeWidth(2f),
                                ),
                        )
                        styleReady++
                    }
                    if (bounds != null) {
                        loaded.animateCamera(CameraUpdateFactory.newLatLngBounds(bounds, 40))
                    }
                }
            }
        },
        modifier = Modifier.fillMaxSize(),
    )

    // The overlays follow the state onto the standing style.
    LaunchedEffect(styleReady, route, slow, myFix, dest, follow) {
        val loaded = map ?: return@LaunchedEffect
        if (styleReady == 0) return@LaunchedEffect
        val style = loaded.style ?: return@LaunchedEffect
        val routeSource = style.getSourceAs<GeoJsonSource>(NavStyle.ROUTE_SOURCE)
        val trafficSource = style.getSourceAs<GeoJsonSource>(NavStyle.TRAFFIC_SOURCE)
        val markerSource = style.getSourceAs<GeoJsonSource>(NavStyle.MARKER_SOURCE)
        if (route != null) {
            val line = LineString.fromLngLats(
                route.points.map { Point.fromLngLat(it.lon, it.lat) },
            )
            routeSource?.setGeoJson(Feature.fromGeometry(line))
        } else {
            routeSource?.setGeoJson(FeatureCollection.fromFeatures(emptyList()))
        }
        val trafficFeatures = slow.map { stretch ->
            Feature.fromGeometry(
                LineString.fromLngLats(stretch.map { Point.fromLngLat(it.lon, it.lat) }),
            )
        }
        trafficSource?.setGeoJson(FeatureCollection.fromFeatures(trafficFeatures))
        val markers = ArrayList<Feature>()
        myFix?.let { markers.add(Feature.fromGeometry(Point.fromLngLat(it.lon, it.lat))) }
        dest?.let { markers.add(Feature.fromGeometry(Point.fromLngLat(it.lon, it.lat))) }
        markerSource?.setGeoJson(FeatureCollection.fromFeatures(markers))
        if (follow && myFix != null) {
            loaded.animateCamera(
                CameraUpdateFactory.newCameraPosition(
                    CameraPosition.Builder()
                        .target(LatLng(myFix.lat, myFix.lon))
                        .zoom(16.5)
                        .build(),
                ),
            )
        }
    }

    // A fresh route, previewed: fit the whole line on the glass.
    LaunchedEffect(route) {
        val loaded = map ?: return@LaunchedEffect
        val current = route ?: return@LaunchedEffect
        if (current.points.size < 2) return@LaunchedEffect
        val builder = LatLngBounds.Builder()
        val step = (current.points.size / 200).coerceAtLeast(1)
        for (i in current.points.indices step step) {
            builder.include(LatLng(current.points[i].lat, current.points[i].lon))
        }
        builder.include(
            LatLng(current.points.last().lat, current.points.last().lon),
        )
        runCatching {
            loaded.animateCamera(CameraUpdateFactory.newLatLngBounds(builder.build(), 60))
        }
    }
}
