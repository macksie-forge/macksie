package com.macksie.app.ui.launcher
import com.macksie.app.ui.theme.MacksieButton
import com.macksie.app.ui.theme.MacksieTextButton

import android.app.Activity
import android.appwidget.AppWidgetProviderInfo
import android.content.ComponentName
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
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
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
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
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.graphics.drawable.toBitmap
import com.macksie.app.launcher.BindAnswer
import com.macksie.app.launcher.PlacedWidget
import com.macksie.app.launcher.WidgetHostManager
import com.macksie.app.ui.theme.GoldBright
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.VioletPale

/**
 * The widget panel (Launcher Slice D): a dedicated ground where
 * real Android widgets stand, hosted by a real AppWidgetHost —
 * placed, sized, and struck by the member's own hand, with the
 * system's consent asked in the system's own dialog whenever the
 * platform requires it. Nothing here is faked: a widget that
 * cannot bind says why, in the panel, in plain words.
 *
 * The panel is a fact of the phone, not of any key — it opens
 * from the ALL APPS drawer in the member's house and on the
 * stranger's porch alike, like the drawer itself.
 */
@Composable
fun WidgetsPanel(manager: WidgetHostManager, onBack: () -> Unit) {
    val context = LocalContext.current
    var placed by remember { mutableStateOf<List<PlacedWidget>>(emptyList()) }
    var picking by remember { mutableStateOf(false) }
    var note by remember { mutableStateOf<String?>(null) }
    var pendingId by remember { mutableStateOf<Int?>(null) }
    var pendingLabel by remember { mutableStateOf("") }

    fun refresh() {
        placed = manager.placed()
    }
    LaunchedEffect(Unit) { refresh() }

    var consentGrantedFor by remember { mutableStateOf<Int?>(null) }

    val bindLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.StartActivityForResult(),
    ) { result ->
        val id = pendingId
        if (id != null) {
            if (result.resultCode == Activity.RESULT_OK) {
                consentGrantedFor = id
            } else {
                manager.abandon(id)
                pendingId = null
                note = "The system did not grant that widget. Nothing was placed."
            }
        }
    }
    val configureLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.StartActivityForResult(),
    ) { result ->
        val id = pendingId
        if (id != null) {
            if (result.resultCode == Activity.RESULT_OK) {
                manager.place(id)
                refresh()
                note = "✓ $pendingLabel stands on the panel."
            } else {
                manager.abandon(id)
                note = "Its setting-up was set aside. Nothing was placed."
            }
            pendingId = null
        }
    }

    fun configureOrPlace(id: Int, label: String) {
        val configure = manager.configureIntent(id)
        if (configure != null) {
            pendingId = id
            pendingLabel = label
            configureLauncher.launch(configure)
        } else {
            manager.place(id)
            pendingId = null
            refresh()
            note = "✓ $label stands on the panel."
        }
    }

    LaunchedEffect(consentGrantedFor) {
        val id = consentGrantedFor ?: return@LaunchedEffect
        consentGrantedFor = null
        configureOrPlace(id, pendingLabel)
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(horizontal = 24.dp, vertical = 16.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            MacksieTextButton(onClick = onBack) { Text("‹ BACK") }
            Spacer(Modifier.width(4.dp))
            Text("Widgets", style = MaterialTheme.typography.titleLarge, color = GoldPale)
        }
        Spacer(Modifier.height(8.dp))
        val said = note
        if (said != null) {
            Text(said, style = MaterialTheme.typography.bodyMedium, color = GoldBright)
            Spacer(Modifier.height(8.dp))
        }
        if (picking) {
            WidgetProviderPicker(
                manager = manager,
                onPick = { provider, label ->
                    picking = false
                    when (val answer = manager.tryBind(provider)) {
                        is BindAnswer.Bound -> configureOrPlace(answer.id, label)
                        is BindAnswer.NeedsConsent -> {
                            pendingId = answer.id
                            pendingLabel = label
                            bindLauncher.launch(answer.intent)
                        }
                    }
                },
                onBack = { picking = false },
            )
        } else {
            if (placed.isEmpty()) {
                Text(
                    "No widgets stand here yet.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                )
                Spacer(Modifier.height(8.dp))
            } else {
                LazyColumn(modifier = Modifier.weight(1f)) {
                    items(placed, key = { it.id }) { widget ->
                        PlacedWidgetView(
                            manager = manager,
                            widget = widget,
                            onRemove = {
                                manager.remove(widget.id)
                                refresh()
                                note = "Struck from the panel."
                            },
                        )
                    }
                }
            }
            Spacer(Modifier.height(12.dp))
            MacksieButton(onClick = { picking = true }) { Text("ADD A WIDGET") }
        }
    }
}

/** One standing widget: its live view, its name, its striking. */
@Composable
private fun PlacedWidgetView(
    manager: WidgetHostManager,
    widget: PlacedWidget,
    onRemove: () -> Unit,
) {
    val context = LocalContext.current
    val label = remember(widget.provider) {
        runCatching {
            val component = ComponentName.unflattenFromString(widget.provider)
            val info = context.packageManager.getApplicationInfo(component?.packageName ?: "", 0)
            context.packageManager.getApplicationLabel(info).toString()
        }.getOrDefault(widget.provider)
    }
    LaunchedEffect(widget.id) { manager.updateSize(widget.id, 320, 150) }
    Column(modifier = Modifier.fillMaxWidth().padding(vertical = 8.dp)) {
        AndroidView(
            factory = { ctx -> manager.createView(ctx, widget.id) ?: android.view.View(ctx) },
            modifier = Modifier
                .fillMaxWidth()
                .height(150.dp),
        )
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                label,
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f),
            )
            MacksieTextButton(onClick = onRemove) { Text("✕ REMOVE") }
        }
    }
}

/** The phone's widget providers, in the system's own words. */
@Composable
private fun WidgetProviderPicker(
    manager: WidgetHostManager,
    onPick: (AppWidgetProviderInfo, String) -> Unit,
    onBack: () -> Unit,
) {
    val context = LocalContext.current
    val providers = remember { manager.providers() }
    Column(modifier = Modifier.fillMaxSize()) {
        MacksieTextButton(onClick = onBack) { Text("‹ BACK") }
        if (providers.isEmpty()) {
            Text(
                "The phone offers no widgets.",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
        } else {
            LazyColumn(modifier = Modifier.fillMaxSize()) {
                items(providers, key = { it.provider.flattenToString() }) { info ->
                    val label = remember(info.provider) {
                        runCatching { info.loadLabel(context.packageManager) }
                            .getOrDefault(info.provider.shortClassName)
                    }
                    val icon = remember(info.provider) {
                        runCatching {
                            info.loadIcon(context, context.resources.displayMetrics.densityDpi)
                                .toBitmap(96, 96).asImageBitmap()
                        }.getOrNull()
                    }
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable { onPick(info, label) }
                            .padding(vertical = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        if (icon != null) {
                            Image(
                                bitmap = icon,
                                contentDescription = label,
                                modifier = Modifier.size(40.dp),
                            )
                        } else {
                            Text(
                                "▩",
                                style = MaterialTheme.typography.headlineMedium,
                                color = GoldBright,
                                modifier = Modifier.size(40.dp),
                            )
                        }
                        Spacer(Modifier.width(16.dp))
                        Text(
                            label,
                            style = MaterialTheme.typography.bodyLarge,
                            color = GoldPale,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }
            }
        }
    }
}
