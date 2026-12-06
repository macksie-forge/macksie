package com.macksie.home

import android.content.ActivityNotFoundException
import android.content.Context
import android.content.pm.LauncherActivityInfo
import android.content.pm.LauncherApps
import android.os.Process
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material.icons.filled.Search
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.graphics.drawable.toBitmap
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** App drawer for Macksie's optional Android HOME role. */
@Composable
fun AndroidAppDrawer(reportStatus: (String) -> Unit) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var apps by remember { mutableStateOf<List<LauncherActivityInfo>>(emptyList()) }
    var query by remember { mutableStateOf("") }
    var loading by remember { mutableStateOf(true) }
    var loadError by remember { mutableStateOf<String?>(null) }

    fun refreshApps() {
        loading = true
        scope.launch {
            try {
                apps = withContext(Dispatchers.IO) { launchableApps(context) }
                loadError = null
            } catch (_: SecurityException) {
                loadError = "Android denied access to the launchable app list. Check the active user profile and try again."
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (_: RuntimeException) {
                loadError = "Android could not read the launchable app list. Try refreshing."
            } finally {
                loading = false
            }
        }
    }
    LaunchedEffect(Unit) { refreshApps() }

    val visibleApps = remember(apps, query) {
        apps.filter { it.label.toString().contains(query.trim(), ignoreCase = true) }
            .sortedBy { it.label.toString().lowercase() }
    }

    Column(
        modifier = Modifier.fillMaxSize().background(MBlack).padding(horizontal = 18.dp, vertical = 14.dp),
    ) {
        androidx.compose.foundation.layout.Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(modifier = Modifier.weight(1f)) {
                Text("PHONE APPS", color = MGold, fontSize = 12.sp, fontWeight = FontWeight.Bold)
                Text("${visibleApps.size} available · managed by Android", color = MacksieMuted, fontSize = 11.sp)
            }
            IconButton(onClick = ::refreshApps, enabled = !loading) {
                Icon(Icons.Filled.Refresh, contentDescription = "Refresh app list", tint = MGold)
            }
        }

        androidx.compose.foundation.layout.Row(
            modifier = Modifier.fillMaxWidth().padding(top = 16.dp, bottom = 8.dp)
                .background(MPanel, RoundedCornerShape(12.dp)).padding(horizontal = 14.dp, vertical = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Icon(Icons.Filled.Search, contentDescription = null, tint = MacksieMuted)
            BasicTextField(
                value = query,
                onValueChange = { query = it },
                singleLine = true,
                textStyle = MaterialTheme.typography.bodyMedium.copy(color = Color.White),
                modifier = Modifier.weight(1f),
                decorationBox = { inner ->
                    Box {
                        if (query.isEmpty()) Text("Find an app", color = MacksieMuted)
                        inner()
                    }
                },
            )
        }

        when {
            loading -> Text("Reading apps from Android…", color = MacksieMuted, modifier = Modifier.padding(16.dp))
            apps.isEmpty() -> Text(
                loadError ?: "Android did not return any launchable apps. Refresh the list or check the active Home app in Android settings.",
                color = MacksieMuted,
                modifier = Modifier.padding(16.dp),
            )
            visibleApps.isEmpty() -> Text("No apps match that search.", color = MacksieMuted, modifier = Modifier.padding(16.dp))
            else -> LazyVerticalGrid(
                modifier = Modifier.weight(1f).fillMaxWidth(),
                columns = GridCells.Adaptive(minSize = 84.dp),
                contentPadding = PaddingValues(top = 10.dp, bottom = 24.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                items(visibleApps, key = { it.componentName.flattenToString() }) { app ->
                    Column(
                        modifier = Modifier.fillMaxWidth().clickable {
                            try {
                                val manager = context.getSystemService(Context.LAUNCHER_APPS_SERVICE) as LauncherApps
                                manager.startMainActivity(app.componentName, app.user, null, null)
                                reportStatus("Opened ${app.label} through Android.")
                            } catch (_: ActivityNotFoundException) {
                                reportStatus("${app.label} is no longer available. Refresh the app list.")
                            } catch (_: SecurityException) {
                                reportStatus("Android did not allow ${app.label} to launch.")
                            }
                        }.padding(horizontal = 4.dp, vertical = 8.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        val icon = remember(app) { app.getIcon(0).toBitmap(72, 72).asImageBitmap() }
                        Image(bitmap = icon, contentDescription = null, modifier = Modifier.size(54.dp).padding(1.dp))
                        Text(
                            app.label.toString(), color = Color.White, fontSize = 11.sp,
                            textAlign = TextAlign.Center, maxLines = 2, overflow = TextOverflow.Ellipsis,
                        )
                    }
                }
            }
        }

        Text(
            "Apps stay installed, updated, and permissioned by Android and Google Play. Macksie provides the home screen and launch surface.",
            color = MacksieMuted,
            fontSize = 10.sp,
            lineHeight = 15.sp,
            modifier = Modifier.padding(top = 8.dp, bottom = 6.dp),
        )
    }
}

private fun launchableApps(context: Context): List<LauncherActivityInfo> {
    val launcherApps = context.getSystemService(Context.LAUNCHER_APPS_SERVICE) as LauncherApps
    return launcherApps.getActivityList(null, Process.myUserHandle())
        .filterNot { it.applicationInfo.packageName == context.packageName }
}
