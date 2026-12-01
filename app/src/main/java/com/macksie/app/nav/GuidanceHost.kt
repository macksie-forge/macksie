package com.macksie.app.nav

import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** The drive's published face: the route as it now stands
 *  (a re-route replaces it), and the counsel for this moment. */
data class GuidanceUiState(
    val route: NavRoute,
    val snapshot: GuidanceSnapshot,
)

/**
 * THE ROAD — the drive's keeper, process-wide.
 *
 * One engine, owned here, fed by whoever holds a location
 * listener — the room while the glass is lit, the guidance
 * service while the screen is dark — and performing the
 * engine's effects: speech goes to the attached voice (the
 * service's; speech asked for before a voice attaches is
 * queued, never dropped), re-routes are drawn on the device
 * by the pack's own router, probe batches leave by the
 * anonymous channel. The glass and the notification both read
 * the same state flow, so what the driver sees and what the
 * locked phone says can never disagree.
 */
object GuidanceHost {

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main)

    private val _state = MutableStateFlow<GuidanceUiState?>(null)
    val state: StateFlow<GuidanceUiState?> = _state

    private var engine: GuidanceEngine? = null
    private var router: RoadRouter? = null
    private var probeSender: ProbeSender? = null
    private var packId: String = ""
    private var profile: String = "car"

    @Volatile
    private var speaker: ((String) -> Unit)? = null
    private val pendingSpeech = ArrayDeque<String>()

    val active: Boolean get() = engine != null

    fun start(
        engine: GuidanceEngine,
        router: RoadRouter?,
        probeSender: ProbeSender,
        packId: String,
        profile: String,
    ) {
        this.engine = engine
        this.router = router
        this.probeSender = probeSender
        this.packId = packId
        this.profile = profile
        publish()
        perform(engine.begin(System.currentTimeMillis()))
    }

    fun onFix(fix: Fix) {
        val current = engine ?: return
        val effects = current.onFix(fix, System.currentTimeMillis())
        publish()
        perform(effects)
    }

    /** End the drive where it stands: the satchel is emptied
     *  into the anonymous channel, and the road lets go. */
    fun stop() {
        val current = engine ?: return
        current.flushProbes(force = true, System.currentTimeMillis())?.let { batch ->
            val sender = probeSender
            val pack = packId
            if (sender != null) scope.launch { sender.send(pack, batch) }
        }
        engine = null
        router = null
        probeSender = null
        synchronized(pendingSpeech) { pendingSpeech.clear() }
        _state.value = null
    }

    fun attachSpeaker(speak: (String) -> Unit) {
        synchronized(pendingSpeech) {
            speaker = speak
            while (pendingSpeech.isNotEmpty()) {
                speak(pendingSpeech.removeFirst())
            }
        }
    }

    fun detachSpeaker() {
        synchronized(pendingSpeech) { speaker = null }
    }

    private fun speak(words: String) {
        synchronized(pendingSpeech) {
            val voice = speaker
            if (voice != null) voice(words) else pendingSpeech.addLast(words)
        }
    }

    private fun publish() {
        val current = engine ?: return
        _state.value = GuidanceUiState(route = current.route, snapshot = current.snapshot())
    }

    private fun perform(effects: List<GuidanceEffect>) {
        for (effect in effects) {
            when (effect) {
                is GuidanceEffect.Speak -> speak(effect.words)
                is GuidanceEffect.ProbesReady -> {
                    val sender = probeSender
                    val pack = packId
                    if (sender != null) scope.launch { sender.send(pack, effect.batch) }
                }
                is GuidanceEffect.Reroute -> {
                    val current = engine ?: continue
                    val activeRouter = router
                    if (activeRouter == null) {
                        current.onRerouteFailed()
                        publish()
                        continue
                    }
                    val from = effect.from
                    val to = current.dest
                    val prof = profile
                    scope.launch {
                        val fresh = runCatching {
                            withContext(Dispatchers.Default) { activeRouter.route(from, to, prof) }
                        }.getOrNull()
                        if (engine !== current) return@launch
                        if (fresh != null) {
                            perform(current.onRerouted(fresh))
                        } else {
                            current.onRerouteFailed()
                        }
                        publish()
                    }
                }
                GuidanceEffect.Arrived -> publish()
            }
        }
    }
}
