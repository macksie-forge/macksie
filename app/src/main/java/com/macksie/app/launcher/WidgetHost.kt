package com.macksie.app.launcher

import android.appwidget.AppWidgetHost
import android.appwidget.AppWidgetHostView
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProviderInfo
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.os.Bundle
import org.json.JSONArray
import org.json.JSONObject
import java.io.File

/** One widget standing on the panel: its system id, and the
 *  provider it is bound to ("package/class"). */
data class PlacedWidget(
    val id: Int,
    val provider: String,
)

/** A binding attempt's answer: bound outright, or the system's
 *  own consent stands between here and bound. */
sealed interface BindAnswer {
    data class Bound(val id: Int) : BindAnswer
    data class NeedsConsent(val id: Int, val intent: Intent) : BindAnswer
}

/**
 * Real Android widget hosting (Launcher Slice D, built as part
 * of Phase 2), the way the platform's own documentation shapes
 * it for a home-screen app: an [AppWidgetHost] with a stable host
 * id, bindings asked for with `bindAppWidgetIdIfAllowed`, and —
 * when the platform says no — the system's own
 * ACTION_APPWIDGET_BIND consent, which is the user's act and is
 * never worked around.
 *
 * What survives a restart is the BINDING: the system keeps it
 * against the host id, and this class keeps only the small list
 * of (id, provider) pairs in a file on the phone, reconciled
 * against the system on every read — a widget whose provider is
 * gone is struck from the list and its id returned, never
 * rendered as a ghost. Widget bindings are a fact of THIS phone;
 * unlike the member's pins they do not travel with the account,
 * because the system binds them here and nowhere else.
 */
class WidgetHostManager(context: Context) {

    val host: AppWidgetHost = AppWidgetHost(context.applicationContext, HOST_ID)
    private val manager: AppWidgetManager = AppWidgetManager.getInstance(context.applicationContext)
    private val storeFile = File(context.filesDir, "widgets.json")

    /** Every widget provider on the phone, in the system's order. */
    fun providers(): List<AppWidgetProviderInfo> =
        runCatching { manager.installedProviders }.getOrDefault(emptyList())

    /** The widgets standing on the panel, reconciled with the
     *  system: a binding the system no longer knows is struck. */
    fun placed(): List<PlacedWidget> {
        val kept = read().filter { placed ->
            val alive = runCatching { manager.getAppWidgetInfo(placed.id) }.getOrNull() != null
            if (!alive) runCatching { host.deleteAppWidgetId(placed.id) }
            alive
        }
        if (kept.size != read().size) write(kept)
        return kept
    }

    /** Ask the system to bind a provider. Bound outright when the
     *  platform allows this host; otherwise the answer carries
     *  the consent intent the caller launches for the user. */
    fun tryBind(provider: AppWidgetProviderInfo): BindAnswer {
        val id = host.allocateAppWidgetId()
        val allowed = runCatching {
            manager.bindAppWidgetIdIfAllowed(id, provider.provider)
        }.getOrDefault(false)
        return if (allowed) {
            BindAnswer.Bound(id)
        } else {
            BindAnswer.NeedsConsent(
                id,
                Intent(AppWidgetManager.ACTION_APPWIDGET_BIND).apply {
                    putExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, id)
                    putExtra(AppWidgetManager.EXTRA_APPWIDGET_PROVIDER, provider.provider)
                },
            )
        }
    }

    /** The provider's configuration intent, when it has one —
     *  launched for a result before the widget is placed. */
    fun configureIntent(id: Int): Intent? {
        val info = runCatching { manager.getAppWidgetInfo(id) }.getOrNull() ?: return null
        if (info.configure == null) return null
        return Intent(AppWidgetManager.ACTION_APPWIDGET_CONFIGURE).apply {
            putExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, id)
        }
    }

    /** Stand a bound widget on the panel (after any consent and
     *  configuration have had their say). */
    fun place(id: Int) {
        val info = runCatching { manager.getAppWidgetInfo(id) }.getOrNull() ?: return
        val provider = info.provider.flattenToString()
        val current = read().filter { it.id != id }
        write(current + PlacedWidget(id, provider))
    }

    /** Give a binding back: the widget leaves the panel and the
     *  system forgets the id. */
    fun remove(id: Int) {
        runCatching { host.deleteAppWidgetId(id) }
        write(read().filter { it.id != id })
    }

    /** Abandon an unplaced binding (consent refused, or the
     *  configuration backed out): the id returns to the system
     *  and nothing is recorded. */
    fun abandon(id: Int) {
        runCatching { host.deleteAppWidgetId(id) }
    }

    /** The live view for a standing widget. */
    fun createView(context: Context, id: Int): AppWidgetHostView? {
        val info = runCatching { manager.getAppWidgetInfo(id) }.getOrNull() ?: return null
        return host.createView(context, id, info)
    }

    /** Tell a widget the size of the ground it stands on, in dp —
     *  the options bundle is how a host keeps that promise. */
    fun updateSize(id: Int, widthDp: Int, heightDp: Int) {
        val options = Bundle().apply {
            putInt(AppWidgetManager.OPTION_APPWIDGET_MIN_WIDTH, widthDp)
            putInt(AppWidgetManager.OPTION_APPWIDGET_MAX_WIDTH, widthDp)
            putInt(AppWidgetManager.OPTION_APPWIDGET_MIN_HEIGHT, heightDp)
            putInt(AppWidgetManager.OPTION_APPWIDGET_MAX_HEIGHT, heightDp)
        }
        runCatching { manager.updateAppWidgetOptions(id, options) }
    }

    private fun read(): List<PlacedWidget> {
        if (!storeFile.isFile) return emptyList()
        val json = runCatching { JSONObject(storeFile.readText()) }.getOrNull()
            ?: return emptyList()
        val widgets = json.optJSONArray("widgets") ?: return emptyList()
        return (0 until widgets.length()).mapNotNull { index ->
            val entry = widgets.getJSONObject(index)
            val id = entry.optInt("id", -1)
            val provider = entry.optString("provider")
            if (id < 0 || provider.isBlank()) null else PlacedWidget(id, provider)
        }
    }

    private fun write(widgets: List<PlacedWidget>) {
        val array = JSONArray()
        for (widget in widgets) {
            array.put(JSONObject().put("id", widget.id).put("provider", widget.provider))
        }
        storeFile.parentFile?.mkdirs()
        storeFile.writeText(JSONObject().put("widgets", array).toString())
    }

    companion object {
        /** This host's id, unique within the app and stable
         *  forever — the system's bindings are keyed by it, so
         *  changing it would orphan every standing widget. */
        const val HOST_ID = 7331
    }
}
