package com.macksie.app.ui.location
import com.macksie.app.ui.theme.MacksieTextButton
import com.macksie.app.ui.theme.MacksieSecondaryButton

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.provider.Settings
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import com.macksie.app.MacksieApp
import com.macksie.app.location.CirclePerson
import com.macksie.app.location.LocationController
import com.macksie.app.location.LocationMe
import com.macksie.app.location.LocationRepository
import com.macksie.app.location.PositionFix
import com.macksie.app.location.accuracyWords
import com.macksie.app.location.ageWords
import com.macksie.app.location.distanceMeters
import com.macksie.app.location.distanceWords
import com.macksie.app.ui.theme.GoldBright
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.IndigoDeep
import com.macksie.app.ui.theme.Starlight
import com.macksie.app.ui.theme.TabletPanel
import com.macksie.app.ui.theme.VioletPale
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import androidx.lifecycle.viewModelScope

class LocationViewModel(
    private val controller: LocationController,
    private val repository: LocationRepository,
) : ViewModel() {
    val sharingLive = controller.sharingLive

    var me by mutableStateOf<LocationMe?>(null)
        private set
    var people by mutableStateOf<List<CirclePerson>>(emptyList())
        private set
    var note by mutableStateOf<String?>(null)
        private set
    var busy by mutableStateOf(false)
        private set

    fun refresh() {
        viewModelScope.launch {
            runCatching { controller.refreshStanding() }
                .onSuccess { standing -> me = standing }
                .onFailure { error -> note = error.message }
            runCatching { repository.circle() }
                .onSuccess { circle -> people = circle }
        }
    }

    fun setSharing(on: Boolean) {
        if (busy) return
        busy = true
        note = null
        viewModelScope.launch {
            runCatching { controller.setSharing(on) }
                .onFailure { error -> note = error.message }
            busy = false
            refresh()
            if (on) controller.nudge()
        }
    }

    fun noteWords(words: String) {
        note = words
    }
}

/**
 * THE SENTRY (space 27) — where a member's people are, and who
 * can see where the member is.
 *
 * This is a safety surface, so it speaks plainly, in words, on
 * purpose (the founder's standing exception): the switch, the
 * names of the circle, the ages of the fixes. The law it shows
 * is the law the Core keeps — off by default, on only by the
 * member's own hand, off wipes what was kept, and the audience
 * is exactly the invite circle. The map is a sketch drawn from
 * the numbers on the phone; no map pictures are fetched from
 * anywhere, and there is no history to draw — the Core keeps
 * only the latest place, only while the switch stands on.
 */
@Composable
fun LocationScreen(onBack: () -> Unit) {
    val context = LocalContext.current
    val app = context.applicationContext as MacksieApp
    val vm: LocationViewModel = viewModel(
        factory = viewModelFactory {
            initializer { LocationViewModel(app.locationController, app.locationRepository) }
        },
    )
    val sharingLive by vm.sharingLive.collectAsState()
    val me = vm.me
    val sharing = me?.sharing ?: sharingLive

    // The room breathes: standings and fixes refresh while it is
    // open, and ages tick honestly under the eye.
    var tick by remember { mutableStateOf(0) }
    LaunchedEffect(Unit) {
        vm.refresh()
        app.locationController.nudge()
        while (true) {
            delay(30_000)
            vm.refresh()
        }
    }
    LaunchedEffect(Unit) {
        while (true) {
            delay(15_000)
            tick++
        }
    }
    @Suppress("UNUSED_EXPRESSION") tick
    val nowSeconds = System.currentTimeMillis() / 1000

    // --- the phone's leaves ---
    fun foregroundGranted(): Boolean =
        ContextCompat.checkSelfPermission(context, Manifest.permission.ACCESS_FINE_LOCATION) ==
            PackageManager.PERMISSION_GRANTED ||
            ContextCompat.checkSelfPermission(context, Manifest.permission.ACCESS_COARSE_LOCATION) ==
            PackageManager.PERMISSION_GRANTED

    fun backgroundGranted(): Boolean =
        Build.VERSION.SDK_INT < Build.VERSION_CODES.Q ||
            ContextCompat.checkSelfPermission(
                context, Manifest.permission.ACCESS_BACKGROUND_LOCATION,
            ) == PackageManager.PERMISSION_GRANTED

    val permissionLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.RequestMultiplePermissions(),
    ) { grants ->
        val granted = grants[Manifest.permission.ACCESS_FINE_LOCATION] == true ||
            grants[Manifest.permission.ACCESS_COARSE_LOCATION] == true
        if (granted) {
            vm.setSharing(true)
        } else {
            vm.noteWords(
                "Without the phone's leave, the Sentry cannot tell where you are — " +
                    "so nothing is shared, and the switch stays off.",
            )
        }
    }

    var selected by remember { mutableStateOf<String?>(null) }
    val selectedPerson = vm.people.firstOrNull { it.name == selected }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 24.dp, vertical = 16.dp),
    ) {
        Row(modifier = Modifier.fillMaxWidth()) {
            MacksieTextButton(onClick = onBack) {
                Text("‹ THE BUTTERFLY", color = VioletPale)
            }
        }
        Spacer(Modifier.height(8.dp))
        Text("THE SENTRY", style = MaterialTheme.typography.titleLarge, color = GoldPale)
        Spacer(Modifier.height(8.dp))
        Text(
            com.macksie.app.location.SENTRY_SHARING_SENTENCE,
            style = MaterialTheme.typography.bodyMedium,
            color = GoldBright,
        )
        Spacer(Modifier.height(8.dp))
        Text(
            "The Sentry keeps where you are — for your circle only: the one who " +
                "invited you, and the ones you invited. Nobody else can see it, and " +
                "there is no record of where you have been: the Core keeps only your " +
                "latest place, and only while your switch is on.",
            style = MaterialTheme.typography.bodyMedium,
            color = Starlight,
        )
        Spacer(Modifier.height(24.dp))

        // ---- the switch ----
        TabletPanel(modifier = Modifier.fillMaxWidth()) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        "Location sharing",
                        style = MaterialTheme.typography.titleMedium,
                        color = GoldPale,
                    )
                    Spacer(Modifier.height(4.dp))
                    Text(
                        if (sharing) {
                            "Sharing is on. Your circle can see where you are."
                        } else {
                            "Sharing is off. Your phone sends nothing, and the Core keeps nothing."
                        },
                        style = MaterialTheme.typography.bodyMedium,
                        color = Starlight,
                    )
                }
                Switch(
                    checked = sharing,
                    enabled = !vm.busy,
                    onCheckedChange = { want ->
                        if (want) {
                            if (foregroundGranted()) {
                                vm.setSharing(true)
                            } else {
                                permissionLauncher.launch(
                                    arrayOf(
                                        Manifest.permission.ACCESS_FINE_LOCATION,
                                        Manifest.permission.ACCESS_COARSE_LOCATION,
                                    ),
                                )
                            }
                        } else {
                            vm.setSharing(false)
                            selected = null
                        }
                    },
                )
            }
            val own = me?.position
            Spacer(Modifier.height(8.dp))
            Text(
                when {
                    sharing && own != null ->
                        "Your kept place: ${ageWords(own.atSeconds, nowSeconds)}, " +
                            accuracyWords(own.accuracyM) + "."
                    sharing ->
                        "No fix yet — the first one rides when the phone finds where it is."
                    else -> "Nothing is kept."
                },
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
            if (vm.note != null) {
                Spacer(Modifier.height(8.dp))
                Text(
                    vm.note!!,
                    style = MaterialTheme.typography.bodyMedium,
                    color = GoldBright,
                )
            }
        }

        // ---- the bigger leave, asked only once sharing stands on ----
        if (sharing && !backgroundGranted()) {
            Spacer(Modifier.height(16.dp))
            TabletPanel(modifier = Modifier.fillMaxWidth()) {
                Text(
                    "Sharing while the app is closed",
                    style = MaterialTheme.typography.titleMedium,
                    color = GoldPale,
                )
                Spacer(Modifier.height(4.dp))
                Text(
                    "Right now Android lets the Sentry carry your place while it " +
                        "stands open. To keep sharing while the app is closed, " +
                        "Android asks a bigger leave: “Allow all the time”. That " +
                        "answer lives in the phone's settings — this button opens " +
                        "them. Nothing is granted from here, and sharing works " +
                        "without it whenever the app is open.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = Starlight,
                )
                Spacer(Modifier.height(16.dp))
                MacksieSecondaryButton(
                    onClick = {
                        val intent = Intent(
                            Settings.ACTION_APPLICATION_DETAILS_SETTINGS,
                            Uri.fromParts("package", context.packageName, null),
                        ).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                        runCatching { context.startActivity(intent) }
                    },
                    modifier = Modifier.fillMaxWidth(),
                ) { Text("OPEN SETTINGS") }
            }
        }

        Spacer(Modifier.height(24.dp))

        // ---- who can see me ----
        Text("WHO CAN SEE ME", style = MaterialTheme.typography.titleMedium, color = GoldPale)
        Spacer(Modifier.height(8.dp))
        val visibleTo = me?.visibleTo.orEmpty()
        if (visibleTo.isEmpty()) {
            Text(
                "No one. Your circle is empty — no inviter, no invitees yet.",
                style = MaterialTheme.typography.bodyLarge,
                color = VioletPale,
            )
        } else {
            for (name in visibleTo) {
                Text(
                    name,
                    style = MaterialTheme.typography.bodyLarge,
                    color = Starlight,
                )
                Spacer(Modifier.height(4.dp))
            }
        }
        Spacer(Modifier.height(24.dp))

        // ---- my people ----
        Text("MY PEOPLE", style = MaterialTheme.typography.titleMedium, color = GoldPale)
        Spacer(Modifier.height(8.dp))
        if (vm.people.isEmpty()) {
            Text(
                "No one in your circle is sharing right now. When they turn " +
                    "their switch on, their place stands here.",
                style = MaterialTheme.typography.bodyLarge,
                color = VioletPale,
            )
        } else if (selectedPerson == null) {
            for (person in vm.people) {
                PersonRow(person, nowSeconds) { selected = person.name }
                Spacer(Modifier.height(8.dp))
            }
        } else {
            PersonMap(me?.position, vm.people, selectedPerson, nowSeconds) {
                selected = null
            }
        }
        Spacer(Modifier.height(24.dp))
        Text(
            "The map is a sketch drawn from the numbers themselves — no map " +
                "pictures are fetched from anywhere. While sharing is on, Android " +
                "keeps a standing notice in your notifications, so you never " +
                "share unknowing.",
            style = MaterialTheme.typography.bodySmall,
            color = VioletPale,
        )
    }
}

@Composable
private fun PersonRow(person: CirclePerson, nowSeconds: Long, onTap: () -> Unit) {
    TabletPanel(modifier = Modifier.fillMaxWidth().clickable(onClick = onTap)) {
        Text(
            person.name,
            style = MaterialTheme.typography.titleMedium,
            color = GoldPale,
        )
        Spacer(Modifier.height(4.dp))
        Text(
            "${ageWords(person.fix.atSeconds, nowSeconds)} · ${accuracyWords(person.fix.accuracyM)}",
            style = MaterialTheme.typography.bodySmall,
            color = VioletPale,
        )
        Spacer(Modifier.height(4.dp))
        Text(
            "Touch to see the sketch map.",
            style = MaterialTheme.typography.bodySmall,
            color = Starlight,
        )
    }
}

/** One plotted place on the sketch map. */
private data class SketchPoint(val label: String, val fix: PositionFix, val mine: Boolean)

/** The sketch map: every standing fix — mine, if one is kept,
 *  and my people's — laid on a plain north-up plane by their
 *  numbers alone. A ring for the middle of the company, a dot
 *  for each place, a name under each dot. */
@Composable
private fun PersonMap(
    own: PositionFix?,
    people: List<CirclePerson>,
    selected: CirclePerson,
    nowSeconds: Long,
    onBack: () -> Unit,
) {
    Column(modifier = Modifier.fillMaxWidth()) {
        BoxWithConstraints(
            modifier = Modifier
                .fillMaxWidth()
                .height(300.dp)
                .background(IndigoDeep),
        ) {
            val width = maxWidth
            val height = maxHeight
            val points = buildList {
                if (own != null) add(SketchPoint("you", own, true))
                for (person in people) add(SketchPoint(person.name, person.fix, false))
            }
            if (points.isNotEmpty()) {
                val centreLat = points.map { it.fix.lat }.average()
                val centreLon = points.map { it.fix.lon }.average()
                val cosLat = kotlin.math.cos(Math.toRadians(centreLat)).coerceAtLeast(0.2)
                val spanX = (points.maxOf { it.fix.lon } - points.minOf { it.fix.lon })
                    .coerceAtLeast(0.002) * cosLat
                val spanY = (points.maxOf { it.fix.lat } - points.minOf { it.fix.lat })
                    .coerceAtLeast(0.002)
                val scaleX = (width.value * 0.62f) / spanX.toFloat()
                val scaleY = (height.value * 0.62f) / spanY.toFloat()
                val scale = minOf(scaleX, scaleY)
                // The middle of the company, ringed.
                Box(
                    modifier = Modifier
                        .size(120.dp)
                        .offset(x = width / 2 - 60.dp, y = height / 2 - 60.dp)
                        .border(1.dp, VioletPale.copy(alpha = 0.35f), CircleShape),
                )
                Text(
                    "N ↑",
                    style = MaterialTheme.typography.bodySmall,
                    color = VioletPale,
                    modifier = Modifier.offset(x = width - 40.dp, y = 8.dp),
                )
                for (point in points) {
                    val dx = ((point.fix.lon - centreLon) * cosLat * scale).dp
                    val dy = (-(point.fix.lat - centreLat) * scale).dp
                    val isSelected = !point.mine && point.label == selected.name
                    Column(
                        horizontalAlignment = Alignment.CenterHorizontally,
                        modifier = Modifier
                            .offset(x = width / 2 + dx - 24.dp, y = height / 2 + dy - 8.dp)
                            .size(48.dp, 32.dp),
                    ) {
                        Box(
                            modifier = Modifier
                                .size(if (isSelected) 14.dp else 10.dp)
                                .clip(CircleShape)
                                .background(
                                    when {
                                        point.mine -> Starlight
                                        isSelected -> GoldBright
                                        else -> GoldPale
                                    },
                                )
                                .border(
                                    1.dp,
                                    if (isSelected) GoldBright else VioletPale,
                                    CircleShape,
                                ),
                        )
                        Text(
                            point.label,
                            style = MaterialTheme.typography.bodySmall,
                            color = if (point.mine) Starlight else GoldPale,
                        )
                    }
                }
            }
        }
        Spacer(Modifier.height(12.dp))
        Text(
            selected.name,
            style = MaterialTheme.typography.titleMedium,
            color = GoldPale,
        )
        Spacer(Modifier.height(4.dp))
        Text(
            "${ageWords(selected.fix.atSeconds, nowSeconds)} · ${accuracyWords(selected.fix.accuracyM)}",
            style = MaterialTheme.typography.bodyMedium,
            color = Starlight,
        )
        if (own != null) {
            Spacer(Modifier.height(4.dp))
            Text(
                distanceWords(
                    distanceMeters(own.lat, own.lon, selected.fix.lat, selected.fix.lon),
                ) + " from you.",
                style = MaterialTheme.typography.bodyMedium,
                color = Starlight,
            )
        } else {
            Spacer(Modifier.height(4.dp))
            Text(
                "Your own place is not on the sketch — sharing is off, or no fix is kept yet.",
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
        }
        Spacer(Modifier.height(16.dp))
        MacksieSecondaryButton(onClick = onBack, modifier = Modifier.fillMaxWidth()) {
            Text("‹ MY PEOPLE")
        }
    }
}
