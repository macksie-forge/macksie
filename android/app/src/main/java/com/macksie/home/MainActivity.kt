package com.macksie.home

import android.Manifest
import android.content.Intent
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.launch

private enum class MacksieTab(val label: String) {
    MANOR("Manor"),
    KIN("Kin"),
    PORTRAIT("Portrait"),
    COM("Com"),
    MORE("More"),
}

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

@Composable
private fun MacksieApp(repository: MacksieRepository) {
    val scope = rememberCoroutineScope()
    val context = androidx.compose.ui.platform.LocalContext.current

    var selectedTab by remember { mutableIntStateOf(MacksieTab.MANOR.ordinal) }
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
                status = "Could not reach Core yet: ${it.message}. " +
                    "Refresh from Settings when the node is up."
            }

            repository.refreshAll()

            if (repository.notifications.isNotEmpty()) {
                MacksieNotifications(context).alertNew(repository.notifications)
            }
        }

        onDispose { job.cancel() }
    }

    Surface(
        modifier = Modifier.fillMaxSize(),
        color = MacksieBackground,
    ) {
        Column(modifier = Modifier.fillMaxSize()) {
            StatusBar(status)

            when (MacksieTab.entries[selectedTab]) {
                MacksieTab.MANOR -> ManorScreen(repository) { status = it }
                MacksieTab.KIN -> KinScreen(repository) { status = it }
                MacksieTab.PORTRAIT -> PortraitScreen(repository) { status = it }
                MacksieTab.COM -> ComScreen(repository) { status = it }
                MacksieTab.MORE -> MoreScreen(repository) { status = it }
            }

            BottomBar(
                selected = MacksieTab.entries[selectedTab],
                onSelect = { selectedTab = it.ordinal },
            )
        }
    }
}

@Composable
private fun StatusBar(status: String) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .background(MacksieBackground)
            .padding(horizontal = 16.dp, vertical = 8.dp),
    ) {
        Text(
            text = status,
            color = MacksieYellow,
            fontWeight = FontWeight.Bold,
            fontSize = 12.sp,
        )
    }
}

@Composable
private fun BottomBar(
    selected: MacksieTab,
    onSelect: (MacksieTab) -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .background(MacksiePanel),
        horizontalArrangement = Arrangement.SpaceEvenly,
    ) {
        MacksieTab.entries.forEach { tab ->
            val isSelected = tab == selected

            Text(
                text = tab.label,
                color = if (isSelected) MacksieYellow else MacksieMuted,
                fontWeight = if (isSelected) FontWeight.Black else FontWeight.Bold,
                fontSize = 13.sp,
                modifier = Modifier
                    .weight(1f)
                    .background(
                        if (isSelected) Color(0xFF242424) else MacksiePanel,
                        shape = RoundedCornerShape(topStart = 12.dp, topEnd = 12.dp),
                    )
                    .clickable { onSelect(tab) }
                    .padding(vertical = 14.dp),
            )
        }
    }
}
