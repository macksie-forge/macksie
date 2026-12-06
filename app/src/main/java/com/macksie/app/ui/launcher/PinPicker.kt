package com.macksie.app.ui.launcher
import com.macksie.app.ui.theme.MacksieTextField
import com.macksie.app.ui.theme.MacksieTextButton

import android.content.ComponentName
import androidx.compose.foundation.Image
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.core.graphics.drawable.toBitmap
import com.macksie.app.launcher.InstalledApp
import com.macksie.app.launcher.LauncherApps
import com.macksie.app.launcher.PinSpaces
import com.macksie.app.launcher.filterApps
import com.macksie.app.ui.theme.GoldBright
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.VioletPale

/**
 * The two pickers of pinning (Launcher Slice C): choose an app
 * for a space, or choose a space for an app. Both are
 * search-first where a list is long (the launcher canon), and
 * both speak plainly: an app is the phone's own, named in the
 * phone's own words; a space is a number on the butterfly.
 */

/** Choose which installed app stands on a space. */
@Composable
fun PinAppPicker(
    apps: List<InstalledApp>?,
    onPick: (InstalledApp) -> Unit,
    onBack: () -> Unit,
) {
    var query by remember { mutableStateOf("") }
    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(horizontal = 24.dp, vertical = 16.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            MacksieTextButton(onClick = onBack) { Text("‹ BACK") }
            Spacer(Modifier.width(4.dp))
            Text("Pin an app here", style = MaterialTheme.typography.titleLarge, color = GoldPale)
        }
        Spacer(Modifier.height(12.dp))
        MacksieTextField(
            value = query,
            onValueChange = { query = it },
            label = "Search your apps",
            placeholder = "Type an app's name",
            singleLine = true,
            leadingIcon = {
                Text("⌕", style = MaterialTheme.typography.titleLarge, color = GoldPale)
            },
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(12.dp))
        val shelf = apps
        when {
            shelf == null -> Text(
                "▩",
                style = MaterialTheme.typography.headlineMedium,
                color = GoldBright,
                modifier = Modifier.padding(top = 24.dp),
            )
            else -> {
                val shown = filterApps(shelf, query)
                if (shown.isEmpty()) {
                    Text(
                        "✕",
                        style = MaterialTheme.typography.headlineMedium,
                        color = VioletPale,
                        modifier = Modifier.padding(top = 24.dp),
                    )
                } else {
                    LazyColumn(modifier = Modifier.weight(1f)) {
                        items(shown, key = { it.packageName + "/" + it.activityName }) { app ->
                            PinAppRow(app = app, onClick = { onPick(app) })
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun PinAppRow(app: InstalledApp, onClick: () -> Unit) {
    val context = LocalContext.current
    val icon = remember(app.packageName, app.activityName) {
        runCatching {
            context.packageManager
                .getActivityIcon(ComponentName(app.packageName, app.activityName))
                .toBitmap(96, 96)
                .asImageBitmap()
        }.getOrNull()
    }
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClick = onClick)
            .padding(vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (icon != null) {
            Image(bitmap = icon, contentDescription = app.label, modifier = Modifier.size(40.dp))
        } else {
            Text(
                "▩",
                style = MaterialTheme.typography.headlineMedium,
                color = GoldBright,
                modifier = Modifier.size(40.dp),
                textAlign = TextAlign.Center,
            )
        }
        Spacer(Modifier.width(16.dp))
        Text(
            app.label,
            style = MaterialTheme.typography.bodyLarge,
            color = GoldPale,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

/** Choose which space an app stands on. A space already carrying
 *  a pin names its app; choosing it moves the pin there (the old
 *  space's pin is replaced only if it named the same app —
 *  choosing a space for an app already pinned elsewhere moves
 *  the app, which the caller's whole-map save makes true). */
@Composable
fun PinSpacePicker(
    pins: Map<Int, String>,
    appLabel: String,
    onPick: (Int) -> Unit,
    onBack: () -> Unit,
) {
    val context = LocalContext.current
    val labels = remember(pins) {
        pins.mapValues { (_, pkg) ->
            runCatching {
                val info = context.packageManager.getApplicationInfo(pkg, 0)
                context.packageManager.getApplicationLabel(info).toString()
            }.getOrDefault(pkg)
        }
    }
    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(horizontal = 24.dp, vertical = 16.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            MacksieTextButton(onClick = onBack) { Text("‹ BACK") }
            Spacer(Modifier.width(4.dp))
            Text(
                "Pin $appLabel to a space",
                style = MaterialTheme.typography.titleLarge,
                color = GoldPale,
            )
        }
        Spacer(Modifier.height(12.dp))
        LazyColumn(modifier = Modifier.weight(1f)) {
            items(PinSpaces.OFFERED, key = { it }) { space ->
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clickable { onPick(space) }
                        .padding(vertical = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        space.toString(),
                        style = MaterialTheme.typography.titleLarge,
                        color = GoldBright,
                        modifier = Modifier.width(48.dp),
                    )
                    val standing = labels[space]
                    if (standing != null) {
                        Text(
                            standing,
                            style = MaterialTheme.typography.bodyMedium,
                            color = VioletPale,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }
            }
        }
    }
}
