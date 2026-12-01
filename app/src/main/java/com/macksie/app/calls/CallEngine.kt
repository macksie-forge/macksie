package com.macksie.app.calls

import android.content.Context
import org.webrtc.AudioSource
import org.webrtc.AudioTrack
import org.webrtc.Camera2Enumerator
import org.webrtc.DataChannel
import org.webrtc.DefaultVideoDecoderFactory
import org.webrtc.DefaultVideoEncoderFactory
import org.webrtc.EglBase
import org.webrtc.IceCandidate
import org.webrtc.MediaConstraints
import org.webrtc.MediaStream
import org.webrtc.PeerConnection
import org.webrtc.PeerConnectionFactory
import org.webrtc.RtpTransceiver
import org.webrtc.SdpObserver
import org.webrtc.SessionDescription
import org.webrtc.SurfaceTextureHelper
import org.webrtc.SurfaceViewRenderer
import org.webrtc.VideoCapturer
import org.webrtc.VideoSource
import org.webrtc.VideoTrack

/**
 * The media half of a call (calls-v1): one peer connection, the
 * house relay's credentials when the Core hands them out, local
 * audio always and local video for a video call. Signaling does
 * NOT live here — the engine speaks in callbacks (an SDP to send,
 * a candidate to send, a remote track to show) and the ViewModel
 * carries those envelopes through the Core.
 *
 * Built on Stream's WebRTC Android SDK (the org.webrtc API). One
 * engine serves one call; it is created when a call starts and
 * disposed when it ends.
 */
class CallEngine(
    private val context: Context,
    private val listener: Listener,
) {
    interface Listener {
        fun onLocalSdp(kind: String, sdp: String)
        fun onLocalCandidate(candidate: String)
        fun onRemoteVideoTrack(track: VideoTrack)
        fun onConnectionState(state: String)
    }

    val eglBase: EglBase = EglBase.create()

    private var factory: PeerConnectionFactory? = null
    private var peer: PeerConnection? = null
    private var audioSource: AudioSource? = null
    private var videoSource: VideoSource? = null
    private var capturer: VideoCapturer? = null
    private var localAudioTrack: AudioTrack? = null
    private var localVideoTrack: VideoTrack? = null
    private var surfaceHelper: SurfaceTextureHelper? = null

    var localRenderer: SurfaceViewRenderer? = null
    var remoteRenderer: SurfaceViewRenderer? = null

    init {
        PeerConnectionFactory.initialize(
            PeerConnectionFactory.InitializationOptions.builder(context)
                .createInitializationOptions(),
        )
    }

    fun start(ice: IceDto?, video: Boolean, isCaller: Boolean) {
        val eglContext = eglBase.eglBaseContext
        factory = PeerConnectionFactory.builder()
            .setVideoEncoderFactory(DefaultVideoEncoderFactory(eglContext, true, true))
            .setVideoDecoderFactory(DefaultVideoDecoderFactory(eglContext))
            .createPeerConnectionFactory()
        val f = factory ?: return

        val iceServers = mutableListOf<PeerConnection.IceServer>()
        if (ice != null) {
            iceServers += PeerConnection.IceServer.builder(ice.urls)
                .setUsername(ice.username)
                .setPassword(ice.credential)
                .createIceServer()
        }
        val config = PeerConnection.RTCConfiguration(iceServers).apply {
            sdpSemantics = PeerConnection.SdpSemantics.UNIFIED_PLAN
            continualGatheringPolicy = PeerConnection.ContinualGatheringPolicy.GATHER_CONTINUALLY
        }
        peer = f.createPeerConnection(config, object : PeerConnection.Observer {
            override fun onIceCandidate(candidate: IceCandidate) {
                val envelope = org.json.JSONObject().apply {
                    put("sdpMid", candidate.sdpMid ?: "")
                    put("sdpMLineIndex", candidate.sdpMLineIndex)
                    put("candidate", candidate.sdp)
                }
                listener.onLocalCandidate(envelope.toString())
            }

            override fun onTrack(transceiver: RtpTransceiver) {
                val track = transceiver.receiver.track()
                if (track is VideoTrack) listener.onRemoteVideoTrack(track)
            }

            override fun onConnectionChange(state: PeerConnection.PeerConnectionState) {
                listener.onConnectionState(state.name.lowercase())
            }

            override fun onSignalingChange(state: PeerConnection.SignalingState) {}
            override fun onIceConnectionChange(state: PeerConnection.IceConnectionState) {}
            override fun onIceConnectionReceivingChange(receiving: Boolean) {}
            override fun onIceGatheringChange(state: PeerConnection.IceGatheringState) {}
            override fun onIceCandidatesRemoved(candidates: Array<out IceCandidate>) {}
            override fun onAddStream(stream: MediaStream) {}
            override fun onRemoveStream(stream: MediaStream) {}
            override fun onDataChannel(channel: DataChannel) {}
            override fun onRenegotiationNeeded() {}
        }) ?: return

        // Local media: the microphone always; the camera for video.
        audioSource = f.createAudioSource(MediaConstraints())
        localAudioTrack = f.createAudioTrack("macksie-audio", audioSource)
        peer?.addTrack(localAudioTrack, listOf("macksie-call"))

        if (video) {
            val enumerator = Camera2Enumerator(context)
            val device = enumerator.deviceNames.firstOrNull { enumerator.isFrontFacing(it) }
                ?: enumerator.deviceNames.firstOrNull()
            if (device != null) {
                capturer = enumerator.createCapturer(device, null)
                surfaceHelper = SurfaceTextureHelper.create("macksie-capture", eglContext)
                videoSource = f.createVideoSource(capturer!!.isScreencast)
                capturer?.initialize(surfaceHelper, context, videoSource!!.capturerObserver)
                capturer?.startCapture(1280, 720, 24)
                localVideoTrack = f.createVideoTrack("macksie-video", videoSource)
                peer?.addTrack(localVideoTrack, listOf("macksie-call"))
                localRenderer?.let { renderer ->
                    localVideoTrack?.addSink(renderer)
                }
            }
        }

        if (isCaller) {
            peer?.createOffer(object : SimpleSdpObserver() {
                override fun onCreateSuccess(description: SessionDescription) {
                    peer?.setLocalDescription(SimpleSdpObserver(), description)
                    listener.onLocalSdp("offer", description.description)
                }
            }, MediaConstraints())
        }
    }

    private val initializedRenderers = mutableSetOf<SurfaceViewRenderer>()

    /** Bind the renderers before [start] for the local preview;
     *  safe to call again when the overlay's views arrive late. */
    fun bindRenderers(local: SurfaceViewRenderer?, remote: SurfaceViewRenderer?) {
        localRenderer = local
        remoteRenderer = remote
        for (renderer in listOfNotNull(local, remote)) {
            if (initializedRenderers.add(renderer)) {
                renderer.init(eglBase.eglBaseContext, null)
            }
        }
        localVideoTrack?.let { track -> if (local != null) track.addSink(local) }
    }

    fun attachRemote(track: VideoTrack) {
        remoteRenderer?.let { track.addSink(it) }
    }

    fun onRemoteSdp(kind: String, sdp: String) {
        val p = peer ?: return
        val type = if (kind == "offer") SessionDescription.Type.OFFER else SessionDescription.Type.ANSWER
        p.setRemoteDescription(SimpleSdpObserver(), SessionDescription(type, sdp))
        if (kind == "offer") {
            p.createAnswer(object : SimpleSdpObserver() {
                override fun onCreateSuccess(description: SessionDescription) {
                    p.setLocalDescription(SimpleSdpObserver(), description)
                    listener.onLocalSdp("answer", description.description)
                }
            }, MediaConstraints())
        }
    }

    fun onRemoteCandidate(envelope: String) {
        val json = runCatching { org.json.JSONObject(envelope) }.getOrNull() ?: return
        val candidate = IceCandidate(
            json.optString("sdpMid"),
            json.optInt("sdpMLineIndex"),
            json.optString("candidate"),
        )
        peer?.addIceCandidate(candidate)
    }

    fun dispose() {
        runCatching { capturer?.stopCapture() }
        capturer?.dispose()
        surfaceHelper?.dispose()
        localVideoTrack?.dispose()
        localAudioTrack?.dispose()
        videoSource?.dispose()
        audioSource?.dispose()
        peer?.close()
        peer?.dispose()
        factory?.dispose()
        runCatching { localRenderer?.release() }
        runCatching { remoteRenderer?.release() }
        eglBase.release()
    }

    open class SimpleSdpObserver : SdpObserver {
        override fun onCreateSuccess(description: SessionDescription) {}
        override fun onSetSuccess() {}
        override fun onCreateFailure(error: String) {}
        override fun onSetFailure(error: String) {}
    }
}
