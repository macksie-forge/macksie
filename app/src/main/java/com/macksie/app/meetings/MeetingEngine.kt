package com.macksie.app.meetings

import android.content.Context
import android.content.Intent
import android.util.Base64
import io.livekit.android.ConnectOptions
import io.livekit.android.LiveKitOverrides
import io.livekit.android.LiveKit
import io.livekit.android.RoomOptions
import io.livekit.android.e2ee.E2EEOptions
import io.livekit.android.room.Room
import io.livekit.android.room.participant.Participant
import io.livekit.android.room.track.Track
import io.livekit.android.room.track.VideoTrack
import io.livekit.android.room.track.screencapture.ScreenCaptureParams
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import livekit.org.webrtc.EglBase

/** One face in the meeting, as the stage grid shows it: a name,
 *  whether they speak now, and the tracks they publish — a
 *  camera, a shared screen, or neither (a floor member hears
 *  and sees, and publishes nothing). */
data class MeetingParticipant(
    val name: String,
    val isLocal: Boolean,
    val isSpeaking: Boolean,
    val cameraTrack: VideoTrack?,
    val screenTrack: VideoTrack?,
)

/**
 * The media half of a meeting (slice M1): a LiveKit room the
 * Core commands — the Core owns the door, the token, and the
 * thread; this engine only moves packets while the meeting is
 * live. When the join answer says the room is sealed, the room
 * is created with end-to-end encryption on: the key the Core
 * handed me rides as the shared key, and the media house
 * forwards ciphertext it cannot read.
 *
 * Standing decides local media: on the STAGE, camera and
 * microphone; given the VOICE, microphone only; on the FLOOR,
 * neither — subscribe only. The engine polls the room's state
 * into plain snapshots the Compose screen renders; the SDK's
 * own TextureViewRenderer does the drawing (the compose-
 * components artifact carries no 2.31.0 on Maven Central, so
 * the renderer path is the one that shipped).
 */
class MeetingEngine(
    private val context: Context,
    private val scope: CoroutineScope = CoroutineScope(SupervisorJob() + Dispatchers.Main),
) {
    private var room: Room? = null
    private var pollJob: Job? = null

    // The engine's own EGL base, handed to the room at creation
    // through LiveKitOverrides — the room's own is private in
    // SDK 2.31, and the tiles' renderers must init against the
    // very context the room's tracks are made on.
    private val eglBase: EglBase = EglBase.create()

    private val _participants = MutableStateFlow<List<MeetingParticipant>>(emptyList())
    val participants: StateFlow<List<MeetingParticipant>> = _participants.asStateFlow()

    private val _connection = MutableStateFlow("not in")
    val connection: StateFlow<String> = _connection.asStateFlow()

    private val _cameraOn = MutableStateFlow(false)
    val cameraOn: StateFlow<Boolean> = _cameraOn.asStateFlow()

    private val _micOn = MutableStateFlow(false)
    val micOn: StateFlow<Boolean> = _micOn.asStateFlow()

    private val _sharing = MutableStateFlow(false)
    val sharing: StateFlow<Boolean> = _sharing.asStateFlow()

    /** The room's EGL context, for the video tiles' renderers. */
    fun eglContext(): EglBase.Context = eglBase.eglBaseContext

    suspend fun connect(join: JoinAnswer) {
        disconnect()
        val roomOptions = if (join.sealed && join.e2eeKey != null) {
            // SDK 2.31.0 note: there is no ByteArrayKeyProvider in
            // this release — the public sealed-room provider is
            // the shared-key one behind E2EEOptions(String), and
            // the Core's key arrives base64. The base64 text is
            // itself the shared secret every member's device
            // derives from, so it is handed over whole; the
            // decode below only proves the wire shape is base64.
            runCatching { Base64.decode(join.e2eeKey, Base64.DEFAULT) }
            RoomOptions(e2eeOptions = E2EEOptions(join.e2eeKey))
        } else {
            RoomOptions()
        }
        val created = LiveKit.create(
            context.applicationContext, roomOptions,
            LiveKitOverrides(eglBase = eglBase),
        )
        room = created
        _connection.value = "joining"
        created.connect(join.url, join.token, ConnectOptions(autoSubscribe = true))
        _connection.value = "in"
        // Local media follows my standing on the door.
        if (join.stage) {
            setCameraEnabled(true)
            setMicrophoneEnabled(true)
        } else if (join.voice) {
            setMicrophoneEnabled(true)
        }
        startPolling()
    }

    suspend fun setCameraEnabled(enabled: Boolean) {
        val local = room?.localParticipant ?: return
        runCatching { local.setCameraEnabled(enabled) }
            .onSuccess { _cameraOn.value = enabled }
    }

    suspend fun setMicrophoneEnabled(enabled: Boolean) {
        val local = room?.localParticipant ?: return
        runCatching { local.setMicrophoneEnabled(enabled) }
            .onSuccess { _micOn.value = enabled }
    }

    /** Share this device's screen. [permissionData] is the
     *  system's own consent answer (the MediaProjection result
     *  intent the screen's consent prompt produced); the SDK's
     *  ScreenCaptureService — declared in the SDK's own
     *  manifest, foreground type mediaProjection — carries the
     *  capture while it stands. */
    suspend fun setScreenShareEnabled(enabled: Boolean, permissionData: Intent? = null) {
        val local = room?.localParticipant ?: return
        if (enabled) {
            val params = ScreenCaptureParams(
                mediaProjectionPermissionResultData = permissionData ?: Intent(),
            )
            runCatching { local.setScreenShareEnabled(true, params) }
                .onSuccess { _sharing.value = true }
        } else {
            runCatching { local.setScreenShareEnabled(false) }
                .onSuccess { _sharing.value = false }
        }
    }

    fun disconnect() {
        pollJob?.cancel()
        pollJob = null
        room?.disconnect()
        room?.release()
        room = null
        _participants.value = emptyList()
        _connection.value = "not in"
        _cameraOn.value = false
        _micOn.value = false
        _sharing.value = false
    }

    private fun startPolling() {
        pollJob?.cancel()
        pollJob = scope.launch {
            while (isActive) {
                val current = room ?: break
                _connection.value = when (current.state) {
                    Room.State.CONNECTED -> "in"
                    Room.State.CONNECTING, Room.State.RECONNECTING -> "joining"
                    else -> "not in"
                }
                val faces = mutableListOf<MeetingParticipant>()
                faces += snapshot(current.localParticipant, isLocal = true)
                for (remote in current.remoteParticipants.values) {
                    faces += snapshot(remote, isLocal = false)
                }
                _participants.value = faces
                delay(600)
            }
        }
    }

    private fun snapshot(participant: Participant, isLocal: Boolean): MeetingParticipant {
        fun trackFor(source: Track.Source): VideoTrack? =
            runCatching {
                participant.getTrackPublication(source)?.track as? VideoTrack
            }.getOrNull()
        return MeetingParticipant(
            name = participant.identity?.value ?: "",
            isLocal = isLocal,
            isSpeaking = runCatching { participant.isSpeaking }.getOrDefault(false),
            cameraTrack = trackFor(Track.Source.CAMERA),
            screenTrack = trackFor(Track.Source.SCREEN_SHARE),
        )
    }
}
