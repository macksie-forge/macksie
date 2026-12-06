package com.macksie.app.ui.launcher
import com.macksie.app.ui.theme.MacksieTextField
import com.macksie.app.ui.theme.MacksieButton
import com.macksie.app.ui.theme.MacksieTextButton

import android.content.ComponentName
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Image
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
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
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.core.graphics.drawable.toBitmap
import com.macksie.app.launcher.InstalledApp
import com.macksie.app.launcher.LauncherApps
import com.macksie.app.launcher.filterApps
import com.macksie.app.ui.theme.GoldBright
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.VioletPale
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/**
 * ALL APPS (Launcher Slice B): the phone's own shelf, opened
 * from space 30 of the butterfly — in the member's house and on
 * the stranger's porch alike, because being the phone's home is
 * a fact of the device, not of any key.
 *
 * The shelf is search-first (the launcher canon): the seek field
 * stands at the top and typing narrows the names. Above the
 * shelf, the essentials row keeps the phone's core functions one
 * touch away — its own dialer, messages, camera, browser and
 * settings, wearing their own icons — and beside them "My old
 * home", the plain-words escape that opens the system's
 * home-settings. The stock launcher is never removed or
 * disabled; this door only leads back to the choosing.
 *
 * Chrome stays wordless-first: signs and the phone's own app
 * names (its speech about itself). The only house words are the
 * escape hatch's, which the plan keeps in plain words on
 * purpose. Launching anything folds the drawer, so a later HOME
 * press lands on the grid.
 */
@Composable
fun AppDrawerScreen(
    onBack: () -> Unit,
    onPinApp: ((InstalledApp, Int) -> Unit)? = null,
    memberPins: Map<Int, String> = emptyMap(),
) {
    val context = LocalContext.current
    var apps by remember { mutableStateOf<List<InstalledApp>?>(null) }
    var query by remember { mutableStateOf("") }
    var heldApp by remember { mutableStateOf<InstalledApp?>(null) }
    var atWidgets by remember { mutableStateOf(false) }

    LaunchedEffect(Unit) {
        apps = withContext(Dispatchers.IO) { LauncherApps.loadApps(context) }
    }

    val held = heldApp
    if (held != null) {
        AppActionsSheet(
            app = held,
            onPinApp = onPinApp,
            memberPins = memberPins,
            onLaunch = onBack,
            onBack = { heldApp = null },
        )
        return
    }
    if (atWidgets) {
        val manager = (context.applicationContext as com.macksie.app.MacksieApp).widgetHostManager
        if (manager != null) {
            WidgetsPanel(manager = manager, onBack = { atWidgets = false })
        } else {
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(horizontal = 24.dp, vertical = 16.dp),
            ) {
                MacksieTextButton(onClick = { atWidgets = false }) { Text("‹ BACK") }
                Text(
                    "The widget ground is not ready on this phone.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                )
            }
        }
        return
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(horizontal = 24.dp, vertical = 16.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            MacksieTextButton(onClick = onBack) { Text("‹ THE BUTTERFLY") }
            Spacer(Modifier.width(4.dp))
            Text("▩", style = MaterialTheme.typography.headlineMedium, color = GoldBright)
        }
        Spacer(Modifier.height(12.dp))

        // The face explains itself in one plain sentence
        // (the clarity law), in the Garden's own words.
        Text(
            "All apps",
            style = MaterialTheme.typography.headlineSmall,
            color = GoldPale,
        )
        Spacer(Modifier.height(4.dp))
        Text(
            "Every app on this phone, in one place. Search for one, then tap it to open it.",
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        Spacer(Modifier.height(12.dp))

        EssentialsRow(onAnyLaunch = onBack)
        Spacer(Modifier.height(8.dp))
        // The widget ground (Slice D): real widgets, hosted here.
        MacksieTextButton(onClick = { atWidgets = true }) { Text("WIDGETS") }
        Spacer(Modifier.height(8.dp))

        // Seek first: the field is the visitor's own typing.
        MacksieTextField(
            value = query,
            onValueChange = { query = it },
            label = "Search your apps",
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
                            AppRow(
                                app = app,
                                onClick = {
                                    LauncherApps.launch(context, app)
                                    onBack()
                                },
                                onLongClick = { heldApp = app },
                            )
                        }
                    }
                }
            }
        }

        HomeRoleRow()
    }
}

/** One app on the shelf: its own icon, its own name. A long
 *  press opens its sheet: the shortcuts it publishes, and (in
 *  the member's house) the road to pin it to a space. */
@OptIn(androidx.compose.foundation.ExperimentalFoundationApi::class)
@Composable
private fun AppRow(app: InstalledApp, onClick: () -> Unit, onLongClick: () -> Unit = {}) {
    val context = LocalContext.current
    val icon: ImageBitmap? = remember(app.packageName, app.activityName) {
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
            .combinedClickable(onClick = onClick, onLongClick = onLongClick)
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

/**
 * The essentials: the phone's core functions, resolved against
 * the phone's own defaults and wearing their own icons — plus
 * the escape hatch, in plain words, exactly as the plan keeps
 * it. Nothing here is reimplemented; every tile opens the
 * system's own app or screen.
 */
@Composable
private fun EssentialsRow(onAnyLaunch: () -> Unit) {
    val context = LocalContext.current
    val essentials = remember { LauncherApps.essentials(context) }
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.Top,
    ) {
        essentials.forEach { essential ->
            val face = remember(essential.key) { LauncherApps.essentialFace(context, essential) }
            Column(
                horizontalAlignment = Alignment.CenterHorizontally,
                modifier = Modifier
                    .clickable {
                        LauncherApps.openEssential(context, essential)
                        onAnyLaunch()
                    }
                    .padding(4.dp),
            ) {
                if (face != null) {
                    val bitmap = remember(face.first) {
                        runCatching { face.first.toBitmap(96, 96).asImageBitmap() }.getOrNull()
                    }
                    if (bitmap != null) {
                        Image(
                            bitmap = bitmap,
                            contentDescription = face.second,
                            modifier = Modifier.size(40.dp),
                        )
                    } else {
                        Text(
                            "▩",
                            style = MaterialTheme.typography.headlineMedium,
                            color = GoldBright,
                            modifier = Modifier.size(40.dp),
                            textAlign = TextAlign.Center,
                        )
                    }
                    Spacer(Modifier.height(4.dp))
                    Text(
                        face.second,
                        style = MaterialTheme.typography.bodySmall,
                        color = VioletPale,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.width(56.dp),
                        textAlign = TextAlign.Center,
                    )
                }
            }
        }

        // My old home: the escape hatch, in plain words — the
        // system's home-settings, where the stock launcher waits
        // unharmed and the default can be changed back.
        Column(
            horizontalAlignment = Alignment.CenterHorizontally,
            modifier = Modifier
                .clickable {
                    runCatching {
                        context.startActivity(LauncherApps.homeSettingsIntent(context))
                    }
                    onAnyLaunch()
                }
                .padding(4.dp),
        ) {
            Text(
                "⌂",
                style = MaterialTheme.typography.headlineMedium,
                color = GoldBright,
                modifier = Modifier.size(40.dp),
                textAlign = TextAlign.Center,
            )
            Spacer(Modifier.height(4.dp))
            Text(
                "My old home",
                style = MaterialTheme.typography.bodySmall,
                color = GoldPale,
                maxLines = 2,
                modifier = Modifier.width(56.dp),
                textAlign = TextAlign.Center,
            )
        }
    }
}

/**
 * The home-role row at the foot of the drawer: a deliberate,
 * user-initiated ask (or the quiet word that Macksie already
 * stands as the home). The once-after-first-entry ask lives on
 * the member's grid; this row is here for anyone who goes
 * looking for it — asking is all it ever does.
 */
@Composable
private fun HomeRoleRow() {
    val context = LocalContext.current
    var isHome by remember { mutableStateOf(LauncherApps.isDefaultHome(context)) }
    val ask = rememberLauncherForActivityResult(
        ActivityResultContracts.StartActivityForResult(),
    ) { isHome = LauncherApps.isDefaultHome(context) }
    Spacer(Modifier.height(12.dp))
    if (isHome) {
        Text(
            "Macksie is your home app.",
            style = MaterialTheme.typography.bodyMedium,
            color = GoldPale,
        )
        Spacer(Modifier.height(4.dp))
        // "Stop being the home app", in plain words: the same
        // system home-settings the "My old home" escape opens.
        MacksieTextButton(
            onClick = {
                runCatching {
                    context.startActivity(LauncherApps.homeSettingsIntent(context))
                }
            },
        ) { Text("Stop being the home app") }
        Text(
            "✓",
            style = MaterialTheme.typography.titleLarge,
            color = GoldBright,
        )
    } else {
        MacksieButton(
            onClick = {
                runCatching {
                    ask.launch(LauncherApps.homeRoleRequestIntent(context))
                }
            },
        ) { Text("Make Macksie my home app") }
    }
    Spacer(Modifier.height(8.dp))
    // The plan's plain boundary: a launcher replaces the home
    // surface only, and the face says so.
    Text(
        "Macksie as home changes only your home screen. Your notifications, " +
            "calls and lock screen stay exactly as they are, and nothing here " +
            "can uninstall an app.",
        style = MaterialTheme.typography.bodySmall,
        color = VioletPale,
    )
}

/**
 * One app's sheet (Launcher completion): the shortcuts the app
 * publishes for itself — read through the system's LauncherApps
 * road and started the same way — and, in the member's house,
 * the road to pin the app to a butterfly space. On the stranger's
 * porch there is no account to tend, so the pin road simply does
 * not stand here; the shortcuts are the phone's business and
 * stand on both sides.
 *
 * The platform guards the shortcut road (it answers the phone's
 * chosen home app); a refusal is shown in plain words, never
 * hidden or worked around.
 */
@Composable
private fun AppActionsSheet(
    app: InstalledApp,
    onPinApp: ((InstalledApp, Int) -> Unit)?,
    memberPins: Map<Int, String>,
    onLaunch: () -> Unit,
    onBack: () -> Unit,
) {
    val context = LocalContext.current
    var answer by remember(app.packageName) {
        mutableStateOf<LauncherApps.ShortcutsAnswer?>(null)
    }
    var choosingSpace by remember { mutableStateOf(false) }
    LaunchedEffect(app.packageName) {
        answer = withContext(Dispatchers.IO) { LauncherApps.shortcuts(context, app.packageName) }
    }
    if (choosingSpace && onPinApp != null) {
        PinSpacePicker(
            pins = memberPins,
            appLabel = app.label,
            onPick = { space ->
                onPinApp(app, space)
                onBack()
            },
            onBack = { choosingSpace = false },
        )
        return
    }
    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(horizontal = 24.dp, vertical = 16.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            MacksieTextButton(onClick = onBack) { Text("‹ THE BUTTERFLY") }
            Spacer(Modifier.width(4.dp))
            Text(app.label, style = MaterialTheme.typography.titleLarge, color = GoldPale)
        }
        Spacer(Modifier.height(12.dp))
        when (val read = answer) {
            null -> Text(
                "Reading its shortcuts…",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
            is LauncherApps.ShortcutsAnswer.Refused -> Text(
                read.reason,
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
            is LauncherApps.ShortcutsAnswer.Available -> {
                if (read.shortcuts.isEmpty()) {
                    Text(
                        "This app publishes no shortcuts.",
                        style = MaterialTheme.typography.bodyMedium,
                        color = VioletPale,
                    )
                } else {
                    LazyColumn(modifier = Modifier.weight(1f)) {
                        items(read.shortcuts, key = { it.packageName + "/" + it.id }) { shortcut ->
                            val icon = remember(shortcut.id) {
                                runCatching {
                                    LauncherApps.shortcutIcon(context, shortcut)
                                        ?.toBitmap(96, 96)
                                        ?.asImageBitmap()
                                }.getOrNull()
                            }
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clickable {
                                        if (LauncherApps.startShortcut(context, shortcut)) {
                                            onLaunch()
                                        }
                                    }
                                    .padding(vertical = 8.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                if (icon != null) {
                                    Image(
                                        bitmap = icon,
                                        contentDescription = shortcut.shortLabel,
                                        modifier = Modifier.size(40.dp),
                                    )
                                } else {
                                    Text(
                                        "↗",
                                        style = MaterialTheme.typography.headlineMedium,
                                        color = GoldBright,
                                        modifier = Modifier.size(40.dp),
                                        textAlign = TextAlign.Center,
                                    )
                                }
                                Spacer(Modifier.width(16.dp))
                                Column {
                                    Text(
                                        shortcut.shortLabel,
                                        style = MaterialTheme.typography.bodyLarge,
                                        color = GoldPale,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                    if (shortcut.longLabel.isNotBlank() &&
                                        shortcut.longLabel != shortcut.shortLabel
                                    ) {
                                        Text(
                                            shortcut.longLabel,
                                            style = MaterialTheme.typography.bodySmall,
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
            }
        }
        if (onPinApp != null) {
            Spacer(Modifier.height(12.dp))
            MacksieButton(onClick = { choosingSpace = true }) { Text("PIN TO A SPACE") }
        }
    }
}
