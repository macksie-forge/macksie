package com.macksie.home

import android.Manifest
import android.content.Intent
import android.os.Bundle
import android.provider.Settings
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.layout.wrapContentSize
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material.icons.filled.Search
import androidx.compose.material.icons.filled.Notifications
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material.icons.filled.Apps
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.launch

class MainActivity : ComponentActivity() {
    private val notificationPermissionLauncher = registerForActivityResult(
        ActivityResultContracts.RequestPermission(),
    ) { /* Foreground service runs either way; only alert visibility depends on this. */ }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        notificationPermissionLauncher.launch(Manifest.permission.POST_NOTIFICATIONS)
        MacksieCoreForegroundService.start(this)

        val deviceIdentity = DeviceIdentity(applicationContext)
        val repository = MacksieRepository(applicationContext, deviceIdentity)

        setContent {
            MacksieTheme {
                MacksieApp(repository)
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun MacksieApp(repository: MacksieRepository) {
    val scope = rememberCoroutineScope()
    val context = androidx.compose.ui.platform.LocalContext.current

    var selectedDest by remember { mutableStateOf(MacksieDestination.HOME) }
    var showingPhoneApps by remember { mutableStateOf(false) }
    var openedWardSlug by remember { mutableStateOf<String?>(null) }
    var status by remember {
        mutableStateOf(
            repository.pairedIdentity?.let {
                "Previously paired with $it"
            } ?: "Starting this phone's own Macksie Core…",
        )
    }

    DisposableEffect(Unit) {
        val job = scope.launch {
            runCatching {
                repository.connectWithRetry()
            }.onSuccess {
                status = it
            }.onFailure {
                status = "Could not reach Core: ${it.message}. Refresh from Settings when node is up."
            }
            repository.refreshAll()
            if (repository.notifications.isNotEmpty()) {
                MacksieNotifications(context).alertNew(repository.notifications)
            }
        }
        onDispose { job.cancel() }
    }

    val openedWard = openedWardSlug?.let { slug ->
        MACKSIE_WARDS.firstOrNull { it.slug == slug }
    }

    val pageTitle: String = when {
        showingPhoneApps -> "Phone Apps"
        openedWard != null -> openedWard.name
        selectedDest == MacksieDestination.HOME || selectedDest == MacksieDestination.MACKSIE -> "Manor"
        selectedDest == MacksieDestination.MODULES -> "Apps"
        selectedDest == MacksieDestination.MESSAGES -> "Messages"
        selectedDest == MacksieDestination.PROFILE -> "Profile"
        else -> "Macksie"
    }

    Surface(
        modifier = Modifier.fillMaxSize(),
        color = MBlack,
    ) {
        Column(modifier = Modifier.fillMaxSize()) {

            // ── Top app bar ─────────────────────────────────────────────────
            TopAppBar(
                title = {
                    Column {
                        Text(
                            text = pageTitle.uppercase(),
                            style = MaterialTheme.typography.titleLarge,
                            color = MGold,
                        )
                        Text(
                            text = if (repository.coreInfo != null) "● ONLINE" else "● OFFLINE",
                            style = MaterialTheme.typography.labelSmall,
                            color = if (repository.coreInfo != null) MGreen else MRed,
                        )
                    }
                },
                actions = {
                    IconButton(onClick = {
                        openedWardSlug = null
                        showingPhoneApps = !showingPhoneApps
                    }) {
                        Icon(
                            imageVector = Icons.Filled.Apps,
                            contentDescription = if (showingPhoneApps) "Return to Macksie home" else "Open phone apps",
                            tint = MGold,
                        )
                    }
                    IconButton(onClick = {
                        status = "Search is not connected yet."
                    }) {
                        Icon(
                            imageVector = Icons.Filled.Search,
                            contentDescription = "Search",
                            tint = MMuted,
                        )
                    }
                    IconButton(onClick = {
                        status = if (repository.notifications.isEmpty()) {
                            "No local notifications."
                        } else {
                            "${repository.notifications.size} notification(s) available."
                        }
                    }) {
                        Icon(
                            imageVector = Icons.Filled.Notifications,
                            contentDescription = "Notifications",
                            tint = MMuted,
                        )
                    }
                    IconButton(onClick = {
                        try {
                            startActivity(Intent(Settings.ACTION_HOME_SETTINGS))
                            status = "Choose Macksie under Android’s Home app setting to use it as your launcher."
                        } catch (_: android.content.ActivityNotFoundException) {
                            status = "Open Android Settings → Apps → Default apps → Home app to choose Macksie."
                        }
                    }) {
                        Icon(
                            imageVector = Icons.Filled.Settings,
                            contentDescription = "Settings",
                            tint = MMuted,
                        )
                    }
                },
                colors = TopAppBarDefaults.topAppBarColors(
                    containerColor = MPanel,
                    titleContentColor = MGold,
                    actionIconContentColor = MMuted,
                ),
                modifier = Modifier
                    .fillMaxWidth()
                    .sizeIn(minHeight = MTopBarHeightDp),
            )

            // ── Offline status strip ─────────────────────────────────────────
            if (repository.coreInfo == null) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .background(Color(0xFF1A0800))
                        .padding(horizontal = 14.dp, vertical = 8.dp),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Text(
                        text = "⚠ CORE UNAVAILABLE",
                        style = MaterialTheme.typography.labelMedium,
                        color = MRed,
                    )
                    Text(
                        text = "· locally cached data available",
                        style = MaterialTheme.typography.labelSmall,
                        color = MMuted,
                    )
                }
            }

            // ── Ward content ─────────────────────────────────────────────────
            Box(
                modifier = Modifier
                    .weight(1f)
                    .fillMaxWidth(),
            ) {
                if (showingPhoneApps) {
                    AndroidAppDrawer { status = it }
                } else when (selectedDest) {
                    MacksieDestination.HOME,
                    MacksieDestination.MACKSIE -> ManorScreen(repository) { status = it }

                    MacksieDestination.MODULES -> {
                        if (openedWard != null) {
                            WardDetailScreen(openedWard) {
                                openedWardSlug = null
                                status = "All 18 canonical Wards."
                            }
                        } else {
                            ModulesScreen { slug ->
                                when (slug) {
                                    "manor"   -> selectedDest = MacksieDestination.HOME
                                    "portrait" -> selectedDest = MacksieDestination.PROFILE
                                    else -> {
                                        openedWardSlug = slug
                                        val ward = MACKSIE_WARDS.first { it.slug == slug }
                                        status = "${ward.name}: ${ward.statusLabel.lowercase()}."
                                    }
                                }
                            }
                        }
                    }

                    MacksieDestination.MESSAGES -> ComScreen(repository) { status = it }
                    MacksieDestination.PROFILE  -> PortraitScreen(repository) { status = it }
                }
            }

            // ── Status strip ─────────────────────────────────────────────────
            Text(
                text = status,
                style = MaterialTheme.typography.labelSmall,
                color = MMuted,
                maxLines = 2,
                modifier = Modifier
                    .fillMaxWidth()
                    .background(Color(0xFF080909))
                    .padding(horizontal = 12.dp, vertical = 5.dp),
            )

            // ── Five-destination navigation bar ──────────────────────────────
            MacksieNavigationBar(
                selected = selectedDest,
                onSelect = { dest ->
                    showingPhoneApps = false
                    openedWardSlug = null
                    selectedDest = if (dest == MacksieDestination.MACKSIE) {
                        MacksieDestination.HOME
                    } else {
                        dest
                    }
                },
            )
        }
    }
}
