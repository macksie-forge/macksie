package com.macksie.app.calls

import android.app.Application
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import org.webrtc.VideoTrack

/** Where a call stands, as the Talk screen shows it. */
sealed interface CallUiState {
    data object Idle : CallUiState
    data class Ringing(val call: CallDto, val outgoing: Boolean) : CallUiState
    data class InCall(val call: CallDto, val connection: String) : CallUiState
    data class Note(val text: String) : CallUiState
}

/**
 * The call conductor (calls-v1): polls the Core's call ledger for
 * invitations while Talk stands open, drives [CallEngine] through
 * an accepted call, and ferries the signaling envelopes. Media
 * never touches the Core — only the envelopes do.
 */
class CallViewModel(
    application: Application,
    private val repository: CallsRepository,
) : AndroidViewModel(application) {

    private val _state = MutableStateFlow<CallUiState>(CallUiState.Idle)
    val state: StateFlow<CallUiState> = _state.asStateFlow()

    private var engine: CallEngine? = null
    private var currentCall: CallDto? = null
    private var currentIce: IceDto? = null
    private var amCaller = false
    private var callCursor = 0L
    private var signalCursor = 0L
    private var pollJob: Job? = null
    private var signalJob: Job? = null
    private var remoteTrack: VideoTrack? = null

    /** The overlay's renderers, bound into the engine at start —
     *  and re-bound if the overlay creates them after the engine
     *  (the video views compose a beat after the state turns). */
    var localRenderer: org.webrtc.SurfaceViewRenderer? = null
        set(value) {
            field = value
            engine?.bindRenderers(field, remoteRenderer)
        }
    var remoteRenderer: org.webrtc.SurfaceViewRenderer? = null
        set(value) {
            field = value
            engine?.bindRenderers(localRenderer, field)
            remoteTrack?.let { track -> engine?.attachRemote(track) }
        }

    /** Watch for invitations while the Talk space is open. */
    fun startWatching(counterpart: String) {
        if (pollJob?.isActive == true) return
        pollJob = viewModelScope.launch {
            while (isActive) {
                runCatching { repository.listCalls(callCursor) }
                    .onSuccess { calls ->
                        for (call in calls) {
                            callCursor = maxOf(callCursor, call.id)
                            if (currentCall == null && call.state == "ringing" && call.from == counterpart) {
                                // An invitation addressed to me: the
                                // counterpart is the one calling.
                                _state.value = CallUiState.Ringing(call, outgoing = false)
                                currentCall = call
                            } else if (currentCall?.id == call.id) {
                                when (call.state) {
                                    "declined", "ended", "missed" -> finish("The call is over.")
                                    "active" -> {
                                        if (_state.value is CallUiState.Ringing) {
                                            _state.value = CallUiState.InCall(call, "connecting")
                                        }
                                    }
                                }
                            }
                        }
                    }
                delay(3_000)
            }
        }
    }

    fun startCall(counterpart: String, kind: String) {
        viewModelScope.launch {
            runCatching { repository.invite(counterpart, kind) }
                .onSuccess { (call, ice) ->
                    currentCall = call
                    currentIce = ice
                    amCaller = true
                    _state.value = CallUiState.Ringing(call, outgoing = true)
                    watchSignals()
                }
                .onFailure { _state.value = CallUiState.Note(it.message ?: "The call could not start.") }
        }
    }

    fun accept() {
        val call = currentCall ?: return
        viewModelScope.launch {
            runCatching { repository.respond(call.id, "accept") }
                .onSuccess { (updated, ice) ->
                    currentIce = ice ?: currentIce
                    _state.value = CallUiState.InCall(updated, "connecting")
                    beginMedia(updated, isCaller = false)
                    watchSignals()
                }
                .onFailure { _state.value = CallUiState.Note(it.message ?: "The answer failed.") }
        }
    }

    fun decline() {
        val call = currentCall ?: return
        viewModelScope.launch {
            runCatching { repository.respond(call.id, "decline") }
            finish(null)
        }
    }

    fun hangup() {
        val call = currentCall ?: return
        viewModelScope.launch {
            runCatching { repository.respond(call.id, "hangup") }
            finish(null)
        }
    }

    fun dismissNote() {
        if (_state.value is CallUiState.Note) _state.value = CallUiState.Idle
    }

    private fun beginMedia(call: CallDto, isCaller: Boolean) {
        val eng = CallEngine(getApplication(), object : CallEngine.Listener {
            override fun onLocalSdp(kind: String, sdp: String) {
                viewModelScope.launch {
                    runCatching { repository.sendSignal(call.id, kind, sdp) }
                }
            }

            override fun onLocalCandidate(candidate: String) {
                viewModelScope.launch {
                    runCatching { repository.sendSignal(call.id, "ice", candidate) }
                }
            }

            override fun onRemoteVideoTrack(track: VideoTrack) {
                remoteTrack = track
                engine?.attachRemote(track)
            }

            override fun onConnectionState(state: String) {
                val current = _state.value
                if (current is CallUiState.InCall) {
                    _state.value = current.copy(connection = state)
                }
            }
        })
        engine = eng
        eng.bindRenderers(localRenderer, remoteRenderer)
        // The caller offers only once the callee has answered (the
        // ledger turns active) — the signal watch starts the media
        // when the answer lands; for the callee, media starts now.
        if (!isCaller) {
            eng.start(currentIce, video = call.kind == "video", isCaller = false)
        }
    }

    /** The caller's media begins when the call turns active. */
    private fun maybeStartCallerMedia(call: CallDto) {
        if (amCaller && engine == null && call.state == "active") {
            val eng = CallEngine(getApplication(), object : CallEngine.Listener {
                override fun onLocalSdp(kind: String, sdp: String) {
                    viewModelScope.launch { runCatching { repository.sendSignal(call.id, kind, sdp) } }
                }

                override fun onLocalCandidate(candidate: String) {
                    viewModelScope.launch { runCatching { repository.sendSignal(call.id, "ice", candidate) } }
                }

                override fun onRemoteVideoTrack(track: VideoTrack) {
                    remoteTrack = track
                    engine?.attachRemote(track)
                }

                override fun onConnectionState(state: String) {
                    val current = _state.value
                    if (current is CallUiState.InCall) _state.value = current.copy(connection = state)
                }
            })
            engine = eng
            eng.bindRenderers(localRenderer, remoteRenderer)
            eng.start(currentIce, video = call.kind == "video", isCaller = true)
        }
    }

    private fun watchSignals() {
        if (signalJob?.isActive == true) return
        signalJob = viewModelScope.launch {
            while (isActive) {
                val call = currentCall
                if (call != null) {
                    runCatching { repository.listSignals(signalCursor) }
                        .onSuccess { events ->
                            for (event in events) {
                                signalCursor = maxOf(signalCursor, event.id)
                                if (event.callId != call.id) continue
                                when (event.kind) {
                                    "offer", "answer" -> engine?.onRemoteSdp(event.kind, event.payload)
                                    "ice" -> engine?.onRemoteCandidate(event.payload)
                                }
                            }
                        }
                    // The caller's start waits on the ledger.
                    runCatching { repository.listCalls(callCursor) }
                        .onSuccess { calls ->
                            for (fresh in calls) {
                                if (fresh.id == call.id && fresh.state == "active") {
                                    _state.value = CallUiState.InCall(fresh, "connecting")
                                    maybeStartCallerMedia(fresh)
                                }
                                if (fresh.id == call.id && fresh.state in listOf("declined", "ended", "missed")) {
                                    finish("The call is over.")
                                }
                            }
                        }
                }
                delay(1_500)
            }
        }
    }

    private fun finish(note: String?) {
        signalJob?.cancel()
        signalJob = null
        engine?.dispose()
        engine = null
        currentCall = null
        currentIce = null
        amCaller = false
        remoteTrack = null
        _state.value = if (note != null) CallUiState.Note(note) else CallUiState.Idle
    }

    override fun onCleared() {
        pollJob?.cancel()
        finish(null)
        super.onCleared()
    }
}
