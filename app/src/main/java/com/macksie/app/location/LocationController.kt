package com.macksie.app.location

import android.content.Context
import android.content.Intent
import androidx.core.content.ContextCompat
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow

/**
 * The Sentry's one hand: the switch in the room, the Core's
 * flag, and the sharing service are three faces of one fact,
 * and this controller is where they are kept agreeing.
 *
 * - The Core's flag is the law. The service carries positions
 *   only while the Core says sharing stands on, and stops dead
 *   on the Core's refusal (a 403) — the server's word is final.
 * - Turning off happens Core-first: the kept fix is wiped
 *   there, then the service is stopped here. (If the Core
 *   cannot be reached, the service still stops — the phone
 *   sends nothing while its own hand says off, and the next
 *   successful word with the Core settles the flag.)
 * - [sharingLive] is the app's own mirror of the standing, so
 *   the room and its space can show the state without asking
 *   the wire every frame.
 */
class LocationController(
    private val appContext: Context,
    val repository: LocationRepository,
) {
    private val _sharingLive = MutableStateFlow(false)
    val sharingLive: StateFlow<Boolean> = _sharingLive

    /** Read the Core's word and bring the phone into line with
     *  it: sharing on there means the service should stand here
     *  (this is also how a sticky service return or a fresh app
     *  start heals); off there means silence here. */
    suspend fun refreshStanding(): LocationMe {
        val me = repository.me()
        _sharingLive.value = me.sharing
        if (me.sharing) startService() else stopService()
        return me
    }

    /** The member's hand on the switch, carried out whole. */
    suspend fun setSharing(on: Boolean) {
        if (on) {
            val me = repository.setSharing(true)
            check(me.sharing) { "The Core did not light the switch." }
            _sharingLive.value = true
            startService()
        } else {
            // The phone stops first — even if the Core is
            // unreachable, this hand sends nothing more. The
            // flag on the Core is then settled; its wipe rides
            // the same write.
            stopService()
            _sharingLive.value = false
            runCatching { repository.setSharing(false) }
                .onFailure { error ->
                    // The Core could not be told. The phone is
                    // silent regardless; the next refreshStanding
                    // will settle the flag. Surface it so the room
                    // can say the road home is broken, plainly.
                    throw error
                }
        }
    }

    /** Ask the standing service for a fresh fix now (the room
     *  opening is a natural moment). No-op when not sharing. */
    fun nudge() {
        if (!_sharingLive.value) return
        val intent = Intent(appContext, LocationSharingService::class.java).apply {
            action = LocationSharingService.ACTION_NUDGE
        }
        runCatching { ContextCompat.startForegroundService(appContext, intent) }
    }

    fun startService() {
        val intent = Intent(appContext, LocationSharingService::class.java)
        runCatching { ContextCompat.startForegroundService(appContext, intent) }
    }

    fun stopService() {
        runCatching {
            appContext.stopService(Intent(appContext, LocationSharingService::class.java))
        }
    }

    /** The service's own report of the standing (it stops itself
     *  on the Core's refusal; the mirror must follow). */
    fun noteServiceStanding(live: Boolean) {
        _sharingLive.value = live
    }
}
