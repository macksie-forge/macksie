package com.macksie.app.wake

import android.content.Context
import android.content.Intent
import androidx.core.content.ContextCompat
import com.macksie.app.auth.AuthRepository
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow

/** Where the ear stands, spoken plainly on the Wake panel. */
enum class WakeEar {
    /** The member has not opened the ear (or has closed it). */
    CLOSED,

    /** The listener is being raised. */
    OPENING,

    /** Subscribed; a knock will be heard. */
    LISTENING,

    /** The wake house is not answering; the listener keeps reaching. */
    REACHING,
}

/**
 * The wake: Talk's second channel (RESEARCH-REFRESH §1.4 — no
 * FCM; a self-hosted ntfy and a subscription the app holds
 * itself). The Core knocks on the member's unguessable ntfy
 * topic when a word lands; [WakeService] holds the subscription
 * as a foreground service and, on a knock, raises "A word waits."
 * and sends the Talk repository to fetch the words themselves.
 *
 * The runtime is the app's handle on that service: the member's
 * choice (remembered, and QUIET BY DEFAULT — the ear opens only
 * when the member opens it, exactly as the beacon stays quiet
 * until lit), the ear's state, and the last knock heard. The
 * subscription itself lives in the service, so it survives the
 * panel closing; it does not survive the phone's maker killing
 * the service, and the panel says so in plain words.
 */
class WakeRuntime(
    context: Context,
    internal val standingProvider: suspend () -> AuthRepository.WakeStanding,
    internal val onWake: suspend () -> Unit,
    /** Run 7: a `reminder:due` knock refreshes the planner (and
     *  re-arms the on-device reminder alarms) instead of — or
     *  alongside — Talk sync. Defaults to nothing so existing
     *  constructions stand unchanged. */
    internal val onReminderWake: suspend () -> Unit = {},
) {

    private val appContext = context.applicationContext
    private val prefs = appContext.getSharedPreferences(PREFS, Context.MODE_PRIVATE)

    private val _enabled = MutableStateFlow(prefs.getBoolean(KEY_ENABLED, false))
    val enabled: StateFlow<Boolean> = _enabled

    private val _ear = MutableStateFlow(WakeEar.CLOSED)
    val ear: StateFlow<WakeEar> = _ear

    private val _lastWakeAtMillis = MutableStateFlow(0L)
    val lastWakeAtMillis: StateFlow<Long> = _lastWakeAtMillis

    /** Open or close the ear; the choice is remembered across restarts. */
    fun setEnabled(on: Boolean) {
        prefs.edit().putBoolean(KEY_ENABLED, on).apply()
        _enabled.value = on
        if (on) startService() else stopService()
    }

    /** Called when the house opens: an ear left open is raised again. */
    fun resumeIfEnabled() {
        if (_enabled.value) startService()
    }

    private fun startService() {
        try {
            ContextCompat.startForegroundService(
                appContext,
                Intent(appContext, WakeService::class.java),
            )
        } catch (error: Exception) {
            // The system refused the raise (background-start limits):
            // the ear reports REACHING rather than pretending.
            _ear.value = WakeEar.REACHING
        }
    }

    private fun stopService() {
        appContext.stopService(Intent(appContext, WakeService::class.java))
        _ear.value = WakeEar.CLOSED
    }

    // ---- The service's side of the handle ----

    internal fun noteEar(ear: WakeEar) {
        _ear.value = ear
    }

    internal fun noteWake(atMillis: Long) {
        _lastWakeAtMillis.value = atMillis
    }

    private companion object {
        const val PREFS = "macksie-wake"
        const val KEY_ENABLED = "ear_enabled"
    }
}
